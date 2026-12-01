import { pattern_rules, text_pattern } from "./fragments.rl"
import { match } from "./match.rl"
import { PatternInput, recognize, match_step, after_literal, line_bounds, reject_region, match_region, word_bounds } from "../runtime/intrinsics.rl"
import { Option, unwrap } from "../option.rl"
import { fail } from "../failure.rl"

// A recognizer consumes a bounded region and returns the next offset and capture.
// The cursor carries the bounds and input origin used in failure diagnostics.
export type Pattern<T> = opaque { run: fn(PatternInput, Int, Int) -> (Int, T) }
export syntax pattern { rules=pattern_rules => rules; }

fn make_pattern(_ run: readonly fn(PatternInput, Int, Int) -> (Int, _)) {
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

fn repeated(_ rule: Pattern<_>, _ separator) {
    make_pattern((input, start, end) => {
        var pos = start
        var required = false
        let values = collect {
            while true {
                let (next, hit) = match_step(input, rule.run, pos, end, required, Some, None)
                match hit {
                    Some(value) => { yield value };
                    None => { break };
                }
                pos = next
                match separator {
                    Some(delimiter) => {
                        let after = after_literal(input, pos, end, delimiter)
                        if after == pos { break }
                        pos = after
                        required = true
                    };
                    None => ();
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

fn skip_blank_lines(_ input, _ start, _ end) {
    var pos = start
    while pos < end {
        let (body, next) = line_bounds(input, pos, end)
        if body != pos { break }
        pos = next
    }
    pos
}

fn region(_ input, _ start, _ end, _ sections) {
    if not sections {
        let (body, next) = line_bounds(input, start, end)
        return (start, body, next)
    }
    let first = skip_blank_lines(input, start, end)
    var pos = first
    var last = first
    while pos < end {
        let (body, next) = line_bounds(input, pos, end)
        if body == pos { break }
        last = body
        pos = next
    }
    (first, last, skip_blank_lines(input, pos, end))
}

fn single_region(_ rule: Pattern<_>, _ sections) {
    make_pattern((input, start, end) => {
        let (first, last, next) = region(input, start, end, sections)
        if first == end {
            reject_region(input, end, if sections { "nonempty section" } else { "line" })
        }
        (next, match_region(input, rule.run, first, last))
    })
}

fn all_regions(_ rule: Pattern<_>, _ sections) {
    make_pattern((input, start, end) => {
        var pos = start
        let values = collect {
            while pos < end {
                let (first, last, next) = region(input, pos, end, sections)
                pos = next
                if first == end { break }
                yield match_region(input, rule.run, first, last)
            }
        }
        (pos, values)
    })
}

export syntax line { rule=text_pattern => single_region(rule, false); }
export syntax lines { rule=text_pattern => all_regions(rule, false); }
export syntax section { rule=text_pattern => single_region(rule, true); }
export syntax sections { rule=text_pattern => all_regions(rule, true); }

export syntax words {
    rule=text_pattern => make_pattern((input, start, end) => {
        let (body, next) = line_bounds(input, start, end)
        var pos = start
        let values = collect {
            while pos < body {
                let (first, last) = word_bounds(input, pos, body)
                if first == last { break }
                yield match_region(input, rule.run, first, last)
                pos = last
            }
        }
        (next, values)
    });
}
