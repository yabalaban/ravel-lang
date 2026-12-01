import { Iterable } from "./concepts.rl"
import { Comparable } from "../ordering/concepts.rl"
import { Text } from "../text.rl"
import { Option } from "../option.rl"
import { match } from "../syntax/match.rl"
import { fail } from "../failure.rl"
import { Set, set, add } from "./set.rl"

export extension fn fold(self: Iterable<_>, _ seed, _ step) {
    var state = seed
    for item in self { state = step(state, item) }
    state
}

export fn sum(_ xs: Iterable<Int>) { sum item for item in xs }

fn extreme(_ xs: Iterable<Comparable>, _ prefer, _ empty: Text) {
    var best = None
    for item in xs {
        best = match best {
            None => Some(item);
            Some(previous) => if prefer(item, previous) { Some(item) } else { best };
        }
    }
    match best {
        Some(value) => value;
        None => fail(empty);
    }
}

export extension fn min(self: Iterable<Comparable>) {
    extreme(self, (a,b) => a < b, "min requires a nonempty collection")
}

export extension fn max(self: Iterable<Comparable>) {
    extreme(self, (a,b) => b < a, "max requires a nonempty collection")
}

export extension fn count_distinct_by(self: Iterable<_>, _ key) {
    var seen = set([])
    for item in self { seen.add(key(item)) }
    seen.len()
}
