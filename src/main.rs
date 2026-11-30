use ravel_lang::{compile, PRELUDE};
use std::{env, fs, process::ExitCode};
fn execute(path: &str, out: Option<&str>) -> Result<(), String> {
    let source = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let program = compile(path, &source, PRELUDE)
        .map_err(|error| serde_json::json!({"error":error}).to_string())?;
    if let Some(dest) = out {
        fs::write(dest, program.wasm()).map_err(|e| format!("{dest}: {e}"))?;
    } else {
        println!("{}", serde_json::to_string(&program).unwrap());
    }
    Ok(())
}
fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let result = match args.as_slice() {
        [cmd, path] if cmd == "run" => execute(path, None),
        [cmd, path, flag, dest] if cmd == "build" && flag == "-o" => execute(path, Some(dest)),
        _ => {
            eprintln!("Usage: ravel run ENTRY.rl | ravel build ENTRY.rl -o OUTPUT.wasm");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
