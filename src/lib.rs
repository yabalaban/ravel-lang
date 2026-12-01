//! Native and browser entry points share the bundle compiler and freestanding VM.
#[cfg(target_arch = "wasm32")]
mod browser;
mod wasm;
pub use ravel_engine::{
    compile_bundle, compile_with, eval, standard_library, Diagnostic, Files, Program, PRELUDE_PATH,
};
use serde::{Serialize, Serializer};
pub use wasm::emit;

pub const PRELUDE: &str = include_str!("../std/prelude.rl");

/// The original single-source convenience API executes with an empty resource map.
pub fn compile(path: &str, source: &str, prelude: &str) -> Result<Output, Diagnostic> {
    let mut library = standard_library();
    library.insert(PRELUDE_PATH.into(), prelude.into());
    let program = compile_bundle(path, &Files::from([(path.into(), source.into())]), &library)?;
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
