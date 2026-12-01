import { Map } from "./storage.rl"
import { keyed_remove } from "./runtime.rl"
import { Option, Set, set, add } from "./collections.rl"

export extension fn lookup(self: Map<_, _>, _ key) {
    if key in self { Some(self[key]) } else { None }
}

export extension fn keys(self: Map<_, _>) {
    collect { for (key, _) in self { yield key } }
}

export extension fn values(self: Map<_, _>) {
    collect { for (_, value) in self { yield value } }
}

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

export extension fn remove(self, _ key) { keyed_remove(self, key) }
