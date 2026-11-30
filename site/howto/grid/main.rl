let tiles = #resource("map.txt").parse { lines { chars } }.grid()

part 1 = tiles.only_position('S')
part 2 = tiles.only_position('E')
