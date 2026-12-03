import { Iterable, Comparable } from "std/core/concepts.rl"
import { Text } from "std/core/text.rl"
import { Option } from "std/core/option.rl"
import { match } from "std/core/match.rl"
import { fail } from "std/core/failure.rl"
import { Set, set, add } from "./set.rl"

export extension fn fold(self: Iterable<_>, _ seed, _ step) {
    var state = seed
    for item in self { state = step(state, item) }
    state
}

export fn sum(_ xs: Iterable<Int>) { sum item for item in xs }

fn extreme(_ xs: Iterable<Comparable>, _ prefer, _ empty: Text) {
    let pull = xs.iter()
    var best = match pull() {
        Some(first) => first;
        None => fail(empty);
    }
    while case Some(item) = pull() {
        if prefer(item, best) { best = item }
    }
    best
}

export extension fn min(self: Iterable<Comparable>) {
    extreme(self, { (a, b) => a < b }, "min requires a nonempty collection")
}

export extension fn max(self: Iterable<Comparable>) {
    extreme(self, { (a, b) => b < a }, "max requires a nonempty collection")
}

export extension fn count_distinct_by(self: Iterable<_>, _ key) {
    var seen = set([])
    for item in self { seen.add(key(item)) }
    seen.len()
}
