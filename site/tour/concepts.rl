import { Countable, Iterable } from "std/collections/concepts.rl"

concept Readings { Countable; Iterable<Int> }

fn summary(_ values: Readings) {
    (values.len(), sum(values))
}

part 1 = summary([5, 3, 7])
part 2 = summary(5..8)
