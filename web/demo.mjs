import {highlight} from './highlight.mjs';

const element = id => document.getElementById(id);
const editor = element('program'), ink = element('ink'), picker = element('example');
const runButton = element('run'), stopButton = element('stop'), uploadButton = element('upload');
let worker, bundle, runtime, fileName, example, working = new Map(), pending = false;
let workerURL, adapterURL;
let runNumber = 0, revision = 0, currentRun;
const runStatus = element('run-status');
const heroRun = element('try-example'), starterHint = element('starter-hint');
const starterKey = element('playground').dataset.starter;
const exampleIntro = element('example-intro');
const starterIntro = exampleIntro.textContent;

function edited() {
    starterHint.hidden = true;
    revision++;
    if (currentRun && !pending) runStatus.textContent = 'Edited · run again';
}

function finished(outcome) {
    const duration = Math.round(performance.now() - currentRun.start);
    const changed = revision !== currentRun.revision ? ' · edited since run' : '';
    runStatus.textContent = `Run ${currentRun.number} ${outcome} · ${duration} ms${changed}`;
    busy(false);
}

function output(message, error = false) {
    element('result').textContent = message;
    element('result').dataset.error = String(error);
}

function redraw() {
    if (fileName?.endsWith('.rl')) ink.innerHTML = highlight(editor.value) + '\n';
    else ink.textContent = editor.value + '\n';
    syncScroll();
}

function syncScroll() {
    ink.scrollTop = editor.scrollTop;
    ink.scrollLeft = editor.scrollLeft;
}

function showFile(name) {
    const doc = working.get(example);
    fileName = name;
    editor.value = doc.sources[name] ?? doc.resources[name];
    const lines = editor.value.split('\n').length;
    element('playground').style.setProperty('--file-height', (2 + Math.min(22, lines) * 1.39) + 'rem');
    editor.readOnly = false;
    editor.setAttribute('aria-label', `Edit ${name}`);
    editor.scrollTop = editor.scrollLeft = 0;
    const names = [
        'main.rl',
        ...Object.keys(doc.sources).filter(n => n !== 'main.rl'),
        ...Object.keys(doc.resources),
    ];
    element('files').replaceChildren(...names.map(path => {
        const tab = document.createElement('button');
        tab.textContent = path;
        tab.setAttribute('aria-pressed', String(path === name));
        tab.addEventListener('click', () => showFile(path));
        return tab;
    }));
    redraw();
}

function selectExample(name) {
    if (pending) stop();
    example = name;
    exampleIntro.textContent = name === starterKey ? starterIntro :
        (bundle.examples[name].description ?? 'Follow this tour example in the editor. Change a value and run it again to see what it does.');
    starterHint.hidden = true;
    picker.value = name;
    if (!working.has(name)) working.set(name, structuredClone(bundle.examples[name]));
    showFile('main.rl');
    runStatus.textContent = '';
    currentRun = undefined;
    revision = 0;
    output('Click Run to see the answers.');
}

function busy(value) {
    pending = value;
    runButton.disabled = heroRun.disabled = value;
    stopButton.hidden = !value;
    element('playground').setAttribute('aria-busy', String(value));
}

function stop() {
    worker?.terminate();
    worker = undefined;
    busy(false);
    if (currentRun) runStatus.textContent = `Run ${currentRun.number} stopped`;
    output('Stopped.');
}

async function runExample() {
    if (!runtime || pending) return;
    const doc = working.get(example);
    try {
        currentRun = {number: ++runNumber, revision, start: performance.now()};
        busy(true);
        starterHint.hidden = true;
        runStatus.textContent = `Run ${runNumber} in progress`;
        output('Running…');
        if (!worker) {
            worker = new Worker(workerURL, {type: 'module'});
            worker.addEventListener('message', ({currentTarget, data}) => {
                if (currentTarget !== worker) return;
                finished(data.error || data.hostError ? 'failed' : 'complete');
                if (data.error) output(diagnostic(data.error), true);
                else if (data.hostError) output(data.hostError, true);
                else {
                    output(data.parts.map(p => `Part ${p.label}: ${display(p.value)}`).join('\n') || 'No parts declared.');
                    starterHint.hidden = example !== starterKey ||
                        doc.sources['main.rl'] !== bundle.examples[starterKey].sources['main.rl'];
                }
            });
            worker.addEventListener('error', error => {
                if (error.currentTarget !== worker) return;
                worker.terminate();
                worker = undefined;
                finished('failed');
                output(error.message || 'The compiler worker stopped.', true);
            });
        }
        worker.postMessage({adapterURL, compiler: runtime, entry: 'main.rl', sources: doc.sources, resources: doc.resources, library: bundle.library});
    } catch (error) {
        worker?.terminate();
        worker = undefined;
        finished('failed');
        output(error.message, true);
    }
}

