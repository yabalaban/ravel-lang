import { Text } from "./text.rl"
import { pattern_rules, text_pattern } from "./fragments.rl"
export import { PatternInput } from "./intrinsics.rl"
import { recognize, match_step, after_literal, split_region, reject_region, match_region } from "./intrinsics.rl"
import { Option, unwrap } from "./option.rl"

// A recognizer consumes a bounded region and returns the next offset and capture.
// The cursor carries the bounds and input origin used in failure diagnostics.
export type Pattern<T> = opaque { run: fn(PatternInput, Int, Int) -> (Int, T) }
export syntax pattern { rules=pattern_rules => rules; }

export fn make_pattern(_ run: readonly fn(PatternInput, Int, Int) -> (Int, _)) {
    Pattern { run: run }
}

export syntax parse(text) {
    rule=text_pattern => {
        let (_, value) = recognize(text, rule.run, 0, true, Some, None)
        value!
    };
}

export syntax scan(text) {
    rule=text_pattern => {
        var pos = 0
        collect {
            while true {
                let (next, item) = recognize(text, rule.run, pos, false, Some, None)
                if next == pos { break }
                if case Some(value) = item { yield value }
                pos = next
            }
        }
    };
}

// Only this module opens a Pattern. Combinators receive bounded inputs
// and use these operations without access to the private driver field.
export extension fn whole(self: Pattern<_>, _ input, _ start, _ end) {
    match_region(input, self.run, start, end)
}

export extension fn step(self: Pattern<_>, _ input, _ start, _ end, _ required) {
    match_step(input, self.run, start, end, required, Some, None)
}

export extension fn after(self: PatternInput, _ start, _ end, _ literal: Text) {
    after_literal(self, start, end, literal)
}

export extension fn split(self: PatternInput, _ start, _ end, _ skip, _ delimiters, _ prefix) {
    split_region(self, start, end, skip, delimiters, prefix)
}

export extension fn reject(self: PatternInput, _ pos, _ expected) {
    reject_region(self, pos, expected)
}
