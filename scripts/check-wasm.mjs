// Run the executable ABI probes from SPEC.md against compiled example modules.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';

const [artifacts] = process.argv.slice(2);
if (!artifacts) throw new Error('Usage: node scripts/check-wasm.mjs <artifact-directory>');

async function run(module, resources) {
    const { exports: api } = await WebAssembly.instantiate(module, {});
    assert.ok(api.memory instanceof WebAssembly.Memory);
    assert.ok(!(api.memory.buffer instanceof SharedArrayBuffer));
    const request = new TextEncoder().encode(JSON.stringify({ resources }));
    const input = api.ravel_alloc(request.length) >>> 0;
    new Uint8Array(api.memory.buffer, input, request.length).set(request);
    const output = api.ravel_run(input, request.length) >>> 0;
    const length = api.ravel_result_len() >>> 0;
    const bytes = new Uint8Array(api.memory.buffer, output, length);
    return JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes));
}

const fixtures = [
    ['depths', 'depths.txt'],
    ['assembly', 'program.txt'],
    ['maze', 'maze.txt'],
];
for (const [name, resource] of fixtures) {
    const dir = new URL(`../examples/${name}/`, import.meta.url);
    const bytes = await readFile(join(artifacts, name + '.wasm'));
    const module = await WebAssembly.compile(bytes);
    assert.deepEqual(WebAssembly.Module.imports(module), []);
    const input = await readFile(new URL(resource, dir), 'utf8');
    const answers = (await readFile(new URL('expected.txt', dir), 'utf8')).trim().split(/\r?\n/);
    const parts = answers.map((v, i) => ({ label: String(i + 1), value: { Int: v } }));
    assert.deepEqual(await run(module, { [resource]: input }), { parts });
    if (name === 'depths') {
        const zero = { Int: '0' };
        assert.deepEqual(await run(module, { [resource]: '7\r\n' }), {
            parts: [{ label: '1', value: zero }, { label: '2', value: zero }],
        });
        const failure = await run(module, { [resource]: '1\r\nx' });
        assert.deepEqual(Object.keys(failure), ['error']);
        assert.equal(failure.error.phase, 'run');
        assert.equal(failure.error.code, 'parse');
        assert.equal(failure.error.data.path, 'depths.txt');
        assert.deepEqual(failure.error.data.start, [2, 1]);
    }
    console.log(name + ': passed');
}
