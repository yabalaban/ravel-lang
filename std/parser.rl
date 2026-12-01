// Input-text parsing. The source-syntax fragment text_pattern captures the rule
// written inside braces. At run time that recognizer consumes bounded input
// text. Only mismatch permits an alternative; fatal errors retain their spans.
import { Grammar } from "./types.rl"
import { text_pattern } from "./syntax.rl"
import { recognize, make_pattern, match_step, after_literal, line_bounds, reject_region, match_region, word_bounds } from "./runtime.rl"
import { Option, unwrap, fail } from "./collections.rl"

export syntax parse(text) {
    rule=text_pattern => {
        let (_, value) = recognize(text, rule, 0, true, Some, None)
        value!
    };
}

export syntax scan(text) {
    rule=text_pattern => {
        var pos = 0
        collect {
            while true {
                let (next, item) = recognize(text, rule, pos, false, Some, None)
                if next == pos { break }
                if case Some(value) = item { yield value }
                pos = next
            }
        }
    };
}

fn repeated(_ rule, _ separator) {
    make_pattern((input, start, end) => {
        var pos = start
        var required = false
        let values = collect {
            while true {
                let (next, hit) = match_step(input, rule, pos, end, required, Some, None)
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

fn single_region(_ rule: Grammar<_>, _ sections) {
    make_pattern((input, start, end) => {
        let (first, last, next) = region(input, start, end, sections)
        if first == end {
            reject_region(input, end, if sections { "nonempty section" } else { "line" })
        }
        (next, match_region(input, rule, first, last))
    })
}

fn all_regions(_ rule, _ sections) {
    make_pattern((input, start, end) => {
        var pos = start
        let values = collect {
            while pos < end {
                let (first, last, next) = region(input, pos, end, sections)
                pos = next
                if first == end { break }
                yield match_region(input, rule, first, last)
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
                yield match_region(input, rule, first, last)
                pos = last
            }
        }
        (next, values)
    });
}
