//! Read a snapshot at a statement stop. The closest lexical binding wins.
use super::{Env, Value};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;

impl Env {
    /// Includes outer captures, preserving the distinction between data and
    /// callable or opaque values. This function never evaluates user code.
    pub fn inspect(&self) -> BTreeMap<String, Json> {
        let mut bindings = BTreeMap::new();
        let mut cursor = Some(self.clone());
        while let Some(env) = cursor {
            if env.0.prelude_exports.get() {
                break;
            }
            for (name, binding) in env.0.names.borrow().iter() {
                if name.starts_with('@') {
                    continue;
                }
                if bindings.len() == 64 {
                    return bindings;
                }
                bindings.entry(name.clone()).or_insert_with(|| {
                    let cell = binding.cell.borrow();
                    let value = binding.projected(&cell);
                    let repr = match value {
                        Value::Int(n) if n.bits() <= 256 => json!({"Int": n.to_string()}),
                        Value::Bool(b) => json!({"Bool":b}),
                        Value::Char(c) => json!({"Char":c}),
                        Value::Unit => json!({"Unit":null}),
                        _ => json!({"preview":clipped(&preview(value, None, 0), 180)}),
                    };
                    json!({"mutable":binding.mutable,"value":repr})
                });
            }
            cursor = env.0.parent.clone();
        }
        bindings
    }
}

use super::{Observer, Program};
use crate::ast::{Stmt, S};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Step,
    Continue,
}

#[derive(Deserialize)]
pub struct Breakpoint {
    pub path: String,
    pub line: usize,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Command {
    pub after: u64,
    pub mode: Mode,
    pub breakpoints: Vec<Breakpoint>,
}

/// Replays the same immutable input until the requested dynamic statement,
/// completion, or a diagnostic. Earlier stops do not allocate snapshots.
pub fn run(
    program: &Program,
    resources: &crate::Files,
    command: Command,
) -> Result<Json, crate::Diagnostic> {
    let cursor = Cursor::new(program, command);
    super::run_buffered(
        program,
        &|p| resources.get(p).cloned(),
        Some(Observer::Debug(cursor)),
    )
}

pub(super) struct Cursor<'a> {
    program: &'a Program,
    after: u64,
    mode: Mode,
    index: u64,
    // A span starts on a breakpoint line iff its byte offset is in that line's interval.
    breakpoints: BTreeMap<String, BTreeMap<usize, usize>>,
}

const CONTINUE_LIMIT: u64 = 100_000;

impl<'a> Cursor<'a> {
    fn new(program: &'a Program, command: Command) -> Self {
        let mut lines = BTreeMap::<String, BTreeSet<usize>>::new();
        for bp in command.breakpoints {
            lines.entry(bp.path).or_default().insert(bp.line);
        }
        let mut breakpoints = BTreeMap::new();
        for (path, requested) in lines {
            if let Some(source) = program.sources.get(&path) {
                let mut ranges = BTreeMap::new();
                let mut offset = 0;
                for (i, text) in source.split_inclusive('\n').enumerate() {
                    let end = offset + text.len();
                    if requested.contains(&(i + 1)) {
                        ranges.insert(offset, end);
                    }
                    offset = end;
                }
                breakpoints.insert(path, ranges);
            }
        }
        Self {
            program,
            after: command.after,
            mode: command.mode,
            index: 0,
            breakpoints,
        }
    }

    pub(super) fn before_statement(&mut self, path: &str, stmt: &Stmt, env: &Env) -> Option<Json> {
        if path.starts_with("std/")
            || matches!(stmt.kind, S::Type(..) | S::Fn { .. })
        {
            return None;
        }
        self.index += 1;
        if self.index <= self.after {
            return None;
        }
        let at_breakpoint = || {
            self.breakpoints
                .get(path)
                .and_then(|ranges| ranges.range(..=stmt.span[0]).next_back())
                .is_some_and(|(_, end)| stmt.span[0] < *end)
        };
        let reason = match self.mode {
            Mode::Step => "step",
            Mode::Continue if at_breakpoint() => "breakpoint",
            Mode::Continue if self.index - self.after >= CONTINUE_LIMIT => "limit",
            Mode::Continue => return None,
        };
        let span = crate::Span::new(path, &self.program.sources[path], stmt.span);
        let (locals, truncated) = env.preview_locals(self.program);
        Some(
            json!({"index":self.index, "reason":reason, "source":span, "locals":locals, "localsTruncated":truncated}),
        )
    }
}

