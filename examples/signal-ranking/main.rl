let readings = #resource("readings.txt").parse { lines { int } }
let counts = counter(readings)

part 1 = sum id for (id, _) in counts.most_common(2)
part 2 = sum(readings.sort(first: 2))
