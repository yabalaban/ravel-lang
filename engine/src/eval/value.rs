use super::*;

pub(super) fn literal(l: &Lit) -> Value {
    match l {
        Lit::Unit => Value::Unit,
        Lit::Bool(b) => Value::Bool(*b),
        Lit::Char(c) => Value::Char(*c),
        Lit::Text(s) => Value::Text(Rc::from(s.as_str()), None),
        Lit::Int(s) => Value::Int(s.replace('_', "").parse().expect("validated integer token")),
    }
}
impl Value {
    pub fn order(&self, other: &Self) -> Option<Ordering> {
        match (self, other) {
            (Self::Int(x), Self::Int(y)) => Some(x.cmp(y)),
            (Self::Char(x), Self::Char(y)) => Some(x.cmp(y)),
            (Self::Text(x, _), Self::Text(y, _)) => Some(x.cmp(y)),
            _ => None,
        }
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
            Text(s, _) => json!({"Text":s.as_ref()}),
            Tuple(xs) => json!({"Tuple":list(xs)?}),
            List(xs) => json!({"List":list(xs)?}),
            Set(xs) => json!({"Set":xs.iter().map(Value::encode).collect::<Option<Vec<_>>>()?}),
            Map(xs) => {
                json!({"Map":xs.iter().map(|(k,v)|Some([k.encode()?,v.encode()?])).collect::<Option<Vec<_>>>()?})
            }
            Grid(rows) => json!({"Grid":rows.iter().map(|r|list(r)).collect::<Option<Vec<_>>>()?}),
            Range(lo, hi) => json!({"Range":[lo.to_string(),hi.to_string()]}),
            Record(name, fields) => {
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
            (Text(x, _), Text(y, _)) => x == y,
            (Tuple(x), Tuple(y)) => x == y,
            (List(x), List(y)) => x == y,
            (Set(x), Set(y)) => x == y,
            (Map(x), Map(y)) => x == y,
            (Grid(x), Grid(y)) => x == y,
            (Range(x, u), Range(y, v)) => x == y && u == v,
            (Record(i, x), Record(j, y)) => i == j && x == y,
            (Variant(i, t, x), Variant(j, s, y)) => i == j && t == s && x == y,
            (Mutator(x), Mutator(y)) => Rc::ptr_eq(x, y),
            (PatternInput(x), PatternInput(y)) => Rc::ptr_eq(x, y),
            (Grammar(x), Grammar(y)) => Rc::ptr_eq(x, y),
            (Cursor(x), Cursor(y)) => Rc::ptr_eq(x, y),
            (Fn(x), Fn(y)) => Rc::ptr_eq(x, y),
            (Graph(x), Graph(y)) => Rc::ptr_eq(x, y),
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
            Text(s, _) => s.hash(state),
            Tuple(xs) => xs.hash(state),
            Record(id, fs) => {
                id.hash(state);
                fs.hash(state)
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
        match self {
            Self::Text(s, _) => write!(f, "{s:?}"),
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
