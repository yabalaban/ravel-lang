import { storage_cursor, storage_len, set_add, keyed_remove } from "../runtime/intrinsics.rl"
import { Option } from "../option.rl"
import { match } from "../syntax/match.rl"
import { Iterable, Hashable } from "./concepts.rl"

export type Set<T> = opaque { entries: OrderedMap<T, Unit> }

export fn set(_ xs: Iterable<Hashable>) {
    var result = Set { entries: {} }
    for value in xs { result.add(value) }
    result
}

export extension fn iter(self: Set<_>) {
    let pull = storage_cursor(self.entries, Some, None)
    { () => match pull() { Some((key, _)) => Some(key); None => None; } }
}
export extension fn len(self: Set<_>) { storage_len(self.entries) }
export extension fn contains(self: Set<_>, _ value) { value in self.entries }

export extension fn to_set(self: Iterable<Hashable>) { set(self) }

export extension fn add(self: Set<_>, _ value) { set_add(self, value) }

export extension fn union(self: Set<_>, _ other: Set<_>) {
    var result = self
    for item in other { result.add(item) }
    result
}

export extension fn intersection(self: Set<_>, _ other: Set<_>) {
    var result = set([])
    for item in self { if item in other { result.add(item) } }
    result
}

export extension fn remove(self: Set<_>, _ key) { keyed_remove(self, key) }
