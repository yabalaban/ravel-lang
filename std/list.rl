import { list_push, list_pop_last, storage_len } from "./intrinsic.rl"

// Both operations update the receiver's storage place.
export extension fn push(self: List<_>, _ value) { list_push(self, value) }
export extension fn pop_last(self: List<_>) { list_pop_last(self) }

export extension fn reversed(self: List<_>) {
    let size = storage_len(self)
    collect { for i in 0..size { yield self[size - 1 - i] } }
}
