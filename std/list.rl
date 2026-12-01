import { List } from "./storage.rl"
import { list_push, list_pop_last, storage_len } from "./runtime.rl"

// Both operations update the receiver's storage place.
export extension fn push(self: List<_>, _ value) { list_push(self, value) }
export extension fn pop_last(self: List<_>) { list_pop_last(self) }

export extension fn reversed(self: List<_>) {
    var i = storage_len(self)
    collect {
        while i > 0 {
            i -= 1
            yield self[i]
        }
    }
}
