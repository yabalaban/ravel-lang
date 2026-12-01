// Embed exactly the same source tree that is supplied to the browser compiler.
use std::{env, fs, path::Path};

fn collect(dir: &Path, paths: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("read std directory") {
        let entry = entry.expect("read std entry");
        let path = entry.path();
        if entry.file_type().expect("read entry type").is_dir() {
            collect(&path, paths);
        } else if path.extension().is_some_and(|ext| ext == "rl") {
            paths.push(
                path.strip_prefix("..")
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
            );
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=../std");
    let mut paths = Vec::new();
    collect(Path::new("../std"), &mut paths);
    paths.sort();
    let mut source = String::from("Files::from([\n");
    for path in paths {
        let relative = format!("/../{path}");
        source.push_str(&format!("({path:?}.into(), include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {relative:?})).into()),\n"));
    }
    source.push_str("])\n");
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("stdlib.rs"),
        source,
    )
    .expect("write bundled standard library");
}
