// The trusted boundary between Ravel source and the Rust evaluator on both
// native and Wasm. Library modules import these names explicitly. Project code
// gets the public operations from the prelude. Declare a native binding here
// only when it needs host representation, writable storage, or diagnostics.

// Storage traversal snapshots the source. Checked mutators edit a storage
// place and detach shared backing storage before a write.
export let storage_cursor = __cursor
export let storage_len = __len
export let dense_len = __dense_len
export let empty_map = __empty_map
export let list_push = __push
export let list_pop_last = __pop_last
export let set_add = __add
export let keyed_remove = __remove

// Bounded recognition uses UTF-8 byte offsets at scalar boundaries. The cursor
// owns the input origin and furthest mismatch. parser.rl chooses how to compose
// recognizers and when a region must match in full.
export let recognize = __recognize
export let make_pattern = __pattern
export let match_region = __match_region
export let match_step = __match_step
export let line_bounds = __line_bounds
export let word_bounds = __word_bounds
export let after_literal = __after_literal
export let reject_region = __reject_region

// Fatal diagnostics and native text representation.
export let raise_requirement = __fail
export let pack_chars = __pack_chars
export let join_text = __join_text
export let slice_text = __slice_text
