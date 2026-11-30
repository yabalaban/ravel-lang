// Each vertex is a rail line. An edge means riders can change between the lines.
// Starting on Ember, plan the fewest-transfer journey to each requested line.
let network = graph {
    "Ember" -- "Violet";
    "Ember" -- "Amber";
    "Violet" -- "Cobalt";
    "Amber" -- "Cobalt";
    "Cobalt" -- "Quarry";
    "Amber" -- "Harbor";
    "Harbor" -- "Spruce";
    "Quarry" -- "Spruce";
}

let destinations = #resource("destinations.txt").parse { lines { ident } }
let tree = bfs("Ember", network.neighbors)
part 1 = sum tree.distance_to(stop)! for stop in destinations

// A tied journey follows the first neighbor listed in the graph.
// Count every line used by the chosen itineraries, including the start.
let lines_used = collect {
    for stop in destinations {
        for line in tree.path_to(stop)! { yield line }
    }
}
part 2 = lines_used.to_set().len()
