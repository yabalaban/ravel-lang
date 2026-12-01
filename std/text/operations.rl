import { Text, from_scalars } from "../text.rl"
import { Iterable } from "../collections/iterable.rl"
import { Range } from "../range.rl"
import { slice_text } from "../runtime/intrinsics.rl"

export fn text(_ chars: Iterable<Char>) {
    from_scalars(collect { for ch in chars { yield ch } })
}

export extension fn join(self: Iterable<Text>, _ separator: Text) {
    from_scalars(collect {
        var first = true
        for piece in self {
            if not first { for ch in separator { yield ch } }
            first = false
            for ch in piece { yield ch }
        }
    })
}

export extension fn slice(self: Text, _ range: Range) { slice_text(self, range.start, range.end) }
