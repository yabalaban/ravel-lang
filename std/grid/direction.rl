import { match } from "../syntax/match.rl"

export type Direction = North | East | South | West

export extension fn left(self: Direction) {
    match self { North => West; West => South; South => East; East => North; }
}
export extension fn right(self: Direction) {
    match self { North => East; East => South; South => West; West => North; }
}
export extension fn step(self: Direction) {
    match self { North => (0, -1); East => (1, 0); South => (0, 1); West => (-1, 0); }
}
