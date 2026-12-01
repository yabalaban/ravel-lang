import { expr } from "../syntax/fragments.rl"

fn ascending(_ a, _ b) { a < b }
fn descending(_ a, _ b) { b < a }

export syntax order {
    "ascending" key=expr => { key: key, before: ascending };
    "descending" key=expr => { key: key, before: descending };
    key=expr "using" before=expr => { key: key, before: before };
}
