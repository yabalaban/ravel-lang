import { make_grid, grid_shape } from "./intrinsic.rl"
import { Option, fail } from "./collections.rl"
export import { graph, digraph, neighbors } from "./graph.rl"

export type Direction = North | East | South | West

export extension fn grid(self) { make_grid(self) }
export extension fn contains_pos(self: Grid<_>, _ position) {
    let (x, y) = position
    let (width, height) = grid_shape(self)
    x in 0..width and y in 0..height
}
export extension fn only_position(self: Grid<_>, _ value) {
    let (width, height) = grid_shape(self)
    var found = None
    for y in 0..height {
        for x in 0..width {
            if self[(x,y)] == value {
                match found {
                    Some(_) => fail("only_position found multiple equal cells");
                    None => ();
                }
                found = Some((x,y))
            }
        }
    }
    match found {
        Some(position) => position;
        None => fail("only_position found no equal cell");
    }
}
export extension fn left(self: Direction) {
    match self { North => West; West => South; South => East; East => North; }
}
export extension fn right(self: Direction) {
    match self { North => East; East => South; South => West; West => North; }
}
export extension fn step(self: Direction) {
    match self { North => (0, -1); East => (1, 0); South => (0, 1); West => (-1, 0); }
}
