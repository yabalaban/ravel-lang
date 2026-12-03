import { keyed_remove } from "./intrinsics.rl"
import { Option } from "./option.rl"

// OrderedMap is the engine's insertion-ordered key/value storage.
type Map<K, V> = alias OrderedMap<K, V>

fn map() { ({}) }

extension fn lookup(self: OrderedMap<_, _>, _ key) {
    if key in self { Some(self[key]) } else { None }
}

extension fn keys(self: OrderedMap<_, _>) {
    collect { for (key, _) in self { yield key } }
}

extension fn values(self: OrderedMap<_, _>) {
    collect { for (_, value) in self { yield value } }
}

extension fn remove(var self: OrderedMap<_, _>, _ key) { keyed_remove(self, key) }
