import { expr } from "std/core/fragments.rl"

local fn ascending(a, b) { a < b }
local fn descending(a, b) { b < a }

syntax order {
    "ascending" key=expr => { key: key, before: ascending };
    "descending" key=expr => { key: key, before: descending };
    key=expr "using" before=expr => { key: key, before: before };
}
