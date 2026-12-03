import { join } from "../text/operations.rl"
import { List } from "std/core/array.rl"
import { len } from "std/core/access.rl"
import { match } from "std/core/match.rl"
import { Range } from "std/core/range.rl"
import { Option } from "std/core/option.rl"
import { fail } from "std/core/failure.rl"

type Grid<T> = opaque { rows: List<List<T>> }

local fn shape(_ rows: List<List<_>>) {
    let height = rows.len()
    let width = if height == 0 { 0 } else { rows[0].len() }
    (width, height)
}

extension fn grid(self: List<List<_>>) {
    let (width, _) = shape(self)
    for row in self {
        if row.len() != width { fail("grid rows must have equal widths") }
    }
    Grid { rows: self }
}
extension fn len(self: Grid<_>) {
    let (width, height) = shape(self.rows)
    width * height
}
extension fn width(self: Grid<_>) {
    let (width, _) = shape(self.rows)
    width
}
extension fn height(self: Grid<_>) { self.rows.len() }
extension fn lookup(self: Grid<_>, _ position: (Int, Int)) {
    if self.contains_pos(position) { Some(self.at(position)) } else { None }
}
extension fn at(self: Grid<_>, _ position: (Int, Int)) {
    let (x,y) = position
    self.rows[y][x]
}
extension fn updated(self: Grid<_>, _ position: (Int, Int), _ value) {
    let (x,y) = position
    var result = self
    result.rows[y][x] = value
    result
}
extension fn contains_pos(self: Grid<_>, _ position) {
    let (x, y) = position
    let (width, height) = shape(self.rows)
    0 <= x and x < width and 0 <= y and y < height
}
extension fn enumerate(self: Grid<_>, _ keep) {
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
extension fn enumerate(self: Grid<_>) { self.enumerate { _ => true } }

extension fn only_position(self: Grid<_>, _ value) {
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

extension fn encode(self: Grid<_>) { self.rows }

extension fn display(self: Grid<_>) {
    let lines = collect {
        for row in self.rows {
            let cells = collect { for cell in row { yield "\(cell)" } }
            yield cells.join(" ")
        }
    }
    lines.join("\n")
}
