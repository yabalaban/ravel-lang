type Tile = Wall | Floor | Start | Exit
let tile = pattern {
    "#" => Wall;
    "." => Floor;
    "S" => Start;
    "E" => Exit;
}
let maze = #resource("maze.txt").parse { lines { many { tile } } }.grid()
let start = maze.only_position(Start)
let exit = maze.only_position(Exit)
let moves = match {
    (pos, facing) => collect {
        yield edge((pos, facing.left()), cost: 1000)
        yield edge((pos, facing.right()), cost: 1000)
        let ahead = pos + facing.step()
        if maze.contains_pos(ahead) and maze[ahead] != Wall {
            yield edge((ahead, facing), cost: 1)
        }
    };
}
let at_exit = match { (pos, _) => pos == exit; }
let routes = dijkstra((start, East), moves, goal: at_exit)
part 1 = routes.cost
part 2 = routes.states_on_any_best_path().count_distinct_by { ((pos, _)) => pos }
