import { Text } from "./text.rl"
import { pattern_rules, text_pattern } from "./fragments.rl"
export import { PatternInput } from "./intrinsics.rl"
import { recognize, match_step, after_literal, split_region, reject_region, match_region } from "./intrinsics.rl"
import { Option, unwrap } from "./option.rl"

// A recognizer consumes a bounded region and returns the next offset and capture.
// The cursor carries the bounds and input origin used in failure diagnostics.
type Pattern<T> = opaque { run: fn(PatternInput, Int, Int) -> (Int, T) }
syntax pattern { rules=pattern_rules => rules; }

fn make_pattern(_ run: readonly fn(PatternInput, Int, Int) -> (Int, _)) {
    Pattern { run: run }
}

syntax parse(text) {
    rule=text_pattern => {
        let (_, value) = recognize(text, rule.run, 0, true, Some, None)
        value!
    };
}

syntax scan(text) {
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
extension fn whole(self: Pattern<_>, _ input, _ start, _ end) {
    match_region(input, self.run, start, end)
}

extension fn step(self: Pattern<_>, _ input, _ start, _ end, _ required) {
    match_step(input, self.run, start, end, required, Some, None)
}

extension fn after(self: PatternInput, _ start, _ end, _ literal: Text) {
    after_literal(self, start, end, literal)
}

extension fn split(self: PatternInput, _ start, _ end, _ skip, _ delimiters, _ prefix) {
    split_region(self, start, end, skip, delimiters, prefix)
}

extension fn reject(self: PatternInput, _ pos, _ expected) {
    reject_region(self, pos, expected)
}
