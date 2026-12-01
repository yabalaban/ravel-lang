let relays = digraph {
    "dish" -> "ridge";
    "ridge" -> "harbor";
    "island";
}
let routes = bfs("dish", relays.neighbors)

fn arrival(_ sent: Int, _ hops: Option<Int>) -> Option<Int> {
    match hops {
        Some(n) => Some(sent + n);
        None => None;
    }
}

part 1 = arrival(7, routes.distance_to("harbor"))
part 2 = arrival(7, routes.distance_to("island"))