function display(value) {
    const [type, item] = Object.entries(value)[0];
    switch (type) {
        case 'Unit': return '()';
        case 'Int': case 'Bool': case 'Char': case 'Text': return String(item);
        case 'List': case 'Set': return '[' + item.map(display).join(', ') + ']';
        case 'Tuple': return '(' + item.map(display).join(', ') + ')';
        case 'Grid': return item.map(row => row.map(display).join(' ')).join('\n');
        case 'Record': return (item.type?.split('::').pop() ?? '') + '{' +
            Object.entries(item.fields).map(([k,v]) => k + ': ' + display(v)).join(', ') + '}';
        case 'Map': return '{' + item.map(([k,v]) => display(k) + ': ' + display(v)).join(', ') + '}';
        case 'Range': return item.join('..');
        case 'Variant': return item.tag + (item.args.length ? '(' + item.args.map(display).join(', ') + ')' : '');
        default: return JSON.stringify(value);
    }
}

function diagnostic({source, data, phase, code, message}) {
    const location = s => s.path + ':' + s.start.join(':');
    let text = `${location(source)}  [${phase}/${code}] ${message}`;
    if (data) {
        const indent = Math.max(0, data.start[1] - 1);
        const sameLine = data.end[0] === data.start[0];
        const width = sameLine ? Math.max(1, data.end[1] - data.start[1]) : 1;
        text += `\n${location(data)}\n${data.excerpt}\n${' '.repeat(indent)}${'^'.repeat(width)}`;
    }
    return text;
}

async function asset(path) {
    const response = await fetch(path);
    if (!response.ok) throw Error(`Could not load ${path} (HTTP ${response.status}).`);
    return response;
}

async function initialize() {
    try {
        // Keep the modules in memory so stopping a worker can be followed by a
        // fresh offline build, even when the browser cannot fetch scripts.
        const [data, wasm, workerScript, adapterScript] = await Promise.all([
            asset('./bundle.json').then(r => r.json()),
            asset('./ravelc.wasm').then(r => r.arrayBuffer()).then(WebAssembly.compile),
            asset('./demo-worker.mjs').then(r => r.text()),
            asset('./compiler.mjs').then(r => r.text()),
        ]);
        bundle = data;
        runtime = wasm;
        const script = source => URL.createObjectURL(new Blob([source], {type:'text/javascript'}));
        workerURL = script(workerScript);
        adapterURL = script(adapterScript);
        picker.replaceChildren(...Object.entries(bundle.examples).map(([key, entry]) => new Option(entry.title, key)));
        const requested = new URLSearchParams(location.search).get('example');
        selectExample(Object.hasOwn(bundle.examples, requested) ? requested : starterKey);
        picker.disabled = runButton.disabled = uploadButton.disabled = false;
        return true;
    } catch (error) {
        heroRun.disabled = true;
        output(`Could not start the playground. ${error.message}`, true);
        return false;
    }
}
editor.addEventListener('input', () => {
    const doc = working.get(example);
    const files = Object.hasOwn(doc.sources, fileName) ? doc.sources : doc.resources;
    files[fileName] = editor.value;
    edited();
    redraw();
});
editor.addEventListener('scroll', syncScroll);
editor.addEventListener('keydown', event => {
    if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
        event.preventDefault();
        runExample();
    }
});
picker.addEventListener('change', () => selectExample(picker.value));
runButton.addEventListener('click', runExample);
stopButton.addEventListener('click', stop);
uploadButton.addEventListener('click', () => element('file').click());
element('file').addEventListener('change', async event => {
    const file = event.target.files[0];
    if (!file) return;
    const doc = working.get(example);
    const inputs = Object.keys(doc.resources);
    const target = inputs.includes(fileName) ? fileName : inputs.length === 1 ? inputs[0] : file.name;
    try {
        if (Object.hasOwn(doc.sources, target)) throw Error(`${target} is a source file. Choose a separate input file.`);
        doc.resources[target] = new TextDecoder('utf-8', {fatal:true, ignoreBOM:true}).decode(await file.arrayBuffer());
        if (doc === working.get(example)) {
            showFile(target);
            edited();
            output(`Loaded ${file.name} as ${target}.`);
        }
    } catch (error) { output(error.message, true); }
    event.target.value = '';
});
// The hero can accept the first click while the compiler is still loading.
const ready = initialize();
heroRun.disabled = false;
heroRun.addEventListener('click', async () => {
    heroRun.disabled = true;
    const result = element('result');
    result.focus({preventScroll: true});
    result.scrollIntoView({block: 'nearest'});
    if (await ready) runExample();
});
