var visits: Map<Text, Int> = {}
for stop in ["north", "east", "north"] {
    visits[stop, default: 0] += 1
}

part 1 = visits["north"]
part 2 = visits["west", default: 0]
