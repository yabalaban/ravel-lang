let relays = digraph {
    "dish" -> "ridge";
    "ridge" -> "harbor";
    "island";
}
let routes = bfs("dish", relays.neighbors)

fn arrival(_ sent: Int, _ hops: Option<Int>) -> Option<Int> {
    if case Some(n) = hops { Some(sent + n) } else { None }
}

part 1 = arrival(7, routes.distance_to("harbor"))
part 2 = arrival(7, routes.distance_to("island"))
