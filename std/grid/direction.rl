import { match } from "std/core/match.rl"

type Direction = North | East | South | West

extension fn left(self: Direction) {
    match self { North => West; West => South; South => East; East => North; }
}
extension fn right(self: Direction) {
    match self { North => East; East => South; South => West; West => North; }
}
extension fn step(self: Direction) {
    match self { North => (0, -1); East => (1, 0); South => (0, 1); West => (-1, 0); }
}
