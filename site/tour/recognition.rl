let pulse = grammar { "pulse(" int ")"; }
let tape = "static: pulse(7) ? pulse(?) ~ pulse(03)"

part 1 = "pulse(03)".parse { pulse }
part 2 = sum(tape.scan { pulse })
