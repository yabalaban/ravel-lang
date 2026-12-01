let routes = digraph { "oak" -> "elm"; "elm" -> "ash"; }
let paths = bfs("oak", routes.neighbors)

part 1 = paths.distance_to("ash")!
