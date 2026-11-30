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
    return {id:'G02', title:'16 seeded weighted graphs versus Bellman–Ford', files:{'main.rl':`let arc = grammar { a=int "," b=int "," w=int; }
let arcs = #resource("edges.txt").parse { lines { arc } }
let finish = #resource("goal.txt").parse { int }
let moves = n => collect {
    for arc in arcs {
        if arc.a == n { yield edge(arc.b, cost: arc.w) }
    }
}
let routes = dijkstra(0, moves, goal: n => n == finish)
part 1 = routes.cost
part 2 = routes.states_on_any_best_path().len()`}, runs};
}

export const generated = () => [arithmetic(), weightedGraphs()];
