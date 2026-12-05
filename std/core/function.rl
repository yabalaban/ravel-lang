import { condition_value } from "./intrinsics.rl"

fn |>(value, apply) { apply(value) }

fn choose(condition, yes, no) { if condition_value(condition) { yes } else { no } }

fn repeat(seed, step, stop) {
    var previous = seed
    var next = step(seed)
    var round = 1
    while not stop(round, previous, next) {
        previous = next
        next = step(previous)
        round += 1
    }
    next
}
