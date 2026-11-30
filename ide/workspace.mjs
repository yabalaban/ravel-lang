import {createEditor} from './editor.mjs';
import {display, diagnostic} from './format.mjs';
import {asset, loadToolchain} from './toolchain.mjs';

const get = id => document.getElementById(id);
const workspace = get('ravel-workspace');
const aoc = workspace.classList.contains('is-aoc');
const starter = JSON.parse(get('workspace-seed').textContent);
let toolchain, library, worker, paused, year, day;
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

function stoppedAt(stop) {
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
    get('ide-output').textContent = stop.reason === 'limit' ? 'Debug step limit reached. Continue to inspect more statements.' : '';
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
}

function receive(event) {
    if (event.currentTarget !== worker) return;
    const result = event.data;
    try {
        if (result.error || result.hostError) { failure(result.error ?? result.hostError); return; }
        if (result.paused) { stoppedAt(result.paused); return; }
        paused = null;
        editor.clearLocation();
        get('ide-location').textContent = '';
        get('ide-locals').textContent = 'Pause to inspect bindings.';
        get('ide-output').textContent = result.parts.map(p => `Part ${p.label}: ${display(p.value)}`).join('\n') || 'No parts declared.';
        setPhase('Complete');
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
get('ide-debug').addEventListener('click', () => execute('step'));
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

function selectDay(y, d) {
    get('ide-notice').hidden = true;
    reset();
    year = y;
    day = d;
    get('aoc-year').value = year;
    get('aoc-day').value = day;
    const url = `https://adventofcode.com/${year}/day/${day}`;
    get('aoc-open').href = url;
    get('aoc-frame').title = `Advent of Code ${year}, day ${day}`;
    if (get('aoc-frame').getAttribute('src') !== url) get('aoc-frame').src = url;
    const seed = year === 2021 && day === 1 ? starter.depths : {
        entry: 'main.rl',
        sources: {'main.rl': 'let input = #resource("input.txt")\n\n// Solve this day here.\npart 1 = 0\n'},
        resources: {'input.txt': ''},
    };
    editor.open(`aoc/${year}/${day}`, seed);
    get('ide-output').textContent = '';
}

function validDay(y, d) {
    return Number.isInteger(y) && y >= 2015 && y <= new Date().getUTCFullYear()
        && Number.isInteger(d) && d >= 1 && d <= 25;
}

function openDayFromURL() {
    const query = new URLSearchParams(location.search);
    let y = Number(query.get('year')), d = Number(query.get('day'));
    if (!validDay(y, d)) {
        let last;
        try { last = JSON.parse(localStorage.getItem('ravel:aoc:last-day')); } catch {}
        [y, d] = Array.isArray(last) && validDay(...last) ? last : [2021, 1];
    }
    selectDay(y, d);
    const url = new URL(location.href);
    url.searchParams.set('year', y);
    url.searchParams.set('day', d);
    history.replaceState(null, '', url);
    try { localStorage.setItem('ravel:aoc:last-day', JSON.stringify([y, d])); } catch {}
}

if (aoc) {
    get('aoc-year').max = new Date().getUTCFullYear();
    openDayFromURL();
    get('aoc-picker').addEventListener('submit', event => {
        event.preventDefault();
        const y = get('aoc-year').valueAsNumber, d = get('aoc-day').valueAsNumber;
        if (!validDay(y, d) || (year === y && day === d)) return;
        const url = new URL(location.href);
        url.searchParams.set('year', y);
        url.searchParams.set('day', d);
        history.pushState(null, '', url);
        openDayFromURL();
    });
    window.addEventListener('popstate', openDayFromURL);
    get('aoc-switch').addEventListener('click', event => {
        const show = workspace.classList.toggle('show-puzzle');
        const button = event.currentTarget;
        button.setAttribute('aria-expanded', String(show));
        button.textContent = show ? 'Show editor' : 'Show puzzle';
    });
} else {
    editor.open('ide', starter.ide);
}
setPhase(phase);
Promise.all([loadToolchain(), asset('./prelude.rl').then(r => r.text())]).then(([tools, prelude]) => {
    toolchain = tools;
    library = {'std/prelude.rl': prelude};
    editor.setLibrary(library);
    setPhase('Ready');
}).catch(error => failure(error.message));
