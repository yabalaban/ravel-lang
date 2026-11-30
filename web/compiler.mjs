// A fresh instance owns each build and run. Copy the result before dropping it.
const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', {fatal: true});
async function instance(module) {
    const result = await WebAssembly.instantiate(module, {});
    return (result.instance ?? result).exports;
}
export async function compile(compiler, entry, sources, library) {
    // The original single-file overload is convenient for small demos.
    if (typeof sources === 'string') sources = {[entry]: sources};
    if (typeof library === 'string') library = {'std/prelude.rl': library};
    const api = await instance(compiler);
    const input = encoder.encode(JSON.stringify({entry, sources, library}));
    const ptr = api.ravelc_input(input.length) >>> 0;
    new Uint8Array(api.memory.buffer, ptr, input.length).set(input);
    const status = api.ravelc_compile();
    const output = new Uint8Array(api.memory.buffer, api.ravelc_output() >>> 0, api.ravelc_output_len() >>> 0);
    if (status === 0) return {module: output.slice()};
    if (status === 1) return {error: JSON.parse(decoder.decode(output))};
    throw Error(decoder.decode(output));
}
export async function run(module, resources = {}) {
    const api = await instance(module);
    const input = encoder.encode(JSON.stringify({resources}));
    const ptr = api.ravel_alloc(input.length) >>> 0;
    new Uint8Array(api.memory.buffer, ptr, input.length).set(input);
    const out = api.ravel_run(ptr, input.length) >>> 0;
    return JSON.parse(decoder.decode(new Uint8Array(api.memory.buffer, out, api.ravel_result_len() >>> 0)));
}
