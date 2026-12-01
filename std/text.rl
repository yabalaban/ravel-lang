import { Text } from "./types.rl"
import { Iterable, Range } from "./collections.rl"
import { pack_chars, join_text, slice_text } from "./runtime.rl"

export fn text(_ chars: Iterable<Char>) {
    pack_chars(collect { for ch in chars { yield ch } })
}

export extension fn join(self: Iterable<Text>, _ separator: Text) {
    join_text(collect { for piece in self { yield piece } }, separator)
}

export extension fn slice(self: Text, _ range: Range) { slice_text(self, range.start, range.end) }
