use super::*;

impl Context<'_> {
    pub(super) fn wrap(&self, id: &str, value: Value) -> Value {
        let field = self.program.private_records[id]
            .single_field
            .as_ref()
            .expect("checked wrapper");
        Value::Record(Some(id.into()), Rc::new([(field.clone(), value)].into()))
    }
    pub(crate) fn text(&self, s: Rc<str>, origin: Option<TextOrigin>) -> Value {
        self.wrap(crate::TEXT_TYPE, Value::scalars(s, origin))
    }
    pub(super) fn literal(&self, l: &Lit) -> Value {
        match l {
            Lit::Unit => Value::Unit,
            Lit::Bool(b) => Value::Bool(*b),
            Lit::Char(c) => Value::Char(*c),
            Lit::Text(s) => self.text(Rc::from(s.as_str()), None),
            Lit::Int(s) => Value::Int(s.replace('_', "").parse().expect("validated integer token")),
        }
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
            (Method(x), Method(y)) => Rc::ptr_eq(x, y),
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
