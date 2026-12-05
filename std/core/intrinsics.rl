import { Text } from "./text.rl"

// The trusted boundary between Ravel source and the Rust evaluator on both
// native and Wasm. Only core modules can import these operations. Other
// modules use their public Ravel wrappers. Declare a native binding here
// only when it needs host representation, writable storage, or diagnostics.

// Storage traversal snapshots the source. Checked mutators edit a storage
// place and detach shared backing storage before a write.
let storage_cursor = __cursor
let storage_len = __len
let list_push = __push
let list_pop_last = __pop_last
let keyed_remove = __remove

// Bounded recognition uses UTF-8 byte offsets at scalar boundaries. The cursor
// owns the input origin and furthest mismatch. The caller chooses when a
// region must match in full and how to combine recognizers.
type PatternInput = opaque
let recognize = __recognize
let match_region = __match_region
let match_step = __match_step
let split_region = __split_region
let after_literal = __after_literal
let reject_region = __reject_region

// Scalar test for conditional selection.
let condition_value = __condition

// Fatal diagnostics and native text representation.
let print_line = __print_line
let raise_requirement = __fail
let slice_text = __slice_text
