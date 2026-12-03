import { match } from "./match.rl"

type Result<T, E> = Ok(T) | Err(E)

extension fn map(self: Result<_, _>, _ transform) {
    match self { Ok(value) => Ok(transform(value)); Err(error) => Err(error); }
}

extension fn and_then(self: Result<_, _>, _ transform) {
    match self { Ok(value) => transform(value); Err(error) => Err(error); }
}

extension fn map_error(self: Result<_, _>, _ transform) {
    match self { Ok(value) => Ok(value); Err(error) => Err(transform(error)); }
}
