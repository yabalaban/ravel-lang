import { Option } from "./option.rl"

type Range = { start: Int, end: Int }

extension fn iter(self: Range) {
    var next = self.start
    { () =>
        if next < self.end {
            let value = next
            next += 1
            Some(value)
        } else { None }
    }
}
extension fn len(self: Range) {
    if self.start < self.end { self.end - self.start } else { 0 }
}
extension fn contains(self: Range, _ value: Int) {
    self.start <= value and value < self.end
}

extension fn encode(self: Range) { { start: self.start, end: self.end } }
extension fn display(self: Range) { "\(self.start)..\(self.end)" }
