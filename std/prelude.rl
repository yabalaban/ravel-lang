// Ravel v0.1.0. The host supplies checked storage and scalar primitives.
export type Option<T> = None | Some(T)
export type Counter<K> = { counts: Map<K, Int> }
export type Direction = North | East | South | West
export type Edge<S> = { to: S, cost: Int }
type BfsTree<S> = { start: S, distances: Map<S, Int>, parents: Map<S, S> }
type Routes<S> = { cost: Int, goals: List<S>, parents: Map<S, List<S>> }

export fn fail(message: Text) { __fail(message) }
export fn map() { __empty_map() }
export fn set(xs) { __set(xs) }
export extension fn len(self) { __len(self) }
export extension fn contains(self, value) { __contains(self, value) }
export extension fn indices(self) { __indices(self) }
export extension fn to_set(self) { __set(self) }
export extension fn grid(self) { __grid(self) }
export extension fn contains_pos(self, position) { __contains_pos(self, position) }
export extension fn only_position(self, value) { __only_position(self, value) }
export extension fn neighbors(self, vertex) { __neighbors(self, vertex) }
// Writes resolve the receiver's storage place once at the call site.
export extension fn push(self, value) { __push(self, value) }
export extension fn pop_last(self) { __pop_last(self) }
export extension fn add(self, value) { __add(self, value) }

export extension fn map(self, transform) {
    collect { for item in self { yield transform(item) } }
}

export extension fn filter(self, keep) {
    collect { for item in self { if keep(item) { yield item } } }
}

export extension fn fold(self, seed, step) {
    var state = seed
    for item in self { state = step(state, item) }
    state
}

// A ticket orders equal keys by encounter, including ties at the selection limit.
fn sort_before(a, b) {
    a.priority < b.priority or (a.priority == b.priority and a.ticket < b.ticket)
}

export extension fn sort(self, key, first: Int) {
    if first < 0 { fail("sort requires first >= 0") }
    if first == 0 { return [] }

    // The root is the worst retained item. Visit every input once and retain
    // at most first items, caching each key before any heap comparisons.
    var heap = []
    var ticket = 0
    fn sift_down(entry, end: Int) {
        var i = 0
        while i * 2 + 1 < end {
            var child = i * 2 + 1
            if child + 1 < end and sort_before(heap[child], heap[child + 1]) { child += 1 }
            if not sort_before(entry, heap[child]) { break }
            heap[i] = heap[child]
            i = child
        }
        heap[i] = entry
    }

    for item in self {
        let entry = { item: item, priority: key(item), ticket: ticket }
        ticket += 1
        if heap.len() < first {
            var i = heap.len()
            heap.push(entry)
            while i > 0 {
                let parent = (i - 1) div 2
                if not sort_before(heap[parent], entry) { break }
                heap[i] = heap[parent]
                i = parent
            }
            heap[i] = entry
        } else {
            if sort_before(entry, heap[0]) { sift_down(entry, heap.len()) }
        }
    }

    // Move each maximum to its final position, shrinking the unsorted prefix.
    var end = heap.len()
    while end > 1 {
        end -= 1
        let last = heap[end]
        heap[end] = heap[0]
        sift_down(last, end)
    }
    collect { for entry in heap { yield entry.item } }
}

export extension fn sort(self, key) { self.sort(key, self.len()) }
export extension fn sort(self, first: Int) { self.sort(x => x, first) }
export extension fn sort(self) { self.sort(x => x, self.len()) }

export fn counter(xs) {
    var counts = map()
    for item in xs { counts[item, default: 0] += 1 }
    Counter { counts: counts }
}

export extension fn items(self: Counter<_>) {
    collect { for pair in self.counts { yield pair } }
}

export extension fn most_common(self: Counter<_>, n: Int) {
    self.counts.sort(match { (_, count) => -count; }, first: n)
}

export extension fn most_common(self: Counter<_>) { self.most_common(self.counts.len()) }

export extension fn least_common(self: Counter<_>, n: Int) {
    self.counts.sort(match { (_, count) => count; }, first: n)
}

fn prefix(xs, size: Int) {
    collect {
        var remaining = size
        for item in xs {
            if remaining == 0 { break }
            yield item
            remaining -= 1
        }
    }
}

export extension fn zip(self, other) {
    let left_size = self.len()
    let right_size = other.len()
    let size = if left_size < right_size { left_size } else { right_size }
    let left = prefix(self, size)
    let right = prefix(other, size)
    collect { for i in 0..size { yield (left[i], right[i]) } }
}

