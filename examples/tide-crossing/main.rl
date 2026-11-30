// . is a pier, ~ is a tidal tile. Both endpoints are piers.
let path = #resource("causeway.txt").parse { line { chars } }
let finish = path.len() - 1

let moves = match {
    (pos, phase) => collect {
        let next_phase = (phase + 1) % 3
        for step in [-1, 0, 1] {
            let next = pos + step
            if next in path.indices() and (path[next] == '.' or next_phase != 0) {
                yield (next, next_phase)
            }
        }
    };
}

let tree = bfs((0, 0), moves)
let arrivals = (0..3).map(phase => tree.distance_to((finish, phase)))
let times = collect { for case Some(t) in arrivals { yield t } }

part 1 = finish
part 2 = times.min()
