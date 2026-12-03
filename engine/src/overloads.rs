//! Standard-library extensions may omit canonical parameters by defining
//! additional source bodies. Selectors are internal method names; '/' cannot
//! appear in a Ravel identifier.
use crate::ast::{Arg, ArgumentKind, Module, Param, Range, Ty, TypeDef, P, S, T};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn selector(name: &str, labels: &[&str]) -> String {
    let labels = labels.join(",");
    if let Some((base, owner)) = name.split_once('#') {
        owned_name(&format!("{base}/{labels}"), owner)
    } else {
        format!("{name}/{labels}")
    }
}

pub(crate) fn call_selector(name: &str, arity: usize, args: &[Arg]) -> Option<String> {
    if args
        .iter()
        .any(|(kind, _)| matches!(kind, ArgumentKind::Unpack))
    {
        return None;
    }
    reduced_selector(name, arity, args.iter().map(|(kind, _)| kind.label()))
}

pub(crate) fn reduced_selector<'a>(
    name: &str,
    arity: usize,
    labels: impl ExactSizeIterator<Item = Option<&'a str>>,
) -> Option<String> {
    if labels.len() >= arity {
        return None;
    }
    let selected = labels.map(|label| label.unwrap_or("_")).collect::<Vec<_>>();
    Some(selector(name, &selected))
}

pub(crate) fn member_of(method: &str, name: &str) -> bool {
    if method == name {
        return true;
    }
    // Standard modules may re-export extension families by their source
    // spelling. Project-owned methods still travel only with their type.
    let method = match method.split_once('#') {
        Some((base, owner)) if owner.starts_with("std/") => base,
        _ => method,
    };
    method == name
        || method
            .strip_prefix(name)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

// An identifier cannot contain '#'. Keep the owner suffix intact even when its
// module path contains a directory or punctuation.
pub(crate) fn owned_name(name: &str, owner: &str) -> String {
    format!("{name}#{owner}")
}

pub(crate) fn belongs_to(method: &str, owner: &str) -> bool {
    method.split_once('#').is_some_and(|(_, id)| id == owner)
}

pub(crate) fn qualify_methods(module: &mut Module, path: &str) -> Result<(), (Range, String)> {
    let mut owners = BTreeSet::new();
    for stmt in &module.body {
        let decl = &stmt.unexported().kind;
        // A transparent alias shares its target's identity. Only nominal declarations own methods.
        if let S::Type(name, _, def) = decl {
            if !matches!(def, TypeDef::Alias(_)) {
                owners.insert(name.clone());
            }
        }
    }
    for stmt in &mut module.body {
        let decl = if let S::Export(inner) = &mut stmt.kind {
            inner.as_mut()
        } else {
            stmt
        };
        if let S::Fn {
            extension: true,
            name,
            params,
            ..
        } = &mut decl.kind
        {
            let owner = params
                .first()
                .and_then(|p| p.annotation.as_ref())
                .and_then(|ty| {
                    if let T::Named(owner, _) = &ty.kind {
                        owners.get(owner)
                    } else {
                        None
                    }
                });
            let Some(owner) = owner else {
                if path.starts_with("std/") {
                    continue;
                }
                return Err((
                    decl.span,
                    "a project method requires a receiver type declared in this module".into(),
                ));
            };
            *name = owned_name(name, &format!("{path}::{owner}"));
        }
    }
    Ok(())
}

fn label(param: &Param) -> Option<&str> {
    if let P::Name(n) = &param.pattern.kind {
        Some(n.as_str())
    } else {
        None
    }
}

// Source positions and record field order are not part of a type annotation.
fn same_type(a: &Ty, b: &Ty) -> bool {
    fn same_list(a: &[Ty], b: &[Ty]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_type(a, b))
    }
    match (&a.kind, &b.kind) {
        (T::Named(an, ap), T::Named(bn, bp)) => an == bn && same_list(ap, bp),
        (T::Tuple(a), T::Tuple(b)) => same_list(a, b),
        (T::Fn(a, ar), T::Fn(b, br)) => same_list(a, b) && same_type(ar, br),
        (T::Record(a), T::Record(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, x)| b.iter().any(|(n, y)| n == k && same_type(x, y)))
        }
        _ => false,
    }
}

struct Family {
    params: Vec<Param>,
    exported: bool,
    variants: BTreeSet<String>,
}

