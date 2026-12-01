// Source syntax consumes Ravel tokens at compile time. A clause consists of
// quoted tokens and name=fragment captures, followed by => projection and ;.
// The names below are the shipped vocabulary. Only this module may bind
// native capture handlers. Import or re-export them like other declarations.
// A custom standard library can supply a different vocabulary.

export syntax fragment expr = __expr          // One expression, evaluated once.
export syntax fragment ident = __ident        // An existing caller binding.
export syntax fragment block = __block        // A braced body as a zero-argument closure.
export syntax fragment place = __place        // A writable slot and update callback.
export syntax fragment match_arm = __arm      // One value pattern, guard and body.
export syntax fragment text_pattern = __pattern  // A bounded text recognition sequence.
export syntax fragment many = __rows          // Repeated token clauses up to the closing brace.

// Capture the statements up to the invocation's closing brace as one closure.
// The caller owns the captured names. Adjacent statements share a scope, and
// no statement runs until the projection calls the closure. Use block instead
// when the invocation must contain an additional pair of braces.
export syntax fragment statements = contents(block)

// A clause list keeps each pattern's bindings in scope for its guard and body.
export syntax fragment match_arms = clauses(match_arm)
export syntax fragment pattern_rules = clauses(text_pattern)
