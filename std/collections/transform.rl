import { Iterable } from "std/core/concepts.rl"
import { Option } from "std/core/option.rl"

export extension fn map(self: Iterable<_>, _ transform) {
    collect { for item in self { yield transform(item) } }
}

export extension fn filter(self: Iterable<_>, _ keep) {
    collect { for item in self { if keep(item) { yield item } } }
}

export extension fn filter_map(self: Iterable<_>, _ transform) {
    collect {
        for item in self {
            if case Some(value) = transform(item) { yield value }
        }
    }
}

export extension fn flat_map(self: Iterable<_>, _ transform) {
    collect { for item in self { for value in transform(item) { yield value } } }
}
