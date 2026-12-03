import {highlight, highlightVocabulary} from './highlight.mjs';

import {completions, fragmentTargets, libraryCompletions} from './completion.mjs';

const storagePrefix = 'ravel.ide.draft.v1:';
const highlightLimit = 160_000;
let nextEditor = 0;

function filePath(text) {
    if (!text || text.startsWith('/') || text.includes('\\') || /^[A-Za-z]:/.test(text) || /[\u0000-\u001f]/.test(text)) {
        throw Error('Enter a relative path, such as geometry.rl or inputs/map.txt.');
    }
    const parts = [];
    for (const piece of text.split('/')) {
        if (!piece || piece === '.') continue;
        if (piece === '..') {
            if (!parts.length) throw Error('The path must stay inside the project.');
            parts.pop();
        } else {
            parts.push(piece);
        }
    }
    if (!parts.length) throw Error('Enter a filename.');
    if (parts[0] === 'std') throw Error('The std/ directory belongs to the standard library.');
    return parts.join('/');
}

function files(value) {
    if (!value || Array.isArray(value) || typeof value !== 'object') throw Error('Invalid project files.');
    const result = Object.create(null);
    for (const [path, text] of Object.entries(value)) {
        if (typeof text !== 'string' || filePath(path) !== path) throw Error('Invalid project file.');
        result[path] = text;
    }
    return result;
}

function projectCopy(value) {
    const sources = files(value.sources);
    const resources = files(value.resources);
    if (!Object.hasOwn(sources, value.entry) || Object.keys(resources).some(path => Object.hasOwn(sources, path))) {
        throw Error('Invalid project entry or duplicate file.');
    }
    return {entry: value.entry, sources, resources};
}

function lineOffsets(text) {
    const starts = [0];
    let index = -1;
    while ((index = text.indexOf('\n', index + 1)) !== -1) starts.push(index + 1);
    return starts;
}

// Carry breakpoints on unchanged trailing lines across inserts and deletes.
function shiftBreakpoints(points, before, after) {
    if (!points.length) return points;
    const oldLines = before.split('\n');
    const newLines = after.split('\n');
    if (oldLines.length === newLines.length) return points;
    let head = 0, tail = 0;
    while (head < Math.min(oldLines.length, newLines.length) && oldLines[head] === newLines[head]) head++;
    while (tail < Math.min(oldLines.length, newLines.length) - head &&
           oldLines[oldLines.length - tail - 1] === newLines[newLines.length - tail - 1]) tail++;
    return points.flatMap(line => {
        if (line <= head) return [line];
        if (line > oldLines.length - tail) return [line + newLines.length - oldLines.length];
        return line <= newLines.length - tail ? [line] : [];
    });
}