export extension fn adjacent_pairs(self) {
    collect {
        var previous = None
        for item in self {
            match previous { Some(last) => { yield (last, item) }; None => (); }
            previous = Some(item)
        }
    }
}

export extension fn windows(self, k: Int) {
    if k <= 0 { fail("windows requires a positive size") }
    collect {
        if k <= self.len() {
            let items = collect { for item in self { yield item } }
            for i in 0..(items.len() - k + 1) {
                yield collect { for j in i..(i + k) { yield items[j] } }
            }
        }
    }
}

export fn sum(xs) { sum item for item in xs }

export extension fn min(self) {
    var best = None
    for item in self {
        best = match best {
            None => Some(item);
            Some(previous) => if item < previous { Some(item) } else { best };
        }
    }
    match best {
        Some(value) => value;
        None => fail("min requires a nonempty collection");
    }
}

export extension fn count_distinct_by(self, key) {
    var seen = set([])
    for item in self { seen.add(key(item)) }
    seen.len()
}

export extension fn left(self: Direction) {
    match self { North => West; West => South; South => East; East => North; }
}
export extension fn right(self: Direction) {
    match self { North => East; East => South; South => West; West => North; }
}
export extension fn step(self: Direction) {
    match self { North => (0, -1); East => (1, 0); South => (0, 1); West => (-1, 0); }
}

export fn bfs(start, neighbors) {
    var queue = [start]
    var head = 0
    var distances = map()
    var parents = map()
    distances[start] = 0
    while head < queue.len() {
        let here = queue[head]
        head += 1
        for next in neighbors(here) {
            if next in distances { continue }
            distances[next] = distances[here] + 1
            parents[next] = here
            queue.push(next)
        }
    }
    BfsTree { start: start, distances: distances, parents: parents }
}

export extension fn distance_to(self, vertex) {
    if vertex in self.distances { Some(self.distances[vertex]) } else { None }
}

export extension fn path_to(self, vertex) {
    if not (vertex in self.distances) { return None }
    var here = vertex
    var backward = [here]
    while here != self.start {
        here = self.parents[here]
        backward.push(here)
    }
    Some(collect { for i in backward.indices() { yield backward[backward.len() - 1 - i] } })
}

export fn edge(to, cost: Int) { Edge { to: to, cost: cost } }

// Compare monotonically assigned tickets to preserve discovery order on ties.
fn earlier(a, b) { a.cost < b.cost or (a.cost == b.cost and a.ticket < b.ticket) }

export fn dijkstra(start, moves, goal) {
    var heap = [{ state: start, cost: 0, ticket: 0 }]
    var ticket = 0
    var distances = map()
    var parents = map()
    var best = None
    var goals = []
    distances[start] = 0

    while heap.len() > 0 {
        let current = heap[0]
        let last = heap.pop_last()
        if heap.len() > 0 {
            var i = 0
            while i * 2 + 1 < heap.len() {
                var child = i * 2 + 1
                if child + 1 < heap.len() and earlier(heap[child + 1], heap[child]) { child += 1 }
                if not earlier(heap[child], last) { break }
                heap[i] = heap[child]
                i = child
            }
            heap[i] = last
        }
        let here = current.state
        if current.cost != distances[here] { continue }
        let finished = match best { None => false; Some(cost) => current.cost > cost; }
        if finished { break }
        if goal(here) {
            best = Some(current.cost)
            goals.push(here)
            continue
        }

        for move in moves(here) {
            if move.cost <= 0 { fail("dijkstra requires positive edge costs") }
            let next = move.to
            let distance = current.cost + move.cost
            let old = distances[next, default: distance + 1]
            if distance == old {
                parents[next].push(here)
            }
            if distance < old {
                distances[next] = distance
                parents[next] = [here]
                ticket += 1
                let entry = { state: next, cost: distance, ticket: ticket }
                var i = heap.len()
                heap.push(entry)
                while i > 0 {
                    let parent = (i - 1) div 2
                    if not earlier(entry, heap[parent]) { break }
                    heap[i] = heap[parent]
                    i = parent
                }
                heap[i] = entry
            }
        }
    }

    match best {
        Some(cost) => Routes { cost: cost, goals: goals, parents: parents };
        None => fail("no goal is reachable");
    }
}

export extension fn states_on_any_best_path(self) {
    var work = self.goals
    var seen = set(work)
    while work.len() > 0 {
        let state = work.pop_last()
        for parent in self.parents[state, default: []] {
            if not (parent in seen) {
                seen.add(parent)
                work.push(parent)
            }
        }
    }
    seen
}
