use serde::Deserialize;
use std::cell::RefCell;
thread_local! {static BUFFER: RefCell<Vec<u8>>=const { RefCell::new(Vec::new()) };}
#[derive(Deserialize)]
struct Request {
    entry: String,
    sources: crate::Files,
    library: crate::Files,
}
#[no_mangle]
pub extern "C" fn ravelc_input(len: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|b| {
        b.resize(len, 0);
        b.as_mut_ptr()
    })
}
#[no_mangle]
pub extern "C" fn ravelc_compile() -> u32 {
    BUFFER.with_borrow_mut(|b| {
        let req: Request = match serde_json::from_slice(b) {
            Ok(x) => x,
            Err(e) => {
                *b = e.to_string().into_bytes();
                return 2;
            }
        };
        match crate::compile_bundle(&req.entry, &req.sources, &req.library) {
            Ok(p) => {
                *b = crate::emit(&p);
                0
            }
            Err(e) => {
                *b = serde_json::to_vec(&e).unwrap();
                1
            }
        }
    })
}
#[derive(Deserialize)]
struct DebugRequest {
    #[serde(flatten)]
    build: Request,
    resources: crate::Files,
    command: crate::eval::debug::Command,
}

#[no_mangle]
pub extern "C" fn ravelc_debug() -> u32 {
    BUFFER.with_borrow_mut(|b| {
        let req: DebugRequest = match serde_json::from_slice(b) {
            Ok(request) => request,
            Err(e) => {
                *b = e.to_string().into_bytes();
                return 2;
            }
        };
        let result =
            crate::compile_bundle(&req.build.entry, &req.build.sources, &req.build.library)
                .and_then(|program| crate::eval::debug::run(&program, &req.resources, req.command));
        match result {
            Ok(stop_or_parts) => {
                *b = serde_json::to_vec(&stop_or_parts).unwrap();
                0
            }
            Err(diagnostic) => {
                *b = serde_json::to_vec(&diagnostic).unwrap();
                1
            }
        }
    })
}

#[no_mangle]
pub extern "C" fn ravelc_output() -> *const u8 {
    BUFFER.with_borrow(|b| b.as_ptr())
}
#[no_mangle]
pub extern "C" fn ravelc_output_len() -> usize {
    BUFFER.with_borrow(|b| b.len())
}
