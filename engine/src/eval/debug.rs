//! Read a snapshot at a statement stop. The closest lexical binding wins.
use super::{Env, Value};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;

impl Env {
    /// Includes outer captures, preserving the distinction between data and
    /// callable or opaque values. This function never evaluates user code.
    pub fn inspect(&self) -> BTreeMap<String, Json> {
        let mut bindings = BTreeMap::new();
        let mut cursor = Some(self.clone());
        while let Some(env) = cursor {
            for (name, binding) in env.0.names.borrow().iter() {
                bindings.entry(name.clone()).or_insert_with(|| {
                    let value = binding.cell.borrow();
                    let repr = value.encode().unwrap_or_else(|| {
                        let kind = match &*value {
                            Value::Fn(..)
                            | Value::Method(..)
                            | Value::Primitive(..)
                            | Value::Ctor(..) => "function",
                            Value::Grammar(..) => "grammar",
                            Value::Graph(..) => "graph",
                            _ => "opaque",
                        };
                        json!({"opaque":kind})
                    });
                    json!({"mutable":binding.mutable,"value":repr})
                });
            }
            cursor = env.0.parent.clone();
        }
        bindings
    }
}
