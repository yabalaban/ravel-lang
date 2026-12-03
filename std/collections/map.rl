import { keyed_remove } from "../runtime/intrinsics.rl"
import { Option } from "../option.rl"

// OrderedMap is the engine's insertion-ordered key/value storage.
export type Map<K, V> = alias OrderedMap<K, V>

export fn map() { ({}) }

export extension fn lookup(self: OrderedMap<_, _>, _ key) {
    if key in self { Some(self[key]) } else { None }
}

export extension fn keys(self: OrderedMap<_, _>) {
    collect { for (key, _) in self { yield key } }
}

export extension fn values(self: OrderedMap<_, _>) {
    collect { for (_, value) in self { yield value } }
}

export extension fn remove(var self: OrderedMap<_, _>, _ key) { keyed_remove(self, key) }
