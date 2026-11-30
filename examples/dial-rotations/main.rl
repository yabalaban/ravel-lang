let rotation = grammar {
    "L" n=int => (-1, n);
    "R" n=int => ( 1, n);
}

let turns = #resource("input.txt").parse { lines { rotation } }

fn advance((pos, stops, clicks), (dir, n)) {
    let next = (pos + dir * n) % 100
    // Measured in the direction of travel, every multiple of 100 is a zero click.
    let travel = (dir * pos) % 100 + n
    let landed = if next == 0 { 1 } else { 0 }
    (next, stops + landed, clicks + travel div 100)
}

let (_, stops, clicks) = turns.fold((50, 0, 0), advance)
part 1 = stops
part 2 = clicks
