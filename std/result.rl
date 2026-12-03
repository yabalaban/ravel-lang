import { match } from "./syntax/match.rl"

export type Result<T, E> = Ok(T) | Err(E)

export extension fn map(self: Result<_, _>, _ transform) {
    match self { Ok(value) => Ok(transform(value)); Err(error) => Err(error); }
}

export extension fn and_then(self: Result<_, _>, _ transform) {
    match self { Ok(value) => transform(value); Err(error) => Err(error); }
}

export extension fn map_error(self: Result<_, _>, _ transform) {
    match self { Ok(value) => Ok(value); Err(error) => Err(transform(error)); }
}
