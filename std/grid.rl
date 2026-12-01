import { List } from "./collections/array.rl"
import { storage_len } from "./runtime/intrinsics.rl"
import { match } from "./syntax/match.rl"
import { Range } from "./range.rl"
import { Option } from "./option.rl"
import { fail } from "./failure.rl"

export type Grid<T> = opaque { rows: List<List<T>> }
export type Direction = North | East | South | West

fn shape(_ rows: List<List<_>>) {
    let height = storage_len(rows)
    let width = if height == 0 { 0 } else { storage_len(rows[0]) }
    (width, height)
}

export extension fn grid(self: List<List<_>>) {
    let (width, _) = shape(self)
    for row in self {
        if storage_len(row) != width { fail("grid rows must have equal widths") }
    }
    Grid { rows: self }
}
export extension fn len(self: Grid<_>) {
    let (width, height) = shape(self.rows)
    width * height
}
export extension fn at(self: Grid<_>, _ position: (Int, Int)) {
    let (x,y) = position
    self.rows[y][x]
}
export extension fn updated(self: Grid<_>, _ position: (Int, Int), _ value) {
    let (x,y) = position
    var result = self
    result.rows[y][x] = value
    result
}
export extension fn contains_pos(self: Grid<_>, _ position) {
    let (x, y) = position
    let (width, height) = shape(self.rows)
    x in 0..width and y in 0..height
}
export extension fn only_position(self: Grid<_>, _ value) {
    let (width, height) = shape(self.rows)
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
