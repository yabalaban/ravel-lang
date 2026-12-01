// Host only the two public compiler assets. CDP switches the page offline before
// it receives any project sources or resources, including the first test.
import {spawn} from 'node:child_process';
import {access, mkdtemp, readFile, rm} from 'node:fs/promises';
import {constants} from 'node:fs';
import {createServer} from 'node:http';
import {once} from 'node:events';
import {tmpdir} from 'node:os';
import {join} from 'node:path';

async function chromePath() {
    const candidates = process.env.RAVEL_CHROME
        ? [process.env.RAVEL_CHROME]
        : (process.env.PATH ?? '').split(':').flatMap(dir =>
            ['google-chrome', 'chromium', 'chromium-browser', 'chrome-headless-shell'].map(bin => join(dir, bin)));
    for (const path of candidates) {
        try { await access(path, constants.X_OK); return path; } catch {}
    }
    throw Error('Chromium is required for offline conformance. Set RAVEL_CHROME to its executable.');
}

async function connectDebugger(process) {
    const endpoint = await new Promise((resolve, reject) => {
        let log = '';
        // A cold hosted runner can take longer to start Chrome than to run a project.
        const timer = setTimeout(() => reject(Error('Chromium did not open a debugger: ' + log)), 60000);
        process.once('exit', code => { clearTimeout(timer); reject(Error('Chromium exited (' + code + '): ' + log)); });
        process.once('error', error => { clearTimeout(timer); reject(error); });
        process.stderr.on('data', chunk => {
            log = (log + chunk).slice(-4096);
            const match = /DevTools listening on (ws:\/\/[^\s]+)/.exec(log);
            if (match) { clearTimeout(timer); resolve(new URL(match[1])); }
        });
    });
    const targets = await (await fetch('http://' + endpoint.host + '/json/list')).json();
    const page = targets.find(target => target.type === 'page');
    if (!page) throw Error('Chromium opened without a page');
    const socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
        socket.addEventListener('open', resolve, {once: true});
        socket.addEventListener('error', reject, {once: true});
    });
    let next = 0;
    const pending = new Map();
    const events = new Map();
    socket.addEventListener('message', event => {
        const msg = JSON.parse(event.data);
        if (!msg.id) {
            events.get(msg.method)?.(msg.params);
            return;
        }
        const waiter = pending.get(msg.id);
        if (!waiter) return;
        clearTimeout(waiter.timer);
        pending.delete(msg.id);
        if (msg.error) waiter.reject(Error(msg.error.message));
        else waiter.resolve(msg.result);
    });
    socket.addEventListener('close', () => {
        for (const entry of pending.values()) { clearTimeout(entry.timer); entry.reject(Error('Chromium closed')); }
        pending.clear();
    });
    return {
        send(method, params = {}) {
            const id = ++next;
            return new Promise((resolve, reject) => {
                const timer = setTimeout(() => { pending.delete(id); reject(Error(method + ' timed out')); }, 30000);
                pending.set(id, {resolve, reject, timer});
                socket.send(JSON.stringify({id, method, params}));
            });
        },
        event(method) {
            return new Promise(resolve => events.set(method, data => { events.delete(method); resolve(data); }));
        },
        close() { socket.close(); },
    };
}

// This function is serialized into the test page. It uses browser-native APIs.
async function compileAndRun({files, library, resources}) {
    const built = await window.ravel.compile(window.compiler, 'main.rl', files, library);
    if (built.error) return {error: built.error};
    const bytes = built.module;
    if (!WebAssembly.validate(bytes)) throw Error('Browser compiler emitted invalid WebAssembly');
    const module = await WebAssembly.compile(bytes);
    if (WebAssembly.Module.imports(module).length !== 0) throw Error('Runnable module requires imports');
    const {exports: api} = await WebAssembly.instantiate(module, {});
    if (!(api.memory instanceof WebAssembly.Memory) || api.memory.buffer.constructor.name !== 'ArrayBuffer') {
        throw Error('Executable must use unshared linear memory');
    }
    for (const name of ['ravel_alloc', 'ravel_run', 'ravel_result_len']) {
        if (typeof api[name] !== 'function') throw Error('Missing ' + name);
    }
    const results = [];
    for (const inputs of resources) results.push(await window.ravel.run(bytes, inputs));
    return {results};
}

export async function offlineBrowser(compilerPath) {
    const binary = await chromePath();
    const [adapter, compiler] = await Promise.all([
        readFile(new URL('../../web/compiler.mjs', import.meta.url)), readFile(compilerPath),
    ]);
    const assets = new Map([
        ['/', ['text/html', '<!doctype html><meta charset=utf-8><title>Ravel conformance</title>']],
        ['/compiler.mjs', ['text/javascript', adapter]], ['/compiler.wasm', ['application/wasm', compiler]],
    ]);
    const server = createServer((req, res) => {
        const entry = assets.get(req.url);
        if (!entry) { res.writeHead(404).end(); return; }
        res.writeHead(200, {'content-type': entry[0]}).end(entry[1]);
    });
    server.listen(0, '127.0.0.1');
    await once(server, 'listening');
    const profile = await mkdtemp(join(tmpdir(), 'ravel-chromium-'));
    const chrome = spawn(binary, ['--headless', '--disable-gpu', '--no-sandbox', '--disable-dev-shm-usage',
        '--no-first-run', '--disable-background-networking', '--remote-debugging-port=0', '--user-data-dir=' + profile, 'about:blank'], {stdio:['ignore','ignore','pipe']});
    const exited = once(chrome, 'exit').catch(() => {});
    let cdp;
    async function close() {
        // Let Chromium flush its profile and stop its children before removal.
        const forceExit = setTimeout(() => chrome.kill('SIGKILL'), 4000);
        try {
            if (cdp) await cdp.send('Browser.close').catch(() => {});
            else chrome.kill();
            await exited;
        } finally {
            clearTimeout(forceExit);
            cdp?.close();
        }
        server.closeAllConnections();
        await new Promise(resolve => server.close(resolve));
        await rm(profile, {recursive:true, force:true, maxRetries:8, retryDelay:150});
    }
    try {
        cdp = await connectDebugger(chrome);
        async function evaluate(expression) {
            const answer = await cdp.send('Runtime.evaluate', {expression, awaitPromise: true, returnByValue: true});
            if (answer.exceptionDetails) throw Error(answer.exceptionDetails.exception?.description || answer.exceptionDetails.text);
            return answer.result.value;
        }
        await cdp.send('Page.enable');
        const load = cdp.event('Page.loadEventFired');
        await cdp.send('Page.navigate', {url: 'http://127.0.0.1:' + server.address().port + '/'});
        await load;
        await evaluate(`(async () => {
            window.ravel = await import('/compiler.mjs');
            window.compiler = await WebAssembly.compileStreaming(fetch('/compiler.wasm'));
            return true;
        })()`);
        await cdp.send('Network.enable');
        await cdp.send('Network.emulateNetworkConditions', {offline: true, latency: 0, uploadThroughput: 0, downloadThroughput: 0});
        if (await evaluate('navigator.onLine')) throw Error('Chromium remained online');
        const version = await cdp.send('Browser.getVersion');
        return {version: version.product, close, test: payload => evaluate('(' + compileAndRun.toString() + ')(' + JSON.stringify(payload) + ')')};
    } catch (error) { await close(); throw error; }
}
