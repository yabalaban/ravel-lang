import { storage_cursor, storage_len, dense_len } from "../runtime/intrinsics.rl"
import { Option } from "../option.rl"
import { Range } from "../range.rl"

export constraint Comparable { self < self; self == self }
export constraint Hashable { type OrderedMap<Self, Unit> }
export constraint Iterable<Item> { iter() -> fn() -> Option<Item> }
export constraint Indexable<Key, Item> { at(Key) -> Item }
export constraint Countable { len() -> Int }

export extension fn iter(self) { storage_cursor(self, Some, None) }

export extension fn len(self) { storage_len(self) }
export extension fn contains(self, _ value) { value in self }
export extension fn at(self, _ key) { self[key] }
export extension fn indices(self) { 0..dense_len(self) }
