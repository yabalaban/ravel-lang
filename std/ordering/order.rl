import { expr } from "std/core/fragments.rl"

local fn ascending(_ a, _ b) { a < b }
local fn descending(_ a, _ b) { b < a }

syntax order {
    "ascending" key=expr => { key: key, before: ascending };
    "descending" key=expr => { key: key, before: descending };
    key=expr "using" before=expr => { key: key, before: before };
}
