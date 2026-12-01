import { storage_cursor, storage_len, dense_len } from "../runtime/intrinsics.rl"
import { Option } from "../option.rl"
import { Range } from "../range.rl"

export extension fn iter(self) { storage_cursor(self, Some, None) }

export extension fn len(self) { storage_len(self) }
export extension fn contains(self, _ value) { value in self }
export extension fn at(self, _ key) { self[key] }
export extension fn indices(self) { 0..dense_len(self) }