pub(crate) fn normalize(module: &mut Module) -> Result<(), (Range, String)> {
    let mut families = BTreeMap::<String, Family>::new();
    for stmt in &mut module.body {
        let (stmt, exported) = match &mut stmt.kind {
            S::Export(inner) => (inner.as_mut(), true),
            _ => (stmt, false),
        };
        let S::Fn {
            name,
            params,
            extension: true,
            ..
        } = &mut stmt.kind
        else {
            continue;
        };
        let Some(family) = families.get_mut(name) else {
            families.insert(
                name.clone(),
                Family {
                    params: params.clone(),
                    exported,
                    variants: BTreeSet::new(),
                },
            );
            continue;
        };
        let error = |message: &str| (stmt.span, format!("extension {name}: {message}"));
        if family.exported != exported {
            return Err(error("all overloads must have the same export visibility"));
        }
        let (Some((receiver, short)), Some((canonical, full))) =
            (params.split_first(), family.params.split_first())
        else {
            return Err(error("overloads require a named receiver"));
        };
        if label(receiver).is_none()
            || receiver.mutable != canonical.mutable
            || label(receiver) != label(canonical)
            || !match (&receiver.annotation, &canonical.annotation) {
                (None, None) => true,
                (Some(a), Some(b)) => same_type(a, b),
                _ => false,
            }
        {
            return Err(error(
                "overloads must use the same receiver name, mutability and type annotation",
            ));
        }
        if short.len() >= full.len() {
            return Err(error(
                "an overload must omit at least one canonical parameter",
            ));
        }
        let mut remaining = full.iter();
        let mut names = Vec::new();
        for param in short {
            let n = label(param).ok_or_else(|| error("overload parameters must be names"))?;
            if !remaining.any(|canonical| {
                canonical.label == param.label
                    && (param.label.is_some() || label(canonical) == Some(n))
            }) {
                return Err(error(
                    "overload parameters must be an ordered subset of the first declaration",
                ));
            }
            names.push(param.label.as_deref().unwrap_or("_"));
        }
        let internal = selector(name, &names);
        if !family.variants.insert(internal.clone()) {
            return Err(error("duplicate overload parameter list"));
        }
        *name = internal;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile_bundle, eval, syntax, Files, PRELUDE_PATH};
    use serde_json::json;

    #[test]
    fn declarations_keep_full_name_and_lower_strict_subsets() {
        let mut module = syntax::parse(
            r#"
export extension fn demo(self: List<Int>, key, first:Int) { 0 }
export extension fn demo(self: List<Int>, key) { 1 }
export extension fn demo(self: List<Int>, first:Int) { 2 }
export extension fn demo(self: List<Int>) { 3 }
"#,
        )
        .unwrap();
        normalize(&mut module).unwrap();
        let names: Vec<_> = module
            .body
            .iter()
            .map(|s| match &s.kind {
                S::Export(i) => match &i.kind {
                    S::Fn { name, .. } => name.as_str(),
                    _ => unreachable!(),
                },
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(names, ["demo", "demo/key", "demo/first", "demo/"]);
    }

    #[test]
    fn invalid_declarations_report_the_later_source_span() {
        for next in [
            "extension fn f(self: Int, a) { self }",
            "export extension fn f(other: Int, a) { other }",
            "export extension fn f(var self: Int, a) { self }",
            "export extension fn f(self: Text, a) { self }",
            "export extension fn f(self: Int, b, a) { self }",
            "export extension fn f(self: Int, other) { self }",
            "export extension fn f(self: Int, a, b, c) { self }",
            "export extension fn f(self: Int, (a,b)) { self }",
            "export extension fn f(self: Int, a) { self }\nexport extension fn f(self: Int, a) { self }",
        ]{
            let source=format!("export extension fn f(self: Int, a, b, c) {{ self }}\n{next}");
            let mut module=syntax::parse(&source).unwrap();
            let (range,_)=normalize(&mut module).unwrap_err();
            assert_eq!(range[0],source.rfind("extension").unwrap(),"{next}");
        }
    }

    fn apply(arity: usize, actual: &[Option<&str>]) -> Option<String> {
        let args = actual
            .iter()
            .map(|arg| {
                (
                    arg.map_or(ArgumentKind::Positional, |label| {
                        ArgumentKind::Named(label.into())
                    }),
                    crate::ast::Node::new(0, 1, crate::ast::E::Lit(crate::ast::Lit::Unit)),
                )
            })
            .collect::<Vec<_>>();
        call_selector("f", arity, &args)
    }
    #[test]
    fn shortened_calls_select_positionals_and_explicit_named_slots() {
        assert_eq!(apply(3, &[]), Some("f/".into()));
        assert_eq!(apply(3, &[None, Some("c")]), Some("f/_,c".into()));
        assert_eq!(apply(3, &[Some("c")]), Some("f/c".into()));
        assert_eq!(apply(3, &[Some("d")]), Some("f/d".into()));
        assert_eq!(apply(3, &[None, None, None]), None);
        assert_eq!(apply(2, &[None]), Some("f/_".into()));
    }

    #[test]
    fn explicit_import_whole_family_supports_calls_and_detects_duplicates() {
        let library = Files::from([
            (PRELUDE_PATH.into(), String::new()),
            (
                "std/tools.rl".into(),
                r#"
export extension fn tag(self:Int, a:Int, b:Int){self+a+b}
export extension fn tag(self:Int, a:Int){self+a}
export extension fn tag(self:Int, b:Int){self-b}
export extension fn tag(self:Int){self}
"#
                .into(),
            ),
        ]);
        let source = r#"import {tag} from "std/tools.rl"
part 1 = (10.tag(a:2,b:3),10.tag(a:2),10.tag(b:2),10.tag())"#;
        let project = Files::from([("main.rl".into(), source.into())]);
        let program = compile_bundle("main.rl", &project, &library).unwrap();
        let out = eval::run(&program, &Files::new()).unwrap();
        assert_eq!(
            out["parts"][0]["value"],
            json!({"Tuple":[{"Int":"15"},{"Int":"12"},{"Int":"8"},{"Int":"10"}]})
        );
        let duplicate = Files::from([(
            "main.rl".into(),
            r#"import { tag, tag } from "std/tools.rl""#.into(),
        )]);
        let error = compile_bundle("main.rl", &duplicate, &library).unwrap_err();
        assert_eq!(error.code, "module");
        assert!(error.message.contains("duplicate"));
    }

    #[test]
    fn exporting_one_namespace_keeps_other_namespaces_private() {
        // The prelude exports both meanings. Importing just one from tools must
        // preserve the unrelated prelude binding with the same spelling.
        let library = Files::from([
            (
                PRELUDE_PATH.into(),
                r#"
export extension fn left(self:Int, add:Int){self+add}
export extension fn left(self:Int){self}
export fn right() {11}
"#
                .into(),
            ),
            (
                "std/tools.rl".into(),
                r#"
extension fn left(self:Int, add:Int){0}
extension fn left(self:Int){0}
export fn left(){5}
fn right(){0}
export extension fn right(self:Int){self+1}
"#
                .into(),
            ),
        ]);
        let source = r#"import {left,right} from "std/tools.rl"
let bound = 20.left
part 1 = (left(),right(),20.left(),bound(2),20.right())"#;
        let projects = Files::from([("main.rl".into(), source.into())]);
        let p = compile_bundle("main.rl", &projects, &library).unwrap();
        let result = eval::run(&p, &Files::new()).unwrap();
        assert_eq!(
            result["parts"][0]["value"],
            json!({"Tuple":[{"Int":"5"},{"Int":"11"},{"Int":"20"},{"Int":"22"},{"Int":"21"}]})
        );

        // A bare method value captures the canonical function and its receiver.
        let bad = Files::from([(
            "main.rl".into(),
            "let bound = 20.left\npart 1 = bound()".into(),
        )]);
        assert_eq!(
            compile_bundle("main.rl", &bad, &library).unwrap_err().code,
            "type"
        );
    }

    #[test]
    fn an_explicit_import_shadows_the_entire_prelude_family() {
        let library=Files::from([
            (PRELUDE_PATH.into(),"export extension fn pick(self:Int, extra:Int){self+extra}\nexport extension fn pick(self:Int){self}".into()),
            ("std/replacement.rl".into(),"export extension fn pick(self:Int, extra:Int){self-extra}".into())
        ]);
        let entry = |expr: &str| {
            Files::from([(
                "main.rl".into(),
                format!("import {{pick}} from \"std/replacement.rl\"\npart 1 = {expr}"),
            )])
        };
        let p = compile_bundle("main.rl", &entry("10.pick(extra:2)"), &library).unwrap();
        assert_eq!(
            eval::run(&p, &Files::new()).unwrap()["parts"][0]["value"],
            json!({"Int":"8"})
        );
        assert_eq!(
            compile_bundle("main.rl", &entry("10.pick()"), &library)
                .unwrap_err()
                .code,
            "type"
        );
    }

    #[test]
    fn project_method_requires_a_local_nominal_receiver() {
        let src = "extension fn f(self, a) {a}\nextension fn f(self) {self}";
        let error = compile_bundle(
            "main.rl",
            &Files::from([("main.rl".into(), src.into())]),
            &Files::from([(PRELUDE_PATH.into(), String::new())]),
        )
        .unwrap_err();
        assert_eq!(error.code, "type");
        assert_eq!(error.source.start, [1, 1]);
    }
}
