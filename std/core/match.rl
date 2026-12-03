import { expr, match_arms } from "./fragments.rl"

// With a subject, evaluate the selected arm here. Without one, return a matcher.
syntax match [expr] { arms=match_arms => arms; }
