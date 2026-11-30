import {compile, run} from './compiler.mjs';

const source = document.querySelector('#program');
const result = document.querySelector('#result');
const button = document.querySelector('#run');
let assets;
async function get(path) {
    const response = await fetch(path);
    if (!response.ok) throw Error(`Could not load ${path}`);
    return response;
}
button.addEventListener('click', async () => {
    button.disabled = true;
    try {
        assets ??= Promise.all([
            get('./ravelc.wasm').then(r => r.arrayBuffer()).then(bytes => WebAssembly.compile(bytes)),
            get('./prelude.rl').then(r => r.text()),
        ]);
        const [compiler, prelude] = await assets;
        const program = await compile(compiler, 'main.rl', source.value, prelude);
        if (program.error) {
            const {message, source: span} = program.error;
            result.textContent = `${span.path}:${span.start.join(':')}  ${message}`;
        } else {
            const {parts} = await run(program.module);
            result.textContent = parts.map(p => `Part ${p.label}: ${p.value.Int}`).join('\n') || 'No parts declared.';
        }
    } catch (error) {
        result.textContent = error.message;
        assets = undefined;
    } finally { button.disabled = false; }
});
