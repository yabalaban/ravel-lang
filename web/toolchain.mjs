// Keep everything a worker needs in memory so Stop and later runs also work offline.
export async function asset(path) {
    const response = await fetch(path, {cache: 'no-cache'});
    if (!response.ok) throw Error(`Could not load ${path} (HTTP ${response.status}).`);
    return response;
}

export async function loadToolchain() {
    const [compiler, worker, adapter] = await Promise.all([
        asset('./ravelc.wasm').then(r => r.arrayBuffer()).then(WebAssembly.compile),
        asset('./demo-worker.mjs').then(r => r.text()),
        asset('./compiler.mjs').then(r => r.text()),
    ]);
    const script = source => URL.createObjectURL(new Blob([source], {type: 'text/javascript'}));
    return {compiler, workerURL: script(worker), adapterURL: script(adapter)};
}
