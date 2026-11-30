// The browser sends an in-memory adapter URL and a compiled WebAssembly.Module.
// An input edit reuses the existing executable; each run gets a fresh instance.
let previousSources, previousLibrary, executable;
self.onmessage = async ({data}) => {
    try {
        const {compile, run} = await import(data.adapterURL);
        const sources = JSON.stringify(data.sources);
        const library = JSON.stringify(data.library);
        if (!executable || sources !== previousSources || library !== previousLibrary) {
            const result = await compile(data.compiler, data.entry, data.sources, data.library);
            if (result.error) {
                self.postMessage({error: result.error});
                return;
            }
            executable = await WebAssembly.compile(result.module);
            previousSources = sources;
            previousLibrary = library;
        }
        self.postMessage(await run(executable, data.resources));
    } catch (error) {
        self.postMessage({hostError: error.message || String(error)});
    }
};
