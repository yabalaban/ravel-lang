import { fail } from "./failure.rl"
import { match } from "./syntax/match.rl"

export type Option<T> = None | Some(T)

export extension fn unwrap(self: Option<_>) {
    match self { Some(value) => value; None => fail("cannot unwrap None"); }
}


export extension fn map(self: Option<_>, _ transform) {
    match self { Some(value) => Some(transform(value)); None => None; }
}

export extension fn and_then(self: Option<_>, _ transform) {
    match self { Some(value) => transform(value); None => None; }
}

export extension fn unwrap_or(self: Option<_>, _ fallback) {
    match self { Some(value) => value; None => fallback; }
}

export extension fn unwrap_or_else(self: Option<_>, _ fallback) {
    match self { Some(value) => value; None => fallback(); }
}
