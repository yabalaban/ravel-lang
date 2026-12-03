import { Iterable } from "std/core/concepts.rl"
import { Option } from "std/core/option.rl"

extension fn map(self: Iterable<_>, transform) {
    collect { for item in self { yield transform(item) } }
}

extension fn filter(self: Iterable<_>, keep) {
    collect { for item in self { if keep(item) { yield item } } }
}

extension fn filter_map(self: Iterable<_>, transform) {
    collect {
        for item in self {
            if case Some(value) = transform(item) { yield value }
        }
    }
}

extension fn flat_map(self: Iterable<_>, transform) {
    collect { for item in self { for value in transform(item) { yield value } } }
}
