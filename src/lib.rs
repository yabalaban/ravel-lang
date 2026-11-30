//! Native and browser entry points share the bundle compiler and freestanding VM.
#[cfg(target_arch = "wasm32")]
mod browser;
mod wasm;
pub use ravel_engine::{
    compile_bundle, compile_with, eval, Diagnostic, Files, Program, PRELUDE_PATH,
};
use serde::{Serialize, Serializer};
pub use wasm::emit;

pub const PRELUDE: &str = include_str!("../std/prelude.rl");
pub fn standard_library() -> Files {
    Files::from([(PRELUDE_PATH.into(), PRELUDE.into())])
}

/// The original single-source convenience API executes with an empty resource map.
pub fn compile(path: &str, source: &str, prelude: &str) -> Result<Output, Diagnostic> {
    let program = compile_bundle(
        path,
        &Files::from([(path.into(), source.into())]),
        &Files::from([(PRELUDE_PATH.into(), prelude.into())]),
    )?;
    let result = eval::run(&program, &Files::new())?;
    Ok(Output { program, result })
}
#[derive(Debug)]
pub struct Output {
    program: Program,
    result: serde_json::Value,
}
impl Serialize for Output {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.result.serialize(s)
    }
}
impl Output {
    pub fn wasm(&self) -> Vec<u8> {
        emit(&self.program)
    }
}
