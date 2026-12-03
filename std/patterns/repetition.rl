import { Pattern, make_pattern, after } from "std/core/pattern.rl"
import { text_pattern } from "std/core/fragments.rl"
import { Option } from "std/core/option.rl"
import { fail } from "std/core/failure.rl"

fn repeated(_ rule: Pattern<_>, _ separator) {
    make_pattern({ (input, start, end) =>
        var pos = start
        var required = false
        let values = collect {
            while case (next, Some(value)) = rule.step(input, pos, end, required) {
                yield value
                pos = next
                if case Some(delimiter) = separator {
                    let after = input.after(pos, end, delimiter)
                    if after == pos { break }
                    pos = after
                    required = true
                }
            }
        }
        (pos, values)
    })
}

export syntax many { rule=text_pattern => repeated(rule, None); }
export syntax sep(delimiter) {
    rule=text_pattern => {
        if delimiter == "" { fail("a separator must consume at least one scalar") }
        repeated(rule, Some(delimiter))
    };
}
