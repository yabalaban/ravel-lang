// Build the same freestanding VM for native and browser compilers. A separate
// target directory lets Cargo build the nested package without locking itself.
use std::{env, path::PathBuf, process::Command};
fn main() {
    for path in [
        "engine/src",
        "engine/build.rs",
        "std",
        "engine/Cargo.toml",
        "runtime/src",
        "runtime/Cargo.toml",
        "runtime/Cargo.lock",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("vm");
    let status = Command::new(env::var_os("CARGO").unwrap())
        .args([
            "build",
            "--manifest-path",
            "runtime/Cargo.toml",
            "--lib",
            "--locked",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--target-dir",
        ])
        .arg(&out)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .status()
        .expect("launch cargo for the Ravel runtime");
    assert!(
        status.success(),
        "Wasm runtime build failed; see Cargo's diagnostic above"
    );
    println!(
        "cargo:rustc-env=RAVEL_VM={}",
        out.join("wasm32-unknown-unknown/release/ravel_runtime.wasm")
            .display()
    );
}
