import { Text } from "./text.rl"
import { raise_requirement } from "./runtime/intrinsics.rl"

export fn fail(_ message: Text) { raise_requirement(message) }
