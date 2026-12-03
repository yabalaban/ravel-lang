import { Text, from_scalars } from "std/core/text.rl"
import { Option } from "std/core/option.rl"
import { iter, len } from "std/core/access.rl"
import { List, push } from "std/core/array.rl"
import { Iterable } from "std/core/concepts.rl"
import { Range } from "std/core/range.rl"
import { slice } from "std/core/slice.rl"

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

export extension fn starts_with(self: Text, _ prefix: Text) {
    let pull = self.iter()
    for expected in prefix {
        if case Some(ch) = pull() {
            if ch != expected { return false }
        } else { return false }
    }
    true
}

export extension fn ends_with(self: Text, _ suffix: Text) {
    let end = self.len()
    let width = suffix.len()
    width <= end and self.slice((end - width)..end) == suffix
}

export extension fn trim(self: Text) {
    var start = 0
    var end = 0
    var index = 0
    for ch in self {
        let space = ch == ' ' or ch == '\t' or ch == '\n' or ch == '\r'
        if not space { end = index + 1 }
        if space and end == 0 { start += 1 }
        index += 1
    }
    if start == index { self.slice(start..start) } else { self.slice(start..end) }
}

export extension fn split_on(self: Text, _ separator: Char) {
    var chars: List<Char> = []
    collect {
        for ch in self {
            if ch == separator {
                yield from_scalars(chars)
                chars = []
            } else { chars.push(ch) }
        }
        yield from_scalars(chars)
    }
}
