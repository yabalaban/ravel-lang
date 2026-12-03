import { Text, scalars } from "../text/text.rl"
import { pattern_rules, text_pattern } from "./fragments.rl"
import { PatternInput, recognize, match_step, after_literal, split_region, reject_region, match_region } from "../runtime/intrinsics.rl"
import { Option, unwrap } from "../option.rl"
import { fail } from "../failure.rl"

// A recognizer consumes a bounded region and returns the next offset and capture.
// The cursor carries the bounds and input origin used in failure diagnostics.
export type Pattern<T> = opaque { run: fn(PatternInput, Int, Int) -> (Int, T) }
export syntax pattern { rules=pattern_rules => rules; }

export let chars = pattern { t=rest => scalars(t); }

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
    make_pattern({ (input, start, end) =>
        var pos = start
        var required = false
        let values = collect {
            while case (next, Some(value)) = match_step(input, rule.run, pos, end, required, Some, None) {
                yield value
                pos = next
                if case Some(delimiter) = separator {
                    let after = after_literal(input, pos, end, delimiter)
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

// Keep bare carriage returns as data. Only a CR adjacent to LF is stripped.
let empty = ""
let lf = "\n"
let cr = "\r"
let spaces = " \t"
fn line_bounds(_ input, _ start, _ end) {
    split_region(input, start, end, empty, lf, cr)
}

fn skip_blank_lines(_ input, _ start, _ end) {
    var pos = start
    while pos < end {
        let (_, body, next) = line_bounds(input, pos, end)
        if body != pos { break }
        pos = next
    }
    pos
}

fn section_bounds(_ input, _ start, _ end) {
    let first = skip_blank_lines(input, start, end)
    var pos = first
    var last = first
    while pos < end {
        let (_, body, next) = line_bounds(input, pos, end)
        if body == pos { break }
        last = body
        pos = next
    }
    (first, last, skip_blank_lines(input, pos, end))
}

fn single_region(_ rule: Pattern<_>, _ bounds: readonly fn(PatternInput, Int, Int) -> (Int, Int, Int), _ expected) {
    make_pattern({ (input, start, end) =>
        let (first, last, next) = bounds(input, start, end)
        if first == end {
            reject_region(input, end, expected)
        }
        (next, match_region(input, rule.run, first, last))
    })
}

fn all_regions(_ rule: Pattern<_>, _ bounds: readonly fn(PatternInput, Int, Int) -> (Int, Int, Int)) {
    make_pattern({ (input, start, end) =>
        var pos = start
        let values = collect {
            while pos < end {
                let (first, last, next) = bounds(input, pos, end)
                pos = next
                if first == end { break }
                yield match_region(input, rule.run, first, last)
            }
        }
        (pos, values)
    })
}

export syntax line { rule=text_pattern => single_region(rule, line_bounds, "line"); }
export syntax lines { rule=text_pattern => all_regions(rule, line_bounds); }
export syntax section { rule=text_pattern => single_region(rule, section_bounds, "nonempty section"); }
export syntax sections { rule=text_pattern => all_regions(rule, section_bounds); }

// A project syntax form can reuse the bounded, origin-preserving tokenizer.
export fn words_by(_ delimiters: Text, _ rule: Pattern<_>) {
    make_pattern({ (input, start, end) =>
        let (_, body, next) = line_bounds(input, start, end)
        var pos = start
        let values = collect {
            while pos < body {
                let (first, last, after) = split_region(input, pos, body, delimiters, delimiters, empty)
                if first == last { break }
                yield match_region(input, rule.run, first, last)
                pos = after
            }
        }
        (next, values)
    })
}

export syntax words { rule=text_pattern => words_by(spaces, rule); }
