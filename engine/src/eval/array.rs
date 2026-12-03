//! Dense array storage. Scalar arrays may start as UTF-8 and materialize
//! individual Value slots only when a general array operation needs them.
use super::{TextOrigin, Value};
use std::{
    cell::{OnceCell, RefCell},
    ops::{Deref, DerefMut},
    rc::Rc,
};

#[derive(Clone)]
pub struct ArrayStorage {
    values: OnceCell<Vec<Value>>,
    utf8: OnceCell<Rc<PackedText>>,
}

// Keep the bytes, provenance and derived indexes together. A write drops
// this single cache on the edited copy, leaving all snapshots intact.
pub(crate) struct PackedText {
    pub bytes: Rc<str>,
    pub origin: Option<TextOrigin>,
    len: OnceCell<usize>,
    checkpoints: RefCell<Vec<usize>>,
}

impl PackedText {
    fn new(bytes: Rc<str>, origin: Option<TextOrigin>) -> Rc<Self> {
        Rc::new(Self {
            bytes,
            origin,
            len: OnceCell::new(),
            checkpoints: RefCell::default(),
        })
    }

    pub fn len(&self) -> usize {
        *self.len.get_or_init(|| self.bytes.chars().count())
    }

    // Entry k is the byte offset after (k + 1) * STEP scalars. Build only
    // the requested prefix. A random read in that prefix scans < STEP chars.
    pub fn offset(&self, index: usize) -> Option<usize> {
        const STEP: usize = 64;
        if index > self.bytes.len() {
            return None;
        }
        let mut checkpoints = self.checkpoints.borrow_mut();
        let block = index / STEP;
        let advance = |byte: usize, count: usize| {
            if count == 0 {
                return Some(byte);
            }
            let mut chars = self.bytes[byte..].chars();
            chars.nth(count - 1)?;
            Some(self.bytes.len() - chars.as_str().len())
        };
        while checkpoints.len() < block {
            let byte = checkpoints.last().copied().unwrap_or(0);
            checkpoints.push(advance(byte, STEP)?);
        }
        let byte = checkpoints[..block].last().copied().unwrap_or(0);
        advance(byte, index % STEP)
    }
}

impl From<Vec<Value>> for ArrayStorage {
    fn from(values: Vec<Value>) -> Self {
        Self {
            values: values.into(),
            utf8: OnceCell::new(),
        }
    }
}

impl ArrayStorage {
    fn packed(text: Rc<str>, origin: Option<TextOrigin>) -> Self {
        Self {
            utf8: PackedText::new(text, origin).into(),
            values: OnceCell::new(),
        }
    }
    fn pack(&self) -> Option<&PackedText> {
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
            self.utf8.set(PackedText::new(text.into(), None)).ok()?;
        }
        self.utf8.get().map(Rc::as_ref)
    }
}
impl Deref for ArrayStorage {
    type Target = Vec<Value>;
    fn deref(&self) -> &Self::Target {
        self.values.get_or_init(|| {
            self.utf8
                .get()
                .expect("initialized scalar storage")
                .bytes
                .chars()
                .map(Value::Char)
                .collect()
        })
    }
}
impl DerefMut for ArrayStorage {
    fn deref_mut(&mut self) -> &mut Self::Target {
        // Use ArrayStorage's implementation, not the one on &mut T.
        let _ = Self::deref(self);
        self.utf8.take();
        self.values.get_mut().expect("initialized array storage")
    }
}
impl PartialEq for ArrayStorage {
    fn eq(&self, other: &Self) -> bool {
        match (self.utf8.get(), other.utf8.get()) {
            (Some(text), _) => other.pack().is_some_and(|other| text.bytes == other.bytes),
            (_, Some(text)) => self.pack().is_some_and(|other| text.bytes == other.bytes),
            _ => self.deref() == other.deref(),
        }
    }
}
impl Value {
    pub fn array(values: Vec<Value>) -> Self {
        Self::Array(Rc::new(values.into()))
    }

    pub(crate) fn scalars(s: Rc<str>, origin: Option<TextOrigin>) -> Self {
        Self::Array(Rc::new(ArrayStorage::packed(s, origin)))
    }
    // A scalar array can use the same read paths as Text until materialized.
    pub(crate) fn packed_sequence(&self) -> Option<&PackedText> {
        match self {
            Self::Array(xs) if xs.values.get().is_none() => xs.utf8.get().map(Rc::as_ref),
            _ => self.packed_text(),
        }
    }
    pub(crate) fn as_text(&self) -> Option<(&Rc<str>, Option<&TextOrigin>)> {
        let text = self.packed_text()?;
        Some((&text.bytes, text.origin.as_ref()))
    }
    pub(crate) fn packed_text(&self) -> Option<&PackedText> {
        self.text_storage()?.pack()
    }
    // A stop must not allocate the UTF-8 cache for an entire scalar array.
    pub(super) fn text_prefix(&self, limit: usize) -> Option<String> {
        let storage = self.text_storage()?;
        if let Some(text) = storage.utf8.get() {
            return Some(text.bytes.chars().take(limit).collect());
        }
        storage
            .values
            .get()?
            .iter()
            .take(limit)
            .map(|v| match v {
                Value::Char(c) => Some(*c),
                _ => None,
            })
            .collect()
    }
    fn text_storage(&self) -> Option<&ArrayStorage> {
        let Self::Record(Some(id), fields) = self else {
            return None;
        };
        if id != crate::TEXT_TYPE || fields.len() != 1 {
            return None;
        }
        let Self::Array(storage) = fields.values().next()? else {
            return None;
        };
        Some(storage)
    }
}
