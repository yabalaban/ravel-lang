import { Pattern, PatternInput, make_pattern, split, reject } from "std/core/pattern.rl"
import { text_pattern } from "std/core/fragments.rl"

// Keep bare carriage returns as data. Only a CR adjacent to LF is stripped.
local let empty = ""
local let lf = "\n"
local let cr = "\r"
fn line_bounds(_ input: PatternInput, _ start, _ end) {
    input.split(start, end, empty, lf, cr)
}

local fn skip_blank_lines(_ input, _ start, _ end) {
    var pos = start
    while pos < end {
        let (_, body, next) = line_bounds(input, pos, end)
        if body != pos { break }
        pos = next
    }
    pos
}

local fn section_bounds(_ input, _ start, _ end) {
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

local fn single_region(_ rule: Pattern<_>, _ bounds: readonly fn(PatternInput, Int, Int) -> (Int, Int, Int), _ expected) {
    make_pattern({ (input, start, end) =>
        let (first, last, next) = bounds(input, start, end)
        if first == end {
            input.reject(end, expected)
        }
        (next, rule.whole(input, first, last))
    })
}

local fn all_regions(_ rule: Pattern<_>, _ bounds: readonly fn(PatternInput, Int, Int) -> (Int, Int, Int)) {
    make_pattern({ (input, start, end) =>
        var pos = start
        let values = collect {
            while pos < end {
                let (first, last, next) = bounds(input, pos, end)
                pos = next
                if first == end { break }
                yield rule.whole(input, first, last)
            }
        }
        (pos, values)
    })
}

syntax line { rule=text_pattern => single_region(rule, line_bounds, "line"); }
syntax lines { rule=text_pattern => all_regions(rule, line_bounds); }
syntax section { rule=text_pattern => single_region(rule, section_bounds, "nonempty section"); }
syntax sections { rule=text_pattern => all_regions(rule, section_bounds); }
