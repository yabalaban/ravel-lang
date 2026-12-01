import { graph_storage, adjacency_map } from "./intrinsic.rl"
import { keys } from "./keyed.rl"
import { Option, Iterable, map, set, add } from "./collections.rl"

fn build_graph(_ directed, _ populate) {
    var adjacency = map()
    fn vertex(_ v) {
        if not (v in adjacency) { adjacency[v] = set([]) }
    }
    fn link(_ a, _ b) {
        vertex(a)
        vertex(b)
        adjacency[a].add(b)
        if not directed { adjacency[b].add(a) }
    }
    populate(vertex, link)
    graph_storage(adjacency)
}

fn from_rows(_ rows, _ directed) {
    build_graph(directed, (vertex, link) => {
        for (a, target) in rows {
            match target { Some(b) => link(a, b); None => vertex(a); }
        }
    })
}

fn from_edges(_ vertices: Iterable<_>, _ edges: Iterable<_>, _ directed) {
    build_graph(directed, (vertex, link) => {
        for v in vertices { vertex(v) }
        for (a, b) in edges { link(a, b) }
    })
}

export fn graph(vertices, edges) { from_edges(vertices, edges, false) }
export fn digraph(vertices, edges) { from_edges(vertices, edges, true) }

export syntax graph {
    rows=many {
        a=expr "--" b=expr ";" => (a, Some(b));
        a=expr ";" => (a, None);
    } => from_rows(rows, false);
}
export syntax digraph {
    rows=many {
        a=expr "->" b=expr ";" => (a, Some(b));
        a=expr ";" => (a, None);
    } => from_rows(rows, true);
}
export extension fn neighbors(self: Graph<_>, _ vertex) {
    let adjacency = adjacency_map(self)
    collect { for other in adjacency[vertex] { yield other } }
}

export extension fn vertices(self: Graph<_>) {
    adjacency_map(self).keys()
}

export extension fn arcs(self: Graph<_>) {
    collect {
        for (start, neighbors) in adjacency_map(self) {
            for end in neighbors { yield (start, end) }
        }
    }
}

export extension fn has_vertex(self: Graph<_>, _ vertex) { vertex in adjacency_map(self) }

export extension fn has_edge(self: Graph<_>, _ a, _ b) {
    let adjacency = adjacency_map(self)
    a in adjacency and b in adjacency[a]
}
