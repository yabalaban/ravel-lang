let pulse = grammar { "pulse(" int ")"; }
let read = match {
    pulse(n) => n;
    _ => 0;
}

let frames = ["pulse(07)", "pulse(?)", "xxpulse(8)"]
part 1 = sum(frames.map(read))
