import { Text } from "./text.rl"
import { Range } from "./range.rl"
import { slice_text } from "./intrinsics.rl"

extension fn slice(self: Text, _ range: Range) { slice_text(self, range.start, range.end) }
