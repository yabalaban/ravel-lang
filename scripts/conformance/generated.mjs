// Fixed seeds give the browser and CLI the same cases, reproducible from CI logs.
function random(seed) {
    return limit => {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
        return Math.floor((seed / 2 ** 32) * limit);
    };
}

function arithmetic() {
    const draw = random(0xc04);
    function term(depth) {
        if (depth === 0) {
            const value = BigInt(draw(100000)) * BigInt(draw(2) ? '10000000000000000001' : '-17');
            return {expr: value.toString(), value};
        }
        const a = term(depth - 1);
        const b = term(depth - 1);
        const op = ['+', '-', '*', 'div', '%'][draw(5)];
        if ((op === 'div' || op === '%') && !b.value) return a;
        let value;
        if (op === '+') value = a.value + b.value;
        else if (op === '-') value = a.value - b.value;
        else if (op === '*') value = a.value * b.value;
        else {
            let q = a.value / b.value;
            if (a.value % b.value && ((a.value < 0n) !== (b.value < 0n))) q--;
            value = op === 'div' ? q : a.value - q * b.value;
        }
        return {expr:'(' + a.expr + ' ' + op + ' ' + b.expr + ')', value};
    }
    const lines = [], parts = [];
    for (let i = 1; i <= 32; i++) {
        const {expr, value} = term(3);
        lines.push('part ' + i + ' = ' + expr);
        parts.push({label:String(i), value:{Int:value.toString()}});
    }
    return {id:'G01', title:'32 seeded arithmetic expression trees', files:{'main.rl':lines.join('\n')}, runs:[{resources:{},expect:{parts}}]};
}

// Independent oracle: Bellman–Ford on the graph and its reverse. A vertex is
// on a minimum path precisely when its two distances sum to the optimum.
function weightedGraphs() {
    const draw = random(0xc03);
    const runs = [];
    for (let trial = 0; trial < 16; trial++) {
        const size = 3 + draw(5);
        const edges = [];
        for (let v = 1; v < size; v++) edges.push([v - 1, v, 1 + draw(4)]);
        for (let i = 0; i < size * 2; i++) edges.push([draw(size),draw(size),1 + draw(4)]);
        function distances(root, reversed) {
            const ds = Array(size).fill(Infinity);
            ds[root] = 0;
            for (let i = 1; i < size; i++) {
                for (const [src, dst, w] of edges) {
                    const a = reversed ? dst : src, b = reversed ? src : dst;
                    ds[b] = Math.min(ds[b], ds[a] + w);
                }
            }
            return ds;
        }
        const ds = distances(0, false), back = distances(size - 1, true);
        const optimum = ds[size - 1];
        const vertices = ds.filter((v, i) => v + back[i] === optimum).length;
        runs.push({
            resources: {'edges.txt':edges.map(e => e.join(',')).join('\n'), 'goal.txt':String(size - 1)},
            expect: {parts:[{label:'1',value:{Int:String(optimum)}},{label:'2',value:{Int:String(vertices)}}]},
        });
    }
    return {id:'G02', title:'16 seeded weighted graphs versus Bellman–Ford', files:{'main.rl':`let arc = pattern { a=int "," b=int "," w=int; }
let arcs = #resource("edges.txt").parse { lines { arc } }
let finish = #resource("goal.txt").parse { int }
let moves = { n => collect {
    for arc in arcs {
        if arc.a == n { yield edge(arc.b, cost: arc.w) }
    }
}
}
let routes = dijkstra(0, moves, goal: { n => n == finish })
part 1 = routes.cost
part 2 = routes.states_on_any_best_path().len()`}, runs};
}

// Include the original position in each value. Equal sort keys must keep these
// positions in input order, including when a tie straddles the requested prefix.
function rankedPrefixes() {
    const draw = random(0x5017);
    const runs = [];
    for (const [size, limit] of [[0, 9], [1, 0], [6, 99], [16, 7], [17, 8], [23, 1], [44, 4], [45, 23], [70, 70]]) {
        const keys = Array.from({length:size}, () => draw(9) - 4);
        const tagged = keys.map((key, position) => [key, position]);
        const ranked = [...tagged].sort(([a, i], [b, j]) => a - b || i - j);
        // Count and rank independently from sorting the original items.
        const frequency = new Map();
        for (const key of keys) frequency.set(key, (frequency.get(key) ?? 0) + 1);
        const counted = Array.from(frequency);
        const common = [...counted].sort(([a, n], [b, m]) => m - n || keys.indexOf(a) - keys.indexOf(b));
        const results = [ranked, ranked.slice(0, limit), counted, common.slice(0, limit)];
        runs.push({
            resources: {'keys.txt':keys.join(' '), 'limit.txt':String(limit)},
            expect: {parts:results.map((pairs, index) => ({
                label: String(index + 1),
                value: {List: pairs.map(pair => ({Tuple:pair.map(n => ({Int:String(n)}))}))},
            }))},
        });
    }
    return {
        id:'Order12', title:'seeded stable sort prefixes and frequency rankings',
        files:{'main.rl':`let keys = #resource("keys.txt").parse { words { int } }
let k = #resource("limit.txt").parse { int }
let tagged = collect { for i in keys.indices() { yield (keys[i], i) } }
let by_first = match { (value, _) => value; }
let counts = counter(keys)
part 1 = tagged.sort(key: by_first)
part 2 = tagged.sort(key: by_first, first: k)
part 3 = counts.items()
part 4 = counts.most_common(k)`}, runs,
    };
}

// Compare scalar slices with a Unicode-scalar array, including embedded
// newlines, combining marks, astral scalars, and empty intervals.
function scalarSlices() {
    const draw = random(0x2020);
    const alphabet = ['x', 'λ', '🙂', '\u0301', '\n', '\r', '\0'];
    const runs = [];
    for (let size = 0; size < 40; size++) {
        const chars = Array.from({length:size}, () => alphabet[draw(alphabet.length)]);
        const start = draw(size + 1);
        const end = start + draw(size - start + 1);
        const expected = chars.slice(start, end).join('');
        runs.push({
            resources: {'input.txt':chars.join(''), 'start.txt':String(start), 'end.txt':String(end)},
            expect: {parts:[{label:'1',value:{Text:expected}},{label:'2',value:{Text:chars.join('')}}]},
        });
    }
    return {id:'Review21', title:'40 seeded Unicode slices and text round trips',
        files:{'main.rl':`let s=#resource("input.txt")
let first=#resource("start.txt").parse { int }
let end=#resource("end.txt").parse { int }
part 1=s.slice(first..end)
part 2=text(s)`}, runs};
}

export const generated = () => [arithmetic(), weightedGraphs(), rankedPrefixes(), scalarSlices()];
