//! Dense array storage. Scalar arrays may start as UTF-8 and materialize
//! individual Value slots only when a general array operation needs them.
use super::{TextOrigin, Value};
use std::{
    cell::OnceCell,
    ops::{Deref, DerefMut},
    rc::Rc,
};

#[derive(Clone)]
pub struct ArrayStorage {
    values: OnceCell<Vec<Value>>,
    utf8: OnceCell<Rc<str>>,
    origin: Option<TextOrigin>,
}

impl From<Vec<Value>> for ArrayStorage {
    fn from(values: Vec<Value>) -> Self {
        Self {
            values: values.into(),
            utf8: OnceCell::new(),
            origin: None,
        }
    }
}

impl ArrayStorage {
    fn packed(text: Rc<str>, origin: Option<TextOrigin>) -> Self {
        Self {
            utf8: text.into(),
            values: OnceCell::new(),
            origin,
        }
    }
    fn pack(&self) -> Option<&Rc<str>> {
        if self.utf8.get().is_none() {
            let values = self.values.get()?;
            let text = values
                .iter()
                .map(|v| {
                    if let Value::Char(c) = v {
                        Some(*c)
                    } else {
                        None
                    }
                })
                .collect::<Option<String>>()?;
            self.utf8.set(Rc::from(text)).ok()?;
        }
        self.utf8.get()
    }
}
impl Deref for ArrayStorage {
    type Target = Vec<Value>;
    fn deref(&self) -> &Self::Target {
        self.values.get_or_init(|| {
            self.utf8
                .get()
                .expect("initialized scalar storage")
                .chars()
                .map(Value::Char)
                .collect()
        })
    }
}
impl DerefMut for ArrayStorage {
    fn deref_mut(&mut self) -> &mut Self::Target {
        if self.values.get().is_none() {
            let _ = self.deref();
        }
        self.utf8.take();
        self.origin = None;
        self.values.get_mut().expect("initialized array storage")
    }
}
impl PartialEq for ArrayStorage {
    fn eq(&self, other: &Self) -> bool {
        match (self.utf8.get(), other.utf8.get()) {
            (Some(text), _) => other.pack() == Some(text),
            (_, Some(text)) => self.pack() == Some(text),
            _ => self.deref() == other.deref(),
        }
    }
}
impl Value {
    pub fn array(values: Vec<Value>) -> Self {
        Self::Array(Rc::new(values.into()))
    }

    pub(crate) fn text(s: Rc<str>, origin: Option<TextOrigin>) -> Self {
        Self::Record(
            Some(crate::TEXT_TYPE.into()),
            [(
                "scalars".into(),
                Self::Array(Rc::new(ArrayStorage::packed(s, origin))),
            )]
            .into(),
        )
    }
    pub(crate) fn as_text(&self) -> Option<(&Rc<str>, Option<&TextOrigin>)> {
        let Self::Record(Some(id), fields) = self else {
            return None;
        };
        if id != crate::TEXT_TYPE || fields.len() != 1 {
            return None;
        }
        let Self::Array(storage) = fields.get("scalars")? else {
            return None;
        };
        Some((storage.pack()?, storage.origin.as_ref()))
    }
}
