import { Option } from "./option.rl"
import { iter, at, len } from "./access.rl"

// The imported extensions supply the default methods for native storage.
concept Iterable<Item> { iter() -> fn() -> Option<Item> }
concept Indexable<Key, Item> { at(Key) -> Item }
concept Countable { len() -> Int }

concept Comparable { self < self; self == self }

// at(i) must return the i-th item of the traversal for 0 <= i < len().
concept IndexedSequence<Item> { Countable; Indexable<Int, Item>; Iterable<Item> }

// A hashable value can be used as an ordered-map key.
concept Hashable { type OrderedMap<Self, Unit> }
