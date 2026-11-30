//! Emit a standalone ABI v1 executable for a closed integer program.
use wasm_encoder::{
    BlockType, CodeSection, ConstExpr, DataSection, ExportKind, ExportSection, Function,
    FunctionSection, Instruction as I, MemorySection, MemoryType, Module, TypeSection, ValType,
};

pub(super) fn emit(result: &[u8]) -> Vec<u8> {
    let len = u32::try_from(result.len()).expect("result exceeds wasm32 address space");
    let mut module = Module::new();
    let mut types = TypeSection::new();
    types.ty().function([ValType::I32], [ValType::I32]);
    types
        .ty()
        .function([ValType::I32, ValType::I32], [ValType::I32]);
    types.ty().function([], [ValType::I32]);
    module.section(&types);
    let mut functions = FunctionSection::new();
    for index in 0..3 {
        functions.function(index);
    }
    module.section(&functions);

    // Leave the result in the initial pages. Each host allocation receives
    // fresh pages, so writing a request can never overwrite the result.
    let mut memories = MemorySection::new();
    memories.memory(MemoryType {
        minimum: u64::from(len).div_ceil(65536),
        maximum: None,
        memory64: false,
        shared: false,
        page_size_log2: None,
    });
    module.section(&memories);
    let mut exports = ExportSection::new();
    exports.export("memory", ExportKind::Memory, 0);
    for (index, name) in ["ravel_alloc", "ravel_run", "ravel_result_len"]
        .iter()
        .enumerate()
    {
        exports.export(name, ExportKind::Func, index as u32);
    }
    module.section(&exports);

    let mut alloc = Function::new([(1, ValType::I32)]);
    for instruction in [
        // ceil(unsigned byte_count / 65536), without overflowing i32.
        I::LocalGet(0),
        I::I32Const(16),
        I::I32ShrU,
        I::LocalGet(0),
        I::I32Const(65535),
        I::I32And,
        I::I32Eqz,
        I::I32Eqz,
        I::I32Add,
        I::MemoryGrow(0),
        I::LocalTee(1),
        I::I32Const(-1),
        I::I32Eq,
        I::If(BlockType::Empty),
        I::Unreachable,
        I::End,
        I::LocalGet(1),
        I::I32Const(16),
        I::I32Shl,
        I::End,
    ] {
        alloc.instruction(&instruction);
    }
    let mut code = CodeSection::new();
    code.function(&alloc);
    for constant in [0, len as i32] {
        let mut f = Function::new([]);
        f.instruction(&I::I32Const(constant)).instruction(&I::End);
        code.function(&f);
    }
    module.section(&code);
    let mut data = DataSection::new();
    data.active(0, &ConstExpr::i32_const(0), result.iter().copied());
    module.section(&data);
    module.finish()
}
