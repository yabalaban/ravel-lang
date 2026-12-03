import { storage_cursor, storage_len } from "./intrinsics.rl"
import { Option } from "./option.rl"

extension fn iter(self) { storage_cursor(self, Some, None) }

extension fn len(self) { storage_len(self) }
extension fn contains(self, _ value) { value in self }
extension fn at(self, _ key) { self[key] }
