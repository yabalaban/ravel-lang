import { Map, remove, keys } from "std/core/map.rl"
import { iter, len } from "std/core/access.rl"
import { Option } from "std/core/option.rl"
import { match } from "std/core/match.rl"
import { Iterable, Hashable } from "std/core/concepts.rl"

type Set<T> = opaque { entries: Map<T, Unit> }

fn set(_ xs: Iterable<Hashable>) {
    var result = Set { entries: {} }
    for value in xs { result.add(value) }
    result
}

extension fn iter(self: Set<_>) {
    let pull = self.entries.iter()
    { () => match pull() { Some((key, _)) => Some(key); None => None; } }
}
extension fn len(self: Set<_>) { self.entries.len() }
extension fn contains(self: Set<_>, _ value) { value in self.entries }

extension fn to_set(self: Iterable<Hashable>) { set(self) }

extension fn add(var self: Set<_>, _ value) {
    if not (value in self.entries) { self.entries[value] = () }
}

extension fn union(self: Set<_>, _ other: Set<_>) {
    var result = self
    for item in other { result.add(item) }
    result
}

extension fn intersection(self: Set<_>, _ other: Set<_>) {
    var result = set([])
    for item in self { if item in other { result.add(item) } }
    result
}

extension fn remove(var self: Set<_>, _ key) { self.entries.remove(key) }

extension fn encode(self: Set<_>) { self.entries.keys() }
extension fn display(self: Set<_>) { "Set\(self.entries.keys())" }
