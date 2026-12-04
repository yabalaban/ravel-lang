import { Text } from "./text.rl"
import { print_line } from "./intrinsics.rl"

// A projection may have any result type. The output boundary checks that
// the projected value can itself be encoded.
concept Encode { encode() -> _ }
concept Display { display() -> Text }
concept Debug { debug() -> Text }

// Ordinary data already has a structural representation.
extension fn encode(self) { self }
extension fn display(self) { "\(self)" }
extension fn debug(self) { "\(debug: self)" }

fn encode(value: Encode) { value.encode() }
fn display(value) { "\(value)" }
fn print(value) { print_line(display(value)) }
fn debug(value) { "\(debug: value)" }
