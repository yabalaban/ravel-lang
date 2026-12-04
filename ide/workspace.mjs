import {createEditor} from './editor.mjs';
import {initLayout} from './layout.mjs';
import {runOutput, diagnostic} from './format.mjs';
import {asset, loadToolchain} from './toolchain.mjs';

const get = id => document.getElementById(id);
const workspace = get('ravel-workspace');
const layout = initLayout(workspace);
const starter = JSON.parse(get('workspace-seed').textContent);
let toolchain, library, worker, paused;
let phase = 'Loading compiler…';
const editor = createEditor(get('ide-editor'), {
    onChange() {
        if (paused) reset();
        get('ide-output').textContent = '';
        get('ide-location').textContent = '';
        editor.clearLocation();
        setPhase(toolchain ? 'Ready' : phase);
    },
    onStatus(message) {
        get('ide-notice').textContent = message;
        get('ide-notice').hidden = !message;
    },
});

function setPhase(value) {
    phase = value;
    const active = phase === 'Running…' || phase === 'Debugging…';
    get('ide-status').textContent = phase;
    get('ide-output').dataset.error = String(phase === 'Failed');
    get('ide-run').disabled = get('ide-debug').disabled = !toolchain || active || !!paused;
    get('ide-step').disabled = get('ide-continue').disabled = active || !paused;
    get('ide-stop').disabled = !active && !paused;
    editor.setLocked(active || !!paused);
}

function reset() {
    worker?.terminate();
    worker = null;
    paused = null;
    editor.clearLocation();
    get('ide-location').textContent = '';
    get('ide-locals').textContent = 'Pause to inspect bindings.';
    setPhase(toolchain ? 'Ready' : phase);
}

function stoppedAt(stop, printed = []) {
    paused = stop;
    const {path, start: [line, column]} = stop.source;
    get('ide-location').textContent = `${path}:${line}:${column}`;
    editor.showLocation(path, line, column);
    const list = document.createElement('dl');
    list.className = 'bindings';
    for (const {name, value} of stop.locals) {
        const row = document.createElement('div');
        const term = document.createElement('dt'), definition = document.createElement('dd');
        term.className = 'binding-name';
        definition.className = 'binding-value';
        term.textContent = name;
        definition.textContent = value;
        row.append(term, definition);
        list.append(row);
    }
    const locals = get('ide-locals');
    if (list.childElementCount) locals.replaceChildren(list);
    else locals.textContent = 'No local bindings yet.';
    if (stop.localsTruncated) locals.append('Additional bindings omitted.');
    const lines = [...printed];
    if (stop.reason === 'limit') lines.push('Debug step limit reached. Continue to inspect more statements.');
    get('ide-output').textContent = lines.join('\n');
    setPhase('Paused');
}

function failure(error) {
    const out = get('ide-output');
    reset();
    out.textContent = typeof error === 'string' ? error : diagnostic(error);
    if (typeof error === 'object') {
        const span = error.data ?? error.source;
        if (span) {
            get('ide-location').textContent = `${span.path}:${span.start[0]}:${span.start[1]}`;
            editor.showLocation(span.path, span.start[0], span.start[1]);
        }
    }
    setPhase('Failed');
    layout.showPane('output');
}

function receive(event) {
    if (event.currentTarget !== worker) return;
    const result = event.data;
    try {
        if (result.error || result.hostError) { failure(result.error ?? result.hostError); return; }
        if (result.paused) { stoppedAt(result.paused, result.printed); return; }
        paused = null;
        editor.clearLocation();
        get('ide-location').textContent = '';
        get('ide-locals').textContent = 'Pause to inspect bindings.';
        get('ide-output').textContent = runOutput(result);
        setPhase('Complete');
        layout.showPane('output');
    } catch (error) {
        failure(error.message);
    }
}

function execute(mode) {
    if (!toolchain || phase === 'Running…' || phase === 'Debugging…') return;
    const after = paused?.index ?? 0;
    const breakpoints = Object.entries(editor.breakpoints()).flatMap(([path, lines]) =>
        lines.map(line => ({path, line})));
    editor.clearLocation();
    get('ide-location').textContent = '';
    get('ide-output').textContent = '';
    get('ide-locals').textContent = 'Waiting for execution…';
    setPhase(mode === 'run' ? 'Running…' : 'Debugging…');
    try {
        if (!worker) {
            worker = new Worker(toolchain.workerURL, {type: 'module'});
            worker.addEventListener('message', receive);
            worker.addEventListener('error', event => {
                if (event.currentTarget === worker) failure(event.message || 'The compiler worker stopped.');
            });
        }
        worker.postMessage({
            compiler: toolchain.compiler, adapterURL: toolchain.adapterURL, library,
            ...editor.project(), debug: mode === 'run' ? undefined : {after, mode, breakpoints},
        });
    } catch (error) {
        failure(error.message);
    }
}

get('ide-run').addEventListener('click', () => execute('run'));
get('ide-debug').addEventListener('click', () => {
    layout.showPane('editor');
    execute('step');
});
get('ide-step').addEventListener('click', () => execute('step'));
get('ide-continue').addEventListener('click', () => execute('continue'));
get('ide-stop').addEventListener('click', () => {
    reset();
    get('ide-output').textContent = 'Execution stopped.';
    setPhase('Stopped');
});
workspace.addEventListener('keydown', event => {
    if ((event.metaKey || event.ctrlKey) && event.key === 'Enter' && !get('ide-run').disabled) {
        event.preventDefault();
        execute('run');
    }
});

editor.open('ide', starter);
setPhase(phase);
Promise.all([loadToolchain(), asset('./stdlib.json').then(r => r.json())]).then(([tools, sources]) => {
    toolchain = tools;
    library = sources;
    editor.setLibrary(library);
    setPhase('Ready');
}).catch(error => failure(error.message));
