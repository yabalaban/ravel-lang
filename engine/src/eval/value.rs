use super::*;

pub(super) fn literal(l: &Lit) -> Value {
    match l {
        Lit::Unit => Value::Unit,
        Lit::Bool(b) => Value::Bool(*b),
        Lit::Char(c) => Value::Char(*c),
        Lit::Text(s) => Value::text(Rc::from(s.as_str()), None),
        Lit::Int(s) => Value::Int(s.replace('_', "").parse().expect("validated integer token")),
    }
}
impl Value {
    pub fn order(&self, other: &Self) -> Option<Ordering> {
        match (self, other) {
            (Self::Int(x), Self::Int(y)) => Some(x.cmp(y)),
            (Self::Char(x), Self::Char(y)) => Some(x.cmp(y)),
            (Self::Record(..), Self::Record(..)) => Some(self.as_text()?.0.cmp(other.as_text()?.0)),
            _ => None,
        }
    }
    // Keep the original wire/debug view of the bundled source declaration.
    pub(super) fn range_bounds(&self) -> Option<(&BigInt, &BigInt)> {
        let Self::Record(Some(id), fields) = self else {
            return None;
        };
        if id != crate::RANGE_TYPE || fields.len() != 2 {
            return None;
        }
        match (fields.get("start"), fields.get("end")) {
            (Some(Self::Int(start)), Some(Self::Int(end))) => Some((start, end)),
            _ => None,
        }
    }
    /// Preserve the ABI v1 Set tag only for the source set representation.
    pub(super) fn set_members(&self) -> Option<&IndexMap<Value, Value>> {
        let Self::Record(Some(id), fields) = self else {
            return None;
        };
        if id != crate::SET_TYPE || fields.len() != 1 {
            return None;
        }
        let Self::OrderedMap(entries) = fields.get("entries")? else {
            return None;
        };
        entries
            .values()
            .all(|v| matches!(v, Self::Unit))
            .then_some(entries)
    }

    pub fn encode(&self) -> Option<Json> {
        use Value::*;
        fn list(vals: &[Value]) -> Option<Vec<Json>> {
            vals.iter().map(Value::encode).collect()
        }
        Some(match self {
            Unit => json!({"Unit":null}),
            Bool(b) => json!({"Bool":b}),
            Int(n) => json!({"Int":n.to_string()}),
            Char(c) => json!({"Char":c}),
            Tuple(xs) => json!({"Tuple":list(xs)?}),
            Array(xs) => json!({"List":list(xs)?}),
            OrderedMap(xs) => {
                json!({"Map":xs.iter().map(|(k,v)|Some([k.encode()?,v.encode()?])).collect::<Option<Vec<_>>>()?})
            }
            Record(name, fields) => {
                if let Some((text, _)) = self.as_text() {
                    return Some(json!({"Text": text.as_ref()}));
                }
                if let Some(entries) = self.set_members() {
                    return Some(
                        json!({"Set":entries.keys().map(Value::encode).collect::<Option<Vec<_>>>()?}),
                    );
                }
                if let Some((lo, hi)) = self.range_bounds() {
                    return Some(json!({"Range":[lo.to_string(),hi.to_string()]}));
                }
                // ABI v1 preserves its Grid tag for the bundled nominal record.
                // Replacement library declarations may have a different shape.
                if let (Some("std/grid/grid.rl::Grid"), Some(Array(rows)), 1) =
                    (name.as_deref(), fields.get("rows"), fields.len())
                {
                    let encoded: Option<Vec<_>> = rows
                        .iter()
                        .map(|row| match row {
                            Array(cells) => list(cells),
                            _ => None,
                        })
                        .collect();
                    if let Some(rows) = encoded {
                        return Some(json!({"Grid":rows}));
                    }
                }
                json!({"Record":{"type":name,"fields":fields.iter().map(|(k,v)|Some((k.clone(),v.encode()?))).collect::<Option<BTreeMap<_,_>>>()?}})
            }
            Variant(id, tag, args) => json!({"Variant":{"type":id,"tag":tag,"args":list(args)?}}),
            _ => return None,
        })
    }
}
impl PartialEq for Value {
    fn eq(&self, b: &Self) -> bool {
        use Value::*;
        match (self, b) {
            (Unit, Unit) | (Uninitialized, Uninitialized) => true,
            (Bool(x), Bool(y)) => x == y,
            (Int(x), Int(y)) => x == y,
            (Char(x), Char(y)) => x == y,
            (Tuple(x), Tuple(y)) => x == y,
            (Array(x), Array(y)) => x == y,
            (OrderedMap(x), OrderedMap(y)) => x == y,
            (Record(i, x), Record(j, y)) => i == j && x == y,
            (Variant(i, t, x), Variant(j, s, y)) => i == j && t == s && x == y,
            (Mutator(x), Mutator(y)) => Rc::ptr_eq(x, y),
            (PatternInput(x), PatternInput(y)) => Rc::ptr_eq(x, y),
            (Cursor(x), Cursor(y)) => Rc::ptr_eq(x, y),
            (Fn(x), Fn(y)) => Rc::ptr_eq(x, y),
            (Primitive(x), Primitive(y)) => x == y,
            (Ctor(i, t, x), Ctor(j, s, y)) => i == j && t == s && x == y,
            (Method(x, f), Method(y, g)) => Rc::ptr_eq(x, y) && Rc::ptr_eq(f, g),
            _ => false,
        }
    }
}
impl Eq for Value {}
impl Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        use Value::*;
        std::mem::discriminant(self).hash(state);
        match self {
            Bool(b) => b.hash(state),
            Int(n) => n.hash(state),
            Char(c) => c.hash(state),
            Tuple(xs) => xs.hash(state),
            Fn(f) => Rc::as_ptr(f).hash(state),
            Record(id, fs) => {
                if let Some((text, _)) = self.as_text() {
                    text.hash(state);
                } else {
                    id.hash(state);
                    fs.hash(state);
                }
            }
            Variant(id, t, xs) => {
                id.hash(state);
                t.hash(state);
                xs.hash(state)
            }
            // The remaining variants cannot appear inside well-typed keys.
            _ => {}
        }
    }
}
impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some((text, _)) = self.as_text() {
            return write!(f, "{text:?}");
        }
        match self {
            Self::Int(n) => write!(f, "{n}"),
            Self::Char(c) => write!(f, "{c:?}"),
            Self::Bool(b) => write!(f, "{b}"),
            Self::Unit => write!(f, "()"),
            Self::Tuple(xs) => write!(f, "({xs:?})"),
            Self::Variant(_, t, xs) => write!(f, "{t}{xs:?}"),
            _ => match self.encode() {
                Some(v) => write!(f, "{v}"),
                None => write!(f, "<runtime value>"),
            },
        }
    }
}
