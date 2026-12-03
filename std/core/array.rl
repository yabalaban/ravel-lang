import { list_push, list_pop_last } from "./intrinsics.rl"

// Array is the engine's indexed copy-on-write storage. List is its Ravel alias.
type List<T> = alias Array<T>

// Both operations update the receiver's storage place.
extension fn push(var self: Array<_>, _ value) { list_push(self, value) }
extension fn pop_last(var self: Array<_>) { list_pop_last(self) }
