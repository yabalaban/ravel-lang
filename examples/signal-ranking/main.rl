let readings = #resource("readings.txt").parse { lines { int } }
let counts = counter(readings)

let frequent = counts.most_common(2).map { (item, _) => item }
part 1 = sum(frequent)
part 2 = sum(readings.sort(first: 2))
