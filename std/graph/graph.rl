import { expr, many } from "../syntax/fragments.rl"
import { match } from "../syntax/match.rl"
import { Option } from "../option.rl"
import { Iterable } from "../collections/concepts.rl"
import { Map, map, keys } from "../collections/map.rl"
import { Set, set, add } from "../collections/set.rl"

// Keep the adjacency representation private at the host boundary.
type Adjacency<V> = Outgoing(Map<V, Set<V>>)
export type Graph<V> = opaque { adjacency: Adjacency<V> }

fn outgoing(_ graph: Graph<_>) {
    let Outgoing(adjacency) = graph.adjacency
    adjacency
}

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
    Graph { adjacency: Outgoing(adjacency) }
}

fn from_rows(_ rows, _ directed) {
    build_graph(directed, { (vertex, link) =>
        for (a, target) in rows {
            match target { Some(b) => link(a, b); None => vertex(a); }
        }
    })
}

fn from_edges(_ vertices: Iterable<_>, _ edges: Iterable<_>, _ directed) {
    build_graph(directed, { (vertex, link) =>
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
    let adjacency = outgoing(self)
    collect { for other in adjacency[vertex] { yield other } }
}

export extension fn vertices(self: Graph<_>) {
    outgoing(self).keys()
}

export extension fn arcs(self: Graph<_>) {
    collect {
        for (start, neighbors) in outgoing(self) {
            for end in neighbors { yield (start, end) }
        }
    }
}

export extension fn has_vertex(self: Graph<_>, _ vertex) { vertex in outgoing(self) }

export extension fn has_edge(self: Graph<_>, _ a, _ b) {
    let adjacency = outgoing(self)
    a in adjacency and b in adjacency[a]
}
