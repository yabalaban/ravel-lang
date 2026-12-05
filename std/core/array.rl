import { list_push, list_pop_last } from "./intrinsics.rl"
import { len } from "./access.rl"

// Array is the engine's indexed copy-on-write storage. List is its Ravel alias.
type List<T> = alias Array<T>

// Both operations update the receiver's storage place.
extension fn push(var self: Array<_>, value) { list_push(self, value) }
extension fn pop_last(var self: Array<_>) { list_pop_last(self) }

extension fn appending(self: Array<_>, item) {
    var result = self
    result.push(item)
    result
}

extension fn drop_last(self: Array<_>) {
    var result = self
    if result.len() > 0 { result.pop_last() }
    result
}
