import { Iterable } from "std/core/concepts.rl"
import { match_arm } from "std/core/fragments.rl"
import { Option } from "std/core/option.rl"
import { fail } from "std/core/failure.rl"

export syntax matching {
    choose=match_arm => choose(Some, { () => None });
}

fn select_view(_ source: Iterable<_>, _ project) {
    { iter: { () =>
        let pull = source.iter()
        var done = false
        { () =>
            if done { return None }
            while case Some(item) = pull() {
                if case Some(value) = project(item) { return Some(value) }
            }
            done = true
            None
        }
    } }
}

export syntax select(source) { choose=match_arm => select_view(source, choose(Some, { () => None })); }

export extension fn find(self: Iterable<_>, _ predicate) {
    for item in self { if predicate(item) { return Some(item) } }
    None
}

export extension fn take(self: Iterable<_>, _ n: Int) {
    if n < 0 { fail("take requires a nonnegative count") }
    if n == 0 { return [] }
    var left = n
    collect {
        for item in self {
            yield item
            left -= 1
            if left == 0 { break }
        }
    }
}
