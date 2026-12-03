import { list_push, list_pop_last, storage_len } from "../runtime/intrinsics.rl"

// Array is the engine's indexed copy-on-write storage. List is its Ravel alias.
export type List<T> = alias Array<T>

// Both operations update the receiver's storage place.
export extension fn push(var self: Array<_>, _ value) { list_push(self, value) }
export extension fn pop_last(var self: Array<_>) { list_pop_last(self) }

export extension fn reversed(self: Array<_>) {
    var i = storage_len(self)
    collect {
        while i > 0 {
            i -= 1
            yield self[i]
        }
    }
}
