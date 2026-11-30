//! Ravel's first compiler subset folds closed integer expressions.
#[cfg(target_arch = "wasm32")]
mod browser;
mod parser;
mod wasm;
use serde::Serialize;
use std::collections::BTreeMap;

pub const PRELUDE: &str = include_str!("../std/prelude.rl");

#[derive(Debug, Serialize)]
pub struct Span {
    pub path: String,
    pub start: [usize; 2],
    pub end: [usize; 2],
}
#[derive(Debug, Serialize)]
pub struct Diagnostic {
    pub phase: &'static str,
    pub code: &'static str,
    pub source: Span,
    pub message: String,
}
#[derive(Debug, Serialize)]
pub struct Output {
    pub parts: Vec<Part>,
}
#[derive(Debug, Serialize)]
pub struct Part {
    pub label: String,
    pub value: Value,
}
#[derive(Debug, Serialize)]
pub enum Value {
    Int(String),
}

pub fn compile(path: &str, source: &str, prelude: &str) -> Result<Output, Diagnostic> {
    let mut names = BTreeMap::new();
    parser::module("std/prelude.rl", prelude, true, &mut names)?;
    Ok(Output {
        parts: parser::module(path, source, false, &mut names)?,
    })
}

impl Output {
    pub fn wasm(&self) -> Vec<u8> {
        wasm::emit(&serde_json::to_vec(self).expect("integer output serializes"))
    }
}
