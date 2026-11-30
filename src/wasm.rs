//! Link a checked program into the freestanding runtime. An added start function
//! copies a passive data segment into a VM-owned allocation at instantiation.
use ravel_engine::Program;
use wasm_encoder::{
    DataCountSection, Encode, ExportKind, ExportSection, Function, Module, RawSection, StartSection,
};
use wasmparser::{Parser, Payload};

const VM: &[u8] = include_bytes!(env!("RAVEL_VM"));

fn append_entry(section: &[u8], entry: &[u8]) -> (u32, Vec<u8>) {
    let mut reader = wasmparser::BinaryReader::new(section, 0);
    let count = reader.read_var_u32().expect("valid VM section count");
    let mut appended = Vec::with_capacity(section.len() + entry.len() + 1);
    (count + 1).encode(&mut appended);
    appended.extend_from_slice(&section[reader.original_position() as usize..]);
    appended.extend_from_slice(entry);
    (count, appended)
}

pub fn emit(program: &Program) -> Vec<u8> {
    let image = serde_json::to_vec(program).expect("serializable Ravel program");
    let mut sections = std::collections::BTreeMap::new();
    let mut program_alloc = None;
    let mut exports = ExportSection::new();
    for payload in Parser::new(0).parse_all(VM) {
        let payload = payload.expect("valid bundled VM");
        if let Payload::ExportSection(reader) = &payload {
            for export in reader.clone() {
                let export = export.expect("valid bundled exports");
                match export.name {
                    "ravel_program_alloc" => program_alloc = Some(export.index),
                    "ravel_alloc" | "ravel_run" | "ravel_result_len" => {
                        exports.export(export.name, ExportKind::Func, export.index);
                    }
                    "memory" => {
                        exports.export("memory", ExportKind::Memory, export.index);
                    }
                    _ => (),
                }
            }
        }
        if let Some((id, range)) = payload.as_section() {
            if id != 0 {
                sections.insert(id, &VM[range.start as usize..range.end as usize]);
            }
        }
    }
    assert!(
        !sections.contains_key(&2) && !sections.contains_key(&8),
        "VM must be import-free with no start function"
    );
    // All type entries emitted by Rust are individual function types.
    let (start_type, types) = append_entry(sections[&1], &[0x60, 0, 0]);
    let mut index = Vec::new();
    start_type.encode(&mut index);
    let (start_fn, functions) = append_entry(sections[&3], &index);
    let mut segment = vec![1]; // passive data segment
    image.as_slice().encode(&mut segment);
    let (segment_id, data) = append_entry(sections.get(&11).copied().unwrap_or(&[0]), &segment);

    let len = i32::try_from(image.len()).expect("program exceeds Wasm32 memory");
    let mut start = Function::new([]);
    start
        .instructions()
        .i32_const(len)
        .call(program_alloc.expect("VM allocator export"))
        .i32_const(0)
        .i32_const(len)
        .memory_init(0, segment_id)
        .data_drop(segment_id)
        .end();
    let mut body = Vec::new();
    start.encode(&mut body);
    let (_, code) = append_entry(sections[&10], &body);
    let mut module = Module::new();
    // Core section order places DataCount before Code.
    for id in [1, 3, 4, 5, 6, 7, 8, 9, 12, 10, 11] {
        match id {
            7 => {
                module.section(&exports);
            }
            8 => {
                module.section(&StartSection {
                    function_index: start_fn,
                });
            }
            12 => {
                module.section(&DataCountSection {
                    count: segment_id + 1,
                });
            }
            _ => {
                let content = match id {
                    1 => &types[..],
                    3 => &functions,
                    10 => &code,
                    11 => &data,
                    _ => match sections.get(&id) {
                        Some(s) => s,
                        None => continue,
                    },
                };
                module.section(&RawSection { id, data: content });
            }
        }
    }
    module.finish()
}
