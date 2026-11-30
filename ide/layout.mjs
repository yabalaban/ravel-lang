// Resizing changes pane bounds in place. The editor, iframe and debugger stay mounted.
const labels = {editor: 'Editor', puzzle: 'Puzzle', output: 'Output', locals: 'Locals'};
const clamp = (value, min, max) => Math.min(max, Math.max(min, value));
const gap = 10;

function setBox(element, {x, y, w, h}) {
    Object.assign(element.style, {left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px'});
}

export function initLayout(workspace, {aoc}) {
    const surface = workspace.querySelector('#dock-surface');
    const ids = aoc ? ['puzzle', 'editor', 'output', 'locals'] : ['editor', 'output', 'locals'];
    const panes = new Map(ids.map(id => [id, surface.querySelector(`[data-pane="${id}"]`)]));
    const mobile = matchMedia('(max-width: 54rem)');
    const picker = workspace.querySelector('#dock-picker'), puzzleSwitch = workspace.querySelector('#aoc-switch');
    const storageKey = 'ravel.dock.v2.' + (aoc ? 'aoc' : 'ide');
    const defaults = aoc ? {root:.42, inspector:.66, results:.5} : {root:.62, inspector:.5};
    const ratios = {...defaults};
    try {
        const stored = JSON.parse(localStorage.getItem(storageKey));
        for (const key of Object.keys(defaults)) {
            const r = stored?.[key];
            if (Number.isFinite(r) && r > 0 && r < 1) ratios[key] = r;
        }
    } catch { /* Use defaults when storage is unavailable. */ }
    const save = () => {
        try { localStorage.setItem(storageKey, JSON.stringify(ratios)); } catch { /* Keep this visit's layout. */ }
    };
    let active = 'editor', zoom = null, resize = null;
    const bars = new Map(), measures = new Map();

    function split(rect, key, axis, minFirst, minSecond, label) {
        const across = axis === 'x';
        const total = Math.max(1, (across ? rect.w : rect.h) - gap);
        const scale = Math.min(1, total / (minFirst + minSecond));
        const min = minFirst * scale / total, max = 1 - minSecond * scale / total;
        const ratio = clamp(ratios[key], min, max);
        const cut = Math.round(ratio * total), rest = Math.max(0, total - cut);
        const divider = across ? {...rect, x:rect.x + cut, w:gap} : {...rect, y:rect.y + cut, h:gap};
        measures.set(key, {axis, total, min, max, ratio});
        let bar = bars.get(key);
        if (!bar) {
            bar = document.createElement('div');
            bar.className = 'dock-divider';
            bar.dataset.divider = key;
            bar.dataset.axis = axis;
            bar.tabIndex = 0;
            bar.setAttribute('role', 'separator');
            bar.setAttribute('aria-label', label);
            bar.setAttribute('aria-orientation', across ? 'vertical' : 'horizontal');
            bar.title = label + ' · Double-click to reset';
            bars.set(key, bar);
            surface.append(bar);
        }
        bar.hidden = false;
        bar.setAttribute('aria-valuemin', String(Math.round(min * 100)));
        bar.setAttribute('aria-valuemax', String(Math.round(max * 100)));
        bar.setAttribute('aria-valuenow', String(Math.round(ratio * 100)));
        setBox(bar, divider);
        return across ? [{...rect, w:cut}, {...rect, x:divider.x + gap, w:rest}]
            : [{...rect, h:cut}, {...rect, y:divider.y + gap, h:rest}];
    }

    function paint() {
        const rect = {x:0, y:0, w:surface.clientWidth, h:surface.clientHeight};
        const single = mobile.matches ? active : zoom;
        const boxes = {};
        measures.clear();
        if (single) {
            boxes[single] = rect;
            for (const bar of bars.values()) bar.hidden = true;
        } else if (aoc) {
            let solution, results;
            [boxes.puzzle, solution] = split(rect, 'root', 'x', 230, 330, 'Resize puzzle and solution');
            [boxes.editor, results] = split(solution, 'inspector', 'y', 170, 90, 'Resize editor and results');
            [boxes.output, boxes.locals] = split(results, 'results', 'x', 150, 150, 'Resize output and locals');
        } else {
            let results;
            [boxes.editor, results] = split(rect, 'root', 'x', 270, 210, 'Resize editor and results');
            [boxes.output, boxes.locals] = split(results, 'inspector', 'y', 90, 90, 'Resize output and locals');
        }
        for (const [id, pane] of panes) {
            pane.hidden = !boxes[id];
            if (boxes[id]) setBox(pane, boxes[id]);
            pane.classList.toggle('is-active', active === id);
            const focused = id === zoom && !mobile.matches;
            pane.classList.toggle('is-focused', focused);
            const button = pane.querySelector('[data-zoom]');
            const title = focused ? 'Restore layout' : 'Focus ' + labels[id];
            button.title = title;
            button.setAttribute('aria-label', title);
            button.setAttribute('aria-pressed', String(focused));
        }
        workspace.classList.toggle('dock-narrow', mobile.matches);
        workspace.classList.toggle('dock-zoomed', !!zoom && !mobile.matches);
        workspace.classList.toggle('show-puzzle', mobile.matches && active === 'puzzle');
        picker.value = active;
        if (puzzleSwitch) {
            puzzleSwitch.textContent = active === 'puzzle' ? 'Show editor' : 'Show puzzle';
            puzzleSwitch.setAttribute('aria-expanded', String(active === 'puzzle'));
        }
    }

    function activate(id) {
        if (active === id || !panes.has(id)) return;
        active = id;
        if (zoom && !mobile.matches) zoom = id;
        paint();
    }
    picker.replaceChildren(...ids.map(id => new Option(labels[id], id)));
    picker.addEventListener('change', () => activate(picker.value));
    puzzleSwitch?.addEventListener('click', () => activate(active === 'puzzle' ? 'editor' : 'puzzle'));
    workspace.querySelector('#dock-reset').addEventListener('click', () => {
        finishResize(false);
        Object.assign(ratios, defaults);
        zoom = null;
        active = 'editor';
        paint();
        save();
    });
    for (const [id, pane] of panes) {
        pane.addEventListener('pointerdown', () => activate(id), {capture:true});
        pane.addEventListener('focusin', () => activate(id));
        pane.querySelector('[data-zoom]').addEventListener('click', () => {
            if (mobile.matches) return;
            zoom = zoom === id ? null : id;
            active = id;
            paint();
        });
    }

    function updatePointer(event) {
        if (!resize || event.pointerId !== resize.pointer) return;
        const {key, origin, start} = resize;
        const m = measures.get(key);
        if (!m) return;
        const at = m.axis === 'x' ? event.clientX : event.clientY;
        ratios[key] = clamp(start + (at - origin) / m.total, m.min, m.max);
        paint();
    }
    function finishResize(commit) {
        if (!resize) return;
        const {key, original, bar, pointer} = resize;
        resize = null;
        surface.classList.remove('is-resizing');
        if (bar.hasPointerCapture(pointer)) bar.releasePointerCapture(pointer);
        if (!commit) { ratios[key] = original; paint(); }
        else save();
    }
    surface.addEventListener('pointerdown', event => {
        const bar = event.target.closest('[data-divider]');
        if (!bar || !event.isPrimary || event.button !== 0 || resize) return;
        const key = bar.dataset.divider, m = measures.get(key);
        if (!m) return;
        resize = {key, pointer:event.pointerId, bar, original:ratios[key], start:m.ratio,
            origin:m.axis === 'x' ? event.clientX : event.clientY};
        surface.classList.add('is-resizing');
        bar.focus({preventScroll:true});
        // Capture before crossing the external puzzle iframe.
        bar.setPointerCapture(event.pointerId);
    });
    surface.addEventListener('pointermove', updatePointer);
    surface.addEventListener('pointerup', event => {
        if (resize?.pointer === event.pointerId) { updatePointer(event); finishResize(true); }
    });
    const cancelPointer = event => {
        if (resize?.pointer === event.pointerId) finishResize(false);
    };
    surface.addEventListener('pointercancel', cancelPointer);
    surface.addEventListener('lostpointercapture', cancelPointer);
    window.addEventListener('blur', () => finishResize(false));
    surface.addEventListener('dblclick', event => {
        const bar = event.target.closest('[data-divider]');
        if (!bar) return;
        ratios[bar.dataset.divider] = defaults[bar.dataset.divider];
        paint();
        save();
    });
    window.addEventListener('keydown', event => {
        if (event.defaultPrevented || event.isComposing) return;
        if (event.key === 'Escape') {
            if (resize) { finishResize(false); event.preventDefault(); }
            else if (zoom) { zoom = null; paint(); event.preventDefault(); }
            return;
        }
        const key = event.target.closest?.('[data-divider]')?.dataset.divider;
        const m = measures.get(key);
        if (!m) return;
        const arrows = m.axis === 'x' ? ['ArrowLeft', 'ArrowRight'] : ['ArrowUp', 'ArrowDown'];
        if (event.key === 'Home') ratios[key] = m.min;
        else if (event.key === 'End') ratios[key] = m.max;
        else if (arrows.includes(event.key)) {
            const delta = event.shiftKey ? .10 : .025;
            ratios[key] = clamp(m.ratio + (event.key === arrows[0] ? -delta : delta), m.min, m.max);
        } else return;
        event.preventDefault();
        paint();
        save();
    });
    mobile.addEventListener('change', () => { finishResize(false); zoom = null; paint(); });
    new ResizeObserver(paint).observe(surface);
    paint();
    return {showPane: activate};
}
