//! ABI v1. The linker installs the checked program in PROGRAM at instantiation.
use ravel_engine::{eval, Files, Program};
use serde::Deserialize;
use std::cell::RefCell;

thread_local! {
    static PROGRAM: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[no_mangle]
pub extern "C" fn ravel_program_alloc(len: usize) -> *mut u8 {
    PROGRAM.with_borrow_mut(|b| {
        b.resize(len, 0);
        b.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn ravel_alloc(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|b| {
        b.resize(len, 0);
        b.as_mut_ptr()
    })
}

#[derive(Deserialize)]
struct Request {
    resources: Files,
}

#[no_mangle]
pub extern "C" fn ravel_run(ptr: *const u8, len: usize) -> *const u8 {
    // Reject malformed host calls without dereferencing an arbitrary host offset.
    let req: Request = INPUT.with_borrow(|b| {
        assert!(
            ptr == b.as_ptr() && len == b.len(),
            "invalid Ravel request buffer"
        );
        serde_json::from_slice(b).expect("invalid Ravel host request")
    });
    let program = PROGRAM.with_borrow(|b| {
        let mut d = serde_json::Deserializer::from_slice(b);
        d.disable_recursion_limit();
        Program::deserialize(&mut d).expect("invalid linked program")
    });
    let out =
        eval::run(&program, &req.resources).unwrap_or_else(|e| serde_json::json!({"error":e}));
    OUTPUT.with_borrow_mut(|b| {
        *b = serde_json::to_vec(&out).unwrap();
        b.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn ravel_result_len() -> usize {
    OUTPUT.with_borrow(Vec::len)
}
