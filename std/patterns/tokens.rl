import { Text, scalars } from "std/core/text.rl"
import { Pattern, make_pattern, pattern, split } from "std/core/pattern.rl"
import { text_pattern } from "std/core/fragments.rl"
import { line_bounds } from "./regions.rl"

export let chars = pattern { t=rest => scalars(t); }
let spaces = " \t"
let empty = ""

// A project syntax form can reuse the bounded, origin-preserving tokenizer.
export fn words_by(_ delimiters: Text, _ rule: Pattern<_>) {
    make_pattern({ (input, start, end) =>
        let (_, body, next) = line_bounds(input, start, end)
        var pos = start
        let values = collect {
            while pos < body {
                let (first, last, after) = input.split(pos, body, delimiters, delimiters, empty)
                if first == last { break }
                yield rule.whole(input, first, last)
                pos = after
            }
        }
        (next, values)
    })
}

export syntax words { rule=text_pattern => words_by(spaces, rule); }
