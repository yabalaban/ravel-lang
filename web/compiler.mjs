// One compiler instance per build keeps all returned bytes owned by the caller.
export async function compile(compiler, entry, source, prelude) {
    const {exports: api} = await WebAssembly.instantiate(compiler, {});
    const input = new TextEncoder().encode(JSON.stringify({entry, source, prelude}));
    const ptr = api.ravelc_input(input.length) >>> 0;
    new Uint8Array(api.memory.buffer, ptr, input.length).set(input);
    const status = api.ravelc_compile();
    const output = new Uint8Array(api.memory.buffer, api.ravelc_output() >>> 0, api.ravelc_output_len() >>> 0);
    if (status === 0) return {module: output.slice()};
    const text = new TextDecoder().decode(output);
    if (status === 1) return {error: JSON.parse(text)};
    throw Error(text);
}
export async function run(bytes, resources = {}) {
    const {instance} = await WebAssembly.instantiate(bytes, {});
    const api = instance.exports;
    const input = new TextEncoder().encode(JSON.stringify({resources}));
    const ptr = api.ravel_alloc(input.length) >>> 0;
    new Uint8Array(api.memory.buffer, ptr, input.length).set(input);
    const out = api.ravel_run(ptr, input.length) >>> 0;
    return JSON.parse(new TextDecoder().decode(new Uint8Array(api.memory.buffer, out, api.ravel_result_len() >>> 0)));
}
