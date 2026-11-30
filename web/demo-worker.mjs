// The browser sends an in-memory adapter URL and a compiled WebAssembly.Module.
// An input edit reuses the existing executable; each run gets a fresh instance.
let previousEntry, previousSources, previousLibrary, executable;
self.onmessage = async ({data}) => {
    try {
        const {compile, run, debug} = await import(data.adapterURL);
        if (data.debug) {
            self.postMessage(await debug(data.compiler, data.entry, data.sources, data.library, data.resources, data.debug));
            return;
        }
        const sources = JSON.stringify(data.sources);
        const library = JSON.stringify(data.library);
        if (!executable || data.entry !== previousEntry || sources !== previousSources || library !== previousLibrary) {
            const result = await compile(data.compiler, data.entry, data.sources, data.library);
            if (result.error) {
                self.postMessage({error: result.error});
                return;
            }
            executable = await WebAssembly.compile(result.module);
            previousEntry = data.entry;
            previousSources = sources;
            previousLibrary = library;
        }
        self.postMessage(await run(executable, data.resources));
    } catch (error) {
        self.postMessage({hostError: error.message || String(error)});
    }
};