impl Env {
    fn preview_locals(&self, program: &Program) -> (Vec<Json>, bool) {
        let mut locals = Vec::new();
        let mut names = BTreeSet::new();
        let mut scope = Some(self);
        while let Some(env) = scope {
            if env.0.prelude_exports.get() {
                break;
            }
            for (name, binding) in env.0.names.borrow().iter() {
                if name.starts_with('@') || !names.insert(name.clone()) {
                    continue;
                }
                let cell = binding.cell.borrow();
                let value = binding.projected(&cell);
                if matches!(value, Value::Uninitialized) {
                    continue;
                }
                if locals.len() == 64 {
                    return (locals, true);
                }
                locals.push(json!({"name":name, "mutable":binding.mutable, "value":clipped(&preview(value, Some(program), 0), 180)}));
            }
            scope = env.0.parent.as_ref();
        }
        (locals, false)
    }
}

fn clipped(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

fn integer(n: &num_bigint::BigInt) -> String {
    if n.bits() > 256 {
        format!("<{}-bit integer>", n.bits())
    } else {
        n.to_string()
    }
}

// Only sample a few values at each level; a stop on a large input never
// serializes the input graph, evaluates members, or expands captured closures.
fn sample(items: impl Iterator<Item = String>, len: usize, depth: usize) -> String {
    if depth >= 2 {
        return format!("…{len}");
    }
    let mut values: Vec<_> = items.take(4).collect();
    if len > 4 {
        values.push(format!("… +{}", len - 4));
    }
    values.join(", ")
}

pub(super) fn preview(value: &Value, program: Option<&Program>, depth: usize) -> String {
    use Value::*;
    if let Some(text) = value.text_prefix(81) {
        return format!("{:?}", clipped(&text, 80));
    }
    if let Record(Some(id), _) = value {
        if program.is_none_or(|p| p.private_records.contains_key(id)) {
            return format!("<{}>", id.rsplit("::").next().unwrap());
        }
    }
    match value {
        Unit => "()".into(),
        Bool(x) => x.to_string(),
        Int(n) => integer(n),
        Char(c) => format!("{c:?}"),
        Array(_) if value.packed_sequence().is_some() => {
            let bytes = &value.packed_sequence().unwrap().bytes;
            let mut chars = bytes.chars();
            let mut values = chars
                .by_ref()
                .take(4)
                .map(|c| format!("{c:?}"))
                .collect::<Vec<_>>();
            if chars.next().is_some() {
                values.push("…".into());
            }
            format!("[{}]", values.join(", "))
        }
        Array(xs) => format!(
            "[{}]",
            sample(
                xs.iter().map(|v| preview(v, program, depth + 1)),
                xs.len(),
                depth
            )
        ),
        Tuple(xs) => format!(
            "({})",
            sample(
                xs.iter().map(|v| preview(v, program, depth + 1)),
                xs.len(),
                depth
            )
        ),
        OrderedMap(xs) => format!(
            "Map {{{}}}",
            sample(
                xs.iter().map(|(k, v)| format!(
                    "{}: {}",
                    preview(k, program, depth + 1),
                    preview(v, program, depth + 1)
                )),
                xs.len(),
                depth
            )
        ),
        Record(name, fields) => format!(
            "{}{{{}}}",
            name.as_deref()
                .and_then(|s| s.rsplit("::").next())
                .unwrap_or(""),
            sample(
                fields
                    .iter()
                    .map(|(k, v)| format!("{k}: {}", preview(v, program, depth + 1))),
                fields.len(),
                depth
            )
        ),
        Variant(_, tag, xs) if xs.is_empty() => tag.clone(),
        Variant(_, tag, xs) => format!(
            "{tag}({})",
            sample(
                xs.iter().map(|v| preview(v, program, depth + 1)),
                xs.len(),
                depth
            )
        ),
        Fn(_) | Cursor(_) | Method(..) | Mutator(_) | Primitive(_) | Ctor(..) => {
            "<function>".into()
        }
        PatternInput(_) => "<pattern input>".into(),
        Uninitialized => "<uninitialized>".into(),
    }
}
