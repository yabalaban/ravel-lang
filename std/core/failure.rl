import { Text } from "./text.rl"
import { raise_requirement } from "./intrinsics.rl"

fn fail(message: Text) { raise_requirement(message) }
