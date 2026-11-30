let readings = #resource("input.txt").parse { lines { int } }
var total = 0

for reading in readings {
    total += reading
}

part 1 = total
