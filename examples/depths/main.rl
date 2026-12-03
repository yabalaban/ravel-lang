let depths = #resource("depths.txt").parse { lines { int } }
let rises = { xs => count (a, b) in xs.adjacent_pairs() where a < b }
part 1 = rises(depths)
part 2 = rises(depths.windows(3).map(sum))
