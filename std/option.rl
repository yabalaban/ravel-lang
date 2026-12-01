import { fail } from "./failure.rl"
import { match } from "./syntax/match.rl"

export type Option<T> = None | Some(T)

export extension fn unwrap(self: Option<_>) {
    match self { Some(value) => value; None => fail("cannot unwrap None"); }
}
