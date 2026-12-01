import { Option } from "../option.rl"
import { iter, at, len } from "./access.rl"

// The imported extensions supply the default methods for native storage.
export concept Iterable<Item> { iter() -> fn() -> Option<Item> }
export concept Indexable<Key, Item> { at(Key) -> Item }
export concept Countable { len() -> Int }

// A hashable value can be used as an ordered-map key.
export concept Hashable { type OrderedMap<Self, Unit> }
