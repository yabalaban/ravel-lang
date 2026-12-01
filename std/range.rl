import { Option } from "./option.rl"

export type Range = { start: Int, end: Int }

export extension fn iter(self: Range) {
    var next = self.start
    () => {
        if next < self.end {
            let value = next
            next += 1
            Some(value)
        } else { None }
    }
}
export extension fn len(self: Range) {
    if self.start < self.end { self.end - self.start } else { 0 }
}
export extension fn contains(self: Range, _ value: Int) {
    self.start <= value and value < self.end
}
