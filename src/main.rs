use ravel_lang::{compile_with, emit, eval, standard_library};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE:&str="ravel run ENTRY.rl [--root DIR] [--stdlib DIR]\nravel build ENTRY.rl -o OUTPUT.wasm [--root DIR] [--stdlib DIR]";

fn bundled(root: &Path, logical: &str) -> Result<String, String> {
    let path = root
        .join(logical)
        .canonicalize()
        .map_err(|_| format!("cannot open {logical}"))?;
    if !path.starts_with(root) {
        return Err(format!("{logical} resolves outside the bundle"));
    }
    fs::read_to_string(path).map_err(|e| format!("{logical}: {e}"))
}
fn execute(args: &[String]) -> Result<(), String> {
    let [command, entry, options @ ..] = args else {
        return Err(USAGE.into());
    };
    let mut dest = None;
    let mut root = None;
    let mut library = None;
    for pair in options.chunks(2) {
        let [key, value] = pair else {
            return Err(USAGE.into());
        };
        let slot = match key.as_str() {
            "-o" if command == "build" => &mut dest,
            "--root" => &mut root,
            "--stdlib" => &mut library,
            _ => return Err(USAGE.into()),
        };
        if slot.replace(PathBuf::from(value)).is_some() {
            return Err(format!("duplicate option {key}"));
        }
    }
    if !matches!(command.as_str(), "run" | "build") || (command == "build" && dest.is_none()) {
        return Err(USAGE.into());
    }
    let entry = Path::new(entry)
        .canonicalize()
        .map_err(|e| format!("{entry}: {e}"))?;
    let root = root
        .unwrap_or_else(|| entry.parent().unwrap().into())
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let logical = entry
        .strip_prefix(&root)
        .ok()
        .and_then(Path::to_str)
        .ok_or("entry outside project root or non-UTF-8 path")?
        .replace(std::path::MAIN_SEPARATOR, "/");
    let bundled_std = standard_library();
    let library = library
        .map(fs::canonicalize)
        .transpose()
        .map_err(|e| e.to_string())?;
    let program = compile_with(&logical, |path| {
        if let Some(name) = path.strip_prefix("std/") {
            match &library {
                Some(root) => bundled(root, name),
                None => bundled_std
                    .get(path)
                    .cloned()
                    .ok_or_else(|| format!("missing standard library module {path}")),
            }
        } else {
            bundled(&root, path)
        }
    })
    .map_err(|e| serde_json::json!({"error":e}).to_string())?;
    if let Some(dest) = dest {
        fs::write(&dest, emit(&program)).map_err(|e| format!("{}: {e}", dest.display()))?;
    } else {
        let result = eval::run_with_output(&program, &|path| bundled(&root, path).ok(), &|line| {
            eprintln!("{line}")
        })
        .map_err(|e| serde_json::json!({"error":e}).to_string())?;
        println!("{result}");
    }
    Ok(())
}
fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [a] if a == "--version" => {
            println!("ravel {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        [a] if a == "--help" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => (),
    }
    match execute(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