export function createEditor(root, {onChange = () => {}, onStatus = () => {}} = {}) {
    root.classList.add('ide-editor');
    root.innerHTML = `
        <div class="editor-toolbar">
          <div class="editor-files" role="group" aria-label="Project files"></div>
          <div class="editor-actions"><button type="button" data-suggest title="Show completions (Ctrl+Space)" aria-keyshortcuts="Control+Space">Suggest</button><button type="button" data-new>New file</button><button type="button" data-upload>Load input…</button><input type="file" hidden></div>
        </div>
        <form class="editor-new-file" hidden>
          <input aria-label="File path" placeholder="geometry.rl or inputs/map.txt" required autocapitalize="off" autocomplete="off" spellcheck="false">
          <button type="submit">Add file</button><button type="button" data-cancel>Cancel</button>
        </form>
        <div class="editor-surface">
          <div class="editor-gutter" role="group" aria-label="Line breakpoints"></div>
          <div class="editor-code">
            <div class="editor-current-line" aria-hidden="true" hidden></div>
            <pre class="editor-highlight" aria-hidden="true"></pre>
            <textarea class="editor-input" aria-label="Source editor" aria-autocomplete="list" spellcheck="false" autocapitalize="off" autocorrect="off" autocomplete="off" wrap="off"></textarea>
            <div class="editor-suggestions" role="listbox" aria-label="Completions" hidden></div>
          </div>
        </div>`;
    const find = selector => root.querySelector(selector);
    const tabs = find('.editor-files'), gutter = find('.editor-gutter'), ink = find('.editor-highlight');
    const editor = find('.editor-input'), surface = find('.editor-surface'), marker = find('.editor-current-line');
    const newButton = find('[data-new]'), uploadButton = find('[data-upload]'), fileInput = find('[type=file]');
    const suggestButton = find('[data-suggest]');
    const form = find('form'), pathInput = form.querySelector('input'), suggestions = find('.editor-suggestions');
    suggestions.id = 'ravel-completions-' + ++nextEditor;
    editor.setAttribute('aria-controls', suggestions.id);
    const unsaved = new Map();
    let id, project, path, points = {}, pause, locked = false, offsets = [0];
    let revision = 0, dirty = false, timer, gutterSignature, library = [], librarySources = {}, vocabulary = highlightVocabulary();
    let offered = [], active = 0, prefixStart = 0, prefixEnd = 0;
    const measure = document.createElement('canvas').getContext('2d');

    function isSource(name = path) { return Object.hasOwn(project.sources, name); }
    function currentFiles() { return isSource() ? project.sources : project.resources; }

    function save() {
        clearTimeout(timer);
        if (!dirty) return;
        const draft = {project, breakpoints: points};
        try {
            localStorage.setItem(storagePrefix + id, JSON.stringify(draft));
            unsaved.delete(id);
        } catch {
            unsaved.set(id, draft);
            onStatus('Browser storage is unavailable or full. This draft will be lost if you reload or leave this page.');
        }
        dirty = false;
    }

    function changed(content) {
        dirty = true;
        clearTimeout(timer);
        timer = setTimeout(save, 180);
        if (content) onChange();
    }
    window.addEventListener('pagehide', save);
    document.addEventListener('visibilitychange', () => { if (document.hidden) save(); });

    function closeSuggestions() {
        offered = [];
        suggestions.hidden = true;
        editor.removeAttribute('aria-activedescendant');
    }

    function showFile(name) {
        if (!Object.hasOwn(project.sources, name) && !Object.hasOwn(project.resources, name)) return;
        path = name;
        suggestButton.disabled = locked || !isSource();
        for (const tab of tabs.children) tab.setAttribute('aria-pressed', String(tab.dataset.path === name));
        const selected = tabs.querySelector('[aria-pressed=true]');
        if (selected && (selected.offsetLeft < tabs.scrollLeft || selected.offsetLeft + selected.offsetWidth > tabs.scrollLeft + tabs.clientWidth)) {
            tabs.scrollLeft = selected.offsetLeft - tabs.offsetLeft;
        }
        editor.value = currentFiles()[path];
        editor.setAttribute('aria-label', 'Edit ' + path);
        editor.setSelectionRange(0, 0);
        editor.scrollTop = editor.scrollLeft = 0;
        closeSuggestions();
        drawText();
    }

    function drawTabs() {
        const names = [project.entry, ...Object.keys(project.sources).filter(name => name !== project.entry), ...Object.keys(project.resources)];
        tabs.replaceChildren(...names.map(name => {
            const tab = document.createElement('button');
            tab.type = 'button';
            tab.className = 'editor-file';
            tab.textContent = tab.title = tab.dataset.path = name;
            tab.setAttribute('aria-pressed', String(path === name));
            tab.addEventListener('click', () => showFile(name));
            return tab;
        }));
    }

    function drawText() {
        offsets = lineOffsets(editor.value);
        const plain = !isSource() || editor.value.length > highlightLimit;
        surface.dataset.plain = String(plain);
        if (plain) ink.textContent = '';
        else ink.innerHTML = highlight(editor.value, 'rl', vocabulary) + '\n';
        gutterSignature = undefined;
        syncScroll();
    }

    function syncScroll() {
        if (!project) return;
        ink.scrollTop = editor.scrollTop;
        ink.scrollLeft = editor.scrollLeft;
        const style = getComputedStyle(editor);
        const height = parseFloat(style.lineHeight) || parseFloat(style.fontSize) * 1.6;
        const top = parseFloat(style.paddingTop) - editor.scrollTop;
        const first = Math.max(1, Math.floor(-top / height) + 1);
        const last = Math.min(offsets.length, Math.ceil((editor.clientHeight - top) / height));
        const current = pause?.path === path ? pause.line : 0;
        marker.hidden = !current;
        marker.style.top = (top + (current - 1) * height) + 'px';
        marker.style.height = height + 'px';
        const signature = [first, last, current, isSource(), (points[path] ?? []).join(','), height].join('/');
        if (signature !== gutterSignature) {
            const activeLines = new Set(points[path] ?? []);
            const visible = document.createDocumentFragment();
            for (let line = first; line <= last; line++) {
                const node = document.createElement(isSource() ? 'button' : 'span');
                node.className = 'editor-line';
                node.dataset.line = String(line);
                node.textContent = String(line);
                node.dataset.current = String(line === current);
                if (isSource()) {
                    node.type = 'button';
                    const selected = activeLines.has(line);
                    node.title = (selected ? 'Remove' : 'Add') + ' breakpoint at line ' + line;
                    node.setAttribute('aria-label', node.title);
                    node.setAttribute('aria-pressed', String(selected));
                }
                node.style.height = node.style.lineHeight = height + 'px';
                visible.append(node);
            }
            gutter.replaceChildren(visible);
            gutterSignature = signature;
        }
        for (const node of gutter.children) node.style.top = (top + (Number(node.dataset.line) - 1) * height) + 'px';
        if (!suggestions.hidden) positionSuggestions();
    }
    gutter.addEventListener('click', event => {
        const button = event.target.closest('button[data-line]');
        if (!button || !isSource()) return;
        const line = Number(button.dataset.line);
        const selected = new Set(points[path] ?? []);
        if (!selected.delete(line)) selected.add(line);
        points[path] = [...selected].sort((a,b) => a-b);
        syncScroll();
        gutter.querySelector(`button[data-line="${line}"]`)?.focus({preventScroll:true});
        changed(false);
    });
    editor.addEventListener('scroll', syncScroll);
    new ResizeObserver(syncScroll).observe(editor);

    function accept(item) {
        const caret = prefixStart + item.cursor;
        editor.focus({preventScroll:true});
        editor.setSelectionRange(prefixStart, prefixEnd);
        // Use a native text edit when available so the completion is one undoable change.
        if (!document.execCommand('insertText', false, item.insert)) {
            editor.setRangeText(item.insert, prefixStart, prefixEnd, 'end');
            editor.dispatchEvent(new InputEvent('input', {inputType:'insertReplacementText'}));
        }
        editor.setSelectionRange(caret, caret);
        closeSuggestions();
    }

    function markChoice() {
        for (const [i, option] of [...suggestions.children].entries()) option.setAttribute('aria-selected', String(i === active));
        const selected = suggestions.children[active];
        editor.setAttribute('aria-activedescendant', selected.id);
        const y = selected.offsetTop;
        if (y < suggestions.scrollTop) suggestions.scrollTop = y;
        else if (y + selected.offsetHeight > suggestions.scrollTop + suggestions.clientHeight) {
            suggestions.scrollTop = y + selected.offsetHeight - suggestions.clientHeight;
        }
    }

    function positionSuggestions() {
        const start = editor.value.lastIndexOf('\n', prefixStart - 1) + 1;
        const line = editor.value.slice(start, prefixStart);
        const lineIndex = offsets.indexOf(start);
        const style = getComputedStyle(editor);
        const height = parseFloat(style.lineHeight);
        measure.font = style.fontSize + ' ' + style.fontFamily;
        const tabWidth = measure.measureText(' '.repeat(parseInt(style.tabSize, 10) || 4)).width;
        let x = 0;
        for (const [index, segment] of line.split('\t').entries()) {
            if (index) x = (Math.floor(x / tabWidth) + 1) * tabWidth;
            x += measure.measureText(segment).width;
        }
        x += parseFloat(style.paddingLeft) - editor.scrollLeft;
        const y = parseFloat(style.paddingTop) + lineIndex * height - editor.scrollTop;
        const maxTop = editor.clientHeight - suggestions.offsetHeight;
        const top = y + height <= maxTop ? y + height : y - suggestions.offsetHeight;
        suggestions.style.bottom = 'auto';
        suggestions.style.top = Math.max(0, Math.min(top, maxTop)) + 'px';
        suggestions.style.left = Math.max(0, Math.min(x, editor.clientWidth - suggestions.offsetWidth)) + 'px';
    }

    function complete(explicit) {
        closeSuggestions();
        if (locked || !isSource() || editor.value.length > highlightLimit || editor.selectionStart !== editor.selectionEnd) return;
        const matches = completions({
            source: editor.value, caret: editor.selectionStart, path, resources: project.resources,
            sources: {...project.sources, ...librarySources}, library, explicit,
        });
        if (!matches || (!explicit && !matches.items.length)) return;
        offered = matches.items;
        prefixStart = matches.from;
        prefixEnd = matches.to;
        active = 0;
        suggestions.replaceChildren(...offered.map((item, i) => {
            const option = document.createElement('button');
            option.type = 'button';
            option.tabIndex = -1;
            option.id = suggestions.id + '-' + i;
            option.setAttribute('role', 'option');
            option.setAttribute('aria-label', item.subject || item.kind === 'label' ? item.label : item.name);
            option.setAttribute('aria-description', item.label + ', ' + item.kind);
            const label = document.createElement('span'), kind = document.createElement('span');
            label.className = 'completion-label';
            label.textContent = item.label;
            kind.className = 'completion-kind';
            kind.textContent = item.kind;
            option.append(label, kind);
            option.addEventListener('pointerdown', event => event.preventDefault());
            option.addEventListener('click', () => accept(item));
            return option;
        }));
        if (!offered.length) {
            const empty = document.createElement('span');
            empty.className = 'completion-empty';
            empty.textContent = 'No matching suggestions';
            suggestions.append(empty);
        }
        suggestions.hidden = false;
        suggestions.scrollTop = 0;
        if (offered.length) markChoice();
        positionSuggestions();
    }

    suggestButton.addEventListener('click', () => {
        editor.focus({preventScroll:true});
        complete(true);
    });

    editor.addEventListener('input', event => {
        if (locked || !project) return;
        const before = currentFiles()[path];
        if (points[path]) points[path] = shiftBreakpoints(points[path], before, editor.value);
        currentFiles()[path] = editor.value;
        pause = undefined;
        drawText();
        changed(true);
        if (!event.isComposing && event.inputType === 'insertText' && event.data?.match(/^[a-zA-Z0-9_#./"\\-]$/)) complete(false);
        else closeSuggestions();
    });
    editor.addEventListener('click', closeSuggestions);
    editor.addEventListener('blur', closeSuggestions);
    editor.addEventListener('keydown', event => {
        if (locked || event.isComposing) return;
        if ((event.ctrlKey || event.metaKey) && event.code === 'Space') {
            event.preventDefault();
            complete(true);
            return;
        }
        if (event.key === 'Escape' && !suggestions.hidden) {
            event.preventDefault();
            closeSuggestions();
            return;
        }
        if (!offered.length) return;
        if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            active = (active + (event.key === 'ArrowDown' ? 1 : -1) + offered.length) % offered.length;
            markChoice();
        } else if ((event.key === 'Tab' || event.key === 'Enter') && !event.ctrlKey && !event.metaKey && !event.shiftKey) {
            event.preventDefault();
            accept(offered[active]);
        } else if (!['Shift','Alt','Control','Meta'].includes(event.key)) closeSuggestions();
    });

    newButton.addEventListener('click', () => {
        form.hidden = false;
        pathInput.value = '';
        pathInput.setCustomValidity('');
        pathInput.focus();
    });
    function closeForm() { form.hidden = true; newButton.focus(); }
    find('[data-cancel]').addEventListener('click', closeForm);
    form.addEventListener('keydown', event => { if (event.key === 'Escape') closeForm(); });
    pathInput.addEventListener('input', () => pathInput.setCustomValidity(''));
    form.addEventListener('submit', event => {
        event.preventDefault();
        if (locked) return;
        try {
            const name = filePath(pathInput.value.trim());
            if (Object.hasOwn(project.sources, name) || Object.hasOwn(project.resources, name)) throw Error('A file with this path already exists.');
            (name.endsWith('.rl') ? project.sources : project.resources)[name] = '';
            form.hidden = true;
            drawTabs();
            showFile(name);
            editor.focus();
            changed(true);
        } catch (error) {
            pathInput.setCustomValidity(error.message);
            pathInput.reportValidity();
        }
    });

    uploadButton.addEventListener('click', () => fileInput.click());
    fileInput.addEventListener('change', async () => {
        const file = fileInput.files[0];
        fileInput.value = '';
        if (!file || locked) return;
        const session = revision;
        try {
            const names = Object.keys(project.resources);
            const target = !isSource() ? path : names.length === 1 ? names[0] : filePath(file.name);
            if (isSource(target)) throw Error('Choose an input file with a different name from a source module.');
            const before = project.resources[target];
            const text = new TextDecoder('utf-8', {fatal:true, ignoreBOM:true}).decode(await file.arrayBuffer());
            if (session !== revision || locked) return;
            if (project.resources[target] !== before) throw Error('The input changed while loading. Choose the file again to replace it.');
            project.resources[target] = text;
            drawTabs();
            showFile(target);
            changed(true);
            onStatus('Loaded ' + file.name + ' as ' + target + '.');
        } catch (error) {
            if (session === revision) onStatus(error instanceof TypeError ? 'Choose a UTF-8 text input.' : error.message);
        }
    });

    return {
        open(key, initial) {
            save();
            revision++;
            id = key;
            project = projectCopy(initial);
            points = Object.create(null);
            try {
                const draft = unsaved.get(key) ?? JSON.parse(localStorage.getItem(storagePrefix + key) ?? 'null');
                if (draft) {
                    project = projectCopy(draft.project);
                    for (const [name, values] of Object.entries(draft.breakpoints ?? {})) {
                        if (!isSource(name) || !Array.isArray(values)) continue;
                        const count = lineOffsets(project.sources[name]).length;
                        points[name] = [...new Set(values.filter(line => Number.isInteger(line) && line >= 1 && line <= count))].sort((a,b) => a-b);
                    }
                }
            } catch {
                onStatus('Could not restore the saved draft. This workspace opened with the starter files.');
            }
            pause = undefined;
            form.hidden = true;
            drawTabs();
            showFile(project.entry);
        },
        project: () => structuredClone(project),
        breakpoints: () => structuredClone(points),
        showLocation(name, line, column = 1) {
            if (!project || !(Object.hasOwn(project.sources, name) || Object.hasOwn(project.resources, name))) return;
            if (name !== path) showFile(name);
            line = Math.min(Math.max(1, line), offsets.length);
            pause = {path:name, line};
            const start = offsets[line - 1], end = offsets[line] === undefined ? editor.value.length : offsets[line] - 1;
            let pos = start;
            const text = editor.value;
            for (let col = 1; col < column && pos < end; col++) pos += text.codePointAt(pos) > 0xffff ? 2 : 1;
            editor.setSelectionRange(pos, pos);
            const height = parseFloat(getComputedStyle(editor).lineHeight);
            const y = (line - 1) * height;
            if (y < editor.scrollTop || y + 2 * height > editor.scrollTop + editor.clientHeight) editor.scrollTop = Math.max(0, y - editor.clientHeight / 3);
            syncScroll();
        },
        clearLocation() { pause = undefined; syncScroll(); },
        setLocked(value) {
            locked = Boolean(value);
            editor.readOnly = newButton.disabled = uploadButton.disabled = locked;
            suggestButton.disabled = locked || !project || !isSource();
            if (locked) { closeSuggestions(); form.hidden = true; }
        },
        setLibrary(sources) {
            librarySources = sources;
            library = libraryCompletions(sources);
            vocabulary = highlightVocabulary(library, fragmentTargets(library));
            if (project) drawText();
        },
    };
}
