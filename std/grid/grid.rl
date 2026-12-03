import { List } from "std/core/array.rl"
import { len } from "std/core/access.rl"
import { match } from "std/core/match.rl"
import { Range } from "std/core/range.rl"
import { Option } from "std/core/option.rl"
import { fail } from "std/core/failure.rl"

export type Grid<T> = opaque { rows: List<List<T>> }

fn shape(_ rows: List<List<_>>) {
    let height = rows.len()
    let width = if height == 0 { 0 } else { rows[0].len() }
    (width, height)
}

export extension fn grid(self: List<List<_>>) {
    let (width, _) = shape(self)
    for row in self {
        if row.len() != width { fail("grid rows must have equal widths") }
    }
    Grid { rows: self }
}
export extension fn len(self: Grid<_>) {
    let (width, height) = shape(self.rows)
    width * height
}
export extension fn width(self: Grid<_>) {
    let (width, _) = shape(self.rows)
    width
}
export extension fn height(self: Grid<_>) { self.rows.len() }
export extension fn lookup(self: Grid<_>, _ position: (Int, Int)) {
    if self.contains_pos(position) { Some(self.at(position)) } else { None }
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
    0 <= x and x < width and 0 <= y and y < height
}
export extension fn enumerate(self: Grid<_>, _ keep) {
    let (width, height) = shape(self.rows)
    collect {
        for y in 0..height {
            let row = self.rows[y]
            for x in 0..width {
                let tile = row[x]
                if keep(tile) { yield ((x, y), tile) }
            }
        }
    }
}
export extension fn enumerate(self: Grid<_>) { self.enumerate { _ => true } }

export extension fn only_position(self: Grid<_>, _ value) {
    let (width, height) = shape(self.rows)
    var found = None
    for y in 0..height {
        let row = self.rows[y]
        for x in 0..width {
            if row[x] == value {
                if case Some(_) = found { fail("only_position found multiple equal cells") }
                found = Some((x,y))
            }
        }
    }
    match found {
        Some(position) => position;
        None => fail("only_position found no equal cell");
    }
}
