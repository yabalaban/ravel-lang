import { Iterable } from "std/core/concepts.rl"
import { match_arm } from "std/core/fragments.rl"
import { Option } from "std/core/option.rl"
import { fail } from "std/core/failure.rl"

syntax matching {
    choose=match_arm => choose(Some, { () => None });
}

local fn select_view(source: Iterable<_>, project) {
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

syntax select(source) { choose=match_arm => select_view(source, choose(Some, { () => None })); }

extension fn find(self: Iterable<_>, predicate) {
    for item in self { if predicate(item) { return Some(item) } }
    None
}

fn index_of(source: Iterable<_>, needle) -> Option<Int> {
    var index = 0
    for item in source {
        if item == needle { return Some(index) }
        index += 1
    }
    None
}

extension fn index_of(self: Iterable<_>, needle) { index_of(self, needle) }

extension fn take(self: Iterable<_>, n: Int) {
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
