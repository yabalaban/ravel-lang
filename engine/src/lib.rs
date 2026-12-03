//! Source-bundle compiler and target-independent program semantics.
pub mod ast;
mod builtins;
mod check;
pub mod eval;
mod grammar;
mod overloads;
pub mod syntax;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Files = BTreeMap<String, String>;
pub(crate) fn runtime_module(path: &str) -> bool {
    path == "std/runtime/intrinsics.rl"
}
pub(crate) const SET_TYPE: &str = "std/collections/set.rl::Set";
pub(crate) const RANGE_TYPE: &str = "std/range.rl::Range";
pub const PRELUDE_PATH: &str = "std/prelude.rl";
pub(crate) const TEXT_TYPE: &str = "std/text/text.rl::Text";
pub(crate) const PATTERN_INPUT: &str = "std/runtime/intrinsics.rl::PatternInput";
pub(crate) const PATTERN_TYPE: &str = "std/syntax/pattern.rl::Pattern";

pub fn standard_library() -> Files {
    include!(concat!(env!("OUT_DIR"), "/stdlib.rs"))
}

#[derive(Debug, Clone, Serialize)]
pub struct Span {
    pub path: String,
    pub start: [usize; 2],
    pub end: [usize; 2],
}

fn coordinate(text: &str, byte: usize) -> [usize; 2] {
    let mut line = 1;
    let mut column = 1;
    for (offset, c) in text.char_indices() {
        if offset >= byte {
            break;
        }
        if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    [line, column]
}

impl Span {
    pub fn new(path: &str, text: &str, range: ast::Range) -> Self {
        Self {
            path: path.into(),
            start: coordinate(text, range[0]),
            end: coordinate(text, range[1]),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DataSpan {
    #[serde(flatten)]
    pub span: Span,
    pub excerpt: String,
    pub expected: Vec<String>,
}
impl DataSpan {
    pub fn new(path: &str, text: &str, range: ast::Range, expected: Vec<String>) -> Self {
        let left = text[..range[0]].rfind('\n').map_or(0, |i| i + 1);
        let right = text[range[0]..]
            .find('\n')
            .map_or(text.len(), |i| range[0] + i);
        Self {
            span: Span::new(path, text, range),
            excerpt: text[left..right].trim_end_matches('\r').into(),
            expected,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnostic {
    pub phase: &'static str,
    pub code: &'static str,
    pub source: Span,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<DataSpan>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Program {
    pub entry: String,
    pub sources: Files,
    pub modules: BTreeMap<String, ast::Module>,
    pub order: Vec<String>,
    #[serde(default)]
    pub(crate) method_sites: MethodSites,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) argument_orders: ArgumentOrders,
    #[serde(default)]
    pub(crate) witnesses: Witnesses,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) type_aliases: TypeAliases,
    pub(crate) layouts: BTreeMap<String, ModuleLayout>,
    pub(crate) private_records: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct RuntimeNames {
    values: BTreeSet<String>,
    methods: BTreeSet<String>,
    types: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ModuleLayout {
    imports: Vec<(String, RuntimeNames)>,
    exports: RuntimeNames,
}

/// The nominal identity underneath a source alias. Structural types have no name.
pub(crate) type TypeAliases = BTreeMap<String, Option<String>>;

/// Field-ending byte offset in each module maps to the checked receiver operation.
pub(crate) type MethodSites = BTreeMap<String, BTreeMap<usize, String>>;

/// Module and full call span map declaration slots to evaluated source arguments.
pub(crate) type ArgumentOrders =
    BTreeMap<String, BTreeMap<usize, BTreeMap<usize, Vec<ArgumentSource>>>>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum ArgumentSource {
    Direct(usize),
    TupleItem(usize, usize),
    RecordField(usize, String),
    Default(usize),
}

impl ArgumentSource {
    pub(crate) fn argument(&self) -> Option<usize> {
        match self {
            Self::Direct(index) | Self::TupleItem(index, _) | Self::RecordField(index, _) => {
                Some(*index)
            }
            Self::Default(_) => None,
        }
    }
}

/// Requirement, access module, then receiver identity.
pub(crate) type Witnesses =
    BTreeMap<String, BTreeMap<String, BTreeMap<String, MethodWitness>>>;

pub(crate) const ANONYMOUS_FIELD_WITNESS: &str = "@anonymous-field";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum MethodWitness {
    Field,
    Extension {
        path: String,
        method: String,
        arguments: Option<Vec<ArgumentSource>>,
    },
}

impl Program {
    pub fn error(
        &self,
        path: &str,
        range: ast::Range,
        phase: &'static str,
        code: &'static str,
        message: impl Into<String>,
    ) -> Diagnostic {
        Diagnostic {
            phase,
            code,
            source: Span::new(
                path,
                self.sources.get(path).map(String::as_str).unwrap_or(""),
                range,
            ),
            message: message.into(),
            data: None,
        }
    }
}

pub fn canonical(path: &str) -> Result<String, String> {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains('\0')
        || path.as_bytes().get(1) == Some(&b':')
    {
        return Err(format!("invalid bundle path {path:?}"));
    }
    let mut components = Vec::new();
    for c in path.split('/') {
        match c {
            "" | "." => (),
            ".." => {
                components
                    .pop()
                    .ok_or_else(|| format!("path escapes bundle root: {path}"))?;
            }
            _ => components.push(c),
        }
    }
    if components.is_empty() {
        return Err(format!("empty bundle path {path:?}"));
    }
    let normalized = components.join("/");
    if normalized.as_bytes().get(1) == Some(&b':') {
        return Err(format!("invalid bundle path {path:?}"));
    }
    Ok(normalized)
}

pub fn resolve(from: &str, relative: &str) -> Result<String, String> {
    if relative.is_empty() || relative.starts_with('/') || relative.as_bytes().get(1) == Some(&b':')
    {
        return Err(format!("invalid bundle path {relative:?}"));
    }
    if relative.starts_with("std/") {
        return canonical(relative);
    }
    match from.rsplit_once('/') {
        Some((parent, _)) => canonical(&format!("{parent}/{relative}")),
        None => canonical(relative),
    }
}

fn bundle_error(path: &str, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        phase: "compile",
        code: "module",
        source: Span::new(path, "", [0, 0]),
        message: message.into(),
        data: None,
    }
}

fn normalize(files: &Files, library: bool) -> Result<BTreeMap<String, &str>, Diagnostic> {
    let mut result = BTreeMap::new();
    for (raw, source) in files {
        let path = canonical(raw).map_err(|e| bundle_error(raw, e))?;
        if library != path.starts_with("std/") {
            return Err(bundle_error(
                raw,
                "standard library sources must come from the library bundle",
            ));
        }
        if result.insert(path.clone(), source.as_str()).is_some() {
            return Err(bundle_error(
                raw,
                format!("duplicate canonical path {path}"),
            ));
        }
    }
    Ok(result)
}

pub fn compile_bundle(
    entry: &str,
    project: &Files,
    library: &Files,
) -> Result<Program, Diagnostic> {
    let project = normalize(project, false)?;
    let library = normalize(library, true)?;
    compile_with(entry, |path| {
        project
            .get(path)
            .or_else(|| library.get(path))
            .copied()
            .map(str::to_owned)
            .ok_or_else(|| format!("missing module {path}"))
    })
}

/// The loader is called once per reachable logical path. Only the host sees filesystem paths.
pub fn compile_with(
    entry: &str,
    mut load: impl FnMut(&str) -> Result<String, String>,
) -> Result<Program, Diagnostic> {
    let entry = canonical(entry).map_err(|e| bundle_error(entry, e))?;
    if entry.starts_with("std/") || !entry.ends_with(".rl") {
        return Err(bundle_error(&entry, "expected a project .rl entry"));
    }
    let mut p = empty_program(entry.clone());
    let mut active = BTreeSet::new();
    let mut forms = BTreeMap::new();
    parse_module(&mut p, PRELUDE_PATH, &mut active, &mut forms, &mut load)?;
    parse_module(&mut p, &entry, &mut active, &mut forms, &mut load)?;
    (
        p.method_sites,
        p.argument_orders,
        p.witnesses,
        p.type_aliases,
        p.layouts,
        p.private_records,
    ) = check::check(&p)?;
    for module in p.modules.values_mut() {
        module.imports.clear();
        module.body.retain(|stmt| !matches!(stmt.unexported().kind, ast::S::Concept(..)));
    }
    Ok(p)
}

fn empty_program(entry: String) -> Program {
    Program {
        entry,
        sources: Files::new(),
        modules: BTreeMap::new(),
        order: Vec::new(),
        method_sites: BTreeMap::new(),
        argument_orders: BTreeMap::new(),
        witnesses: BTreeMap::new(),
        type_aliases: BTreeMap::new(),
        layouts: BTreeMap::new(),
        private_records: BTreeMap::new(),
    }
}

fn parse_module(
    p: &mut Program,
    path: &str,
    active: &mut BTreeSet<String>,
    syntax_exports: &mut BTreeMap<String, syntax::Forms>,
    load: &mut impl FnMut(&str) -> Result<String, String>,
) -> Result<(), Diagnostic> {
    if p.modules.contains_key(path) {
        return Ok(());
    }
    active.insert(path.into());
    let source = load(path).map_err(|e| bundle_error(path, e))?;
    p.sources.insert(path.into(), source);
    let mut parser = syntax::Parser::new(&p.sources[path])
        .map_err(|e| p.error(path, e.span, "compile", "syntax", e.message))?;
    parser.syntax_kernel = path == "std/syntax/fragments.rl";
    parser.trusted_library = path.starts_with("std/");
    let mut imports = parser
        .imports()
        .map_err(|e| p.error(path, e.span, "compile", "syntax", e.message))?;
    let mut forms = if path.starts_with("std/") {
        syntax::Forms::default()
    } else {
        syntax_exports
            .get(PRELUDE_PATH)
            .cloned()
            .unwrap_or_default()
    };
    let mut explicit_forms = BTreeSet::new();
    let mut explicit_fragments = BTreeSet::new();
    let mut published = syntax::Forms::default();
    for import in &mut imports {
        let next = resolve(path, &import.kind.path)
            .map_err(|e| p.error(path, import.span, "compile", "module", e))?;
        if runtime_module(&next) && !path.starts_with("std/") {
            return Err(p.error(
                path,
                import.span,
                "compile",
                "module",
                "intrinsic bindings are private to the standard library",
            ));
        }
        if path.starts_with("std/") && !next.starts_with("std/") {
            return Err(p.error(
                path,
                import.span,
                "compile",
                "module",
                "library modules may import only library sources",
            ));
        }
        if active.contains(&next) {
            return Err(p.error(
                path,
                import.span,
                "compile",
                "module",
                format!("import cycle through {next}"),
            ));
        }
        parse_module(p, &next, active, syntax_exports, load).map_err(|err| {
            if err.code == "module" && !p.sources.contains_key(&next) {
                p.error(path, import.span, "compile", "module", err.message)
            } else {
                err
            }
        })?;
        import.kind.path = next.clone();
        for name in &import.kind.names {
            let origin = &syntax_exports[&next];
            let form = origin.rules.get(name);
            let fragment = origin.fragments.get(name);
            if (form.is_some() && !explicit_forms.insert(name.clone()))
                || (fragment.is_some() && !explicit_fragments.insert(name.clone()))
            {
                return Err(p.error(
                    path,
                    import.span,
                    "compile",
                    "module",
                    format!("duplicate syntax import {name}"),
                ));
            }
            if let Some(form) = form {
                forms.rules.insert(name.clone(), form.clone());
                if import.kind.exported {
                    published.rules.insert(name.clone(), form.clone());
                }
            }
            if let Some(&fragment) = fragment {
                forms.fragments.insert(name.clone(), fragment);
                if import.kind.exported {
                    published.fragments.insert(name.clone(), fragment);
                }
            }
        }
    }
    let (mut module, published) = parser
        .module(imports, forms, published)
        .map_err(|e| p.error(path, e.span, "compile", "syntax", e.message))?;
    syntax_exports.insert(path.into(), published);
    overloads::qualify_methods(&mut module, path)
        .map_err(|(site, msg)| p.error(path, site, "compile", "type", msg))?;
    if path.starts_with("std/") {
        overloads::normalize(&mut module)
            .map_err(|(site, msg)| p.error(path, site, "compile", "type", msg))?;
    }
    active.remove(path);
    p.modules.insert(path.into(), module);
    p.order.push(path.into());
    Ok(())
}

/// Parse only the shipped library's reachable modules. The standalone parser
/// and source-bundle compiler share resolution, imports, and syntax visibility.
pub(crate) fn shipped_syntax() -> Result<syntax::Forms, Diagnostic> {
    let mut files = standard_library();
    let mut program = empty_program(PRELUDE_PATH.into());
    let mut forms = BTreeMap::new();
    parse_module(
        &mut program,
        PRELUDE_PATH,
        &mut BTreeSet::new(),
        &mut forms,
        &mut |path| {
            files
                .remove(path)
                .ok_or_else(|| format!("missing standard module {path}"))
        },
    )?;
    Ok(forms.remove(PRELUDE_PATH).unwrap_or_default())
}
