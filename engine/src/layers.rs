//! Check the dependency graph the compiler actually loaded, including syntax imports.
use crate::{compile_bundle, eval, standard_library, Files, Program, PRELUDE_PATH};
use serde_json::json;

fn stock() -> (Files, Program) {
    let library = standard_library();
    // Checked images discard source imports. Inspect the resolved syntax tree first.
    let mut program = crate::empty_program(PRELUDE_PATH.into());
    crate::parse_module(
        &mut program,
        PRELUDE_PATH,
        &mut Default::default(),
        &mut Default::default(),
        &mut |path| {
            library
                .get(path)
                .cloned()
                .ok_or_else(|| format!("missing {path}"))
        },
    )
    .unwrap();
    (library, program)
}

#[test]
fn prelude_only_reexports_and_dependencies_point_down() {
    let (library, program) = stock();
    let prelude = &program.modules[PRELUDE_PATH];
    assert!(prelude.body.is_empty());
    assert!(prelude.imports.iter().all(|imp| imp.kind.exported));
    // Syntax declarations disappear during expansion. No declarations may follow the imports.
    let end = prelude.imports.last().unwrap().span[1];
    assert!(library[PRELUDE_PATH][end..].lines().all(|line| {
        let line = line.trim();
        line.is_empty() || line.starts_with("//")
    }));
    for path in library.keys().filter(|p| p.as_str() != PRELUDE_PATH) {
        let module = program
            .modules
            .get(path)
            .unwrap_or_else(|| panic!("unreachable module {path}"));
        let allowed: &[&str] = match path.split('/').nth(1).unwrap() {
            "core" => &["core"],
            "ordering" => &["core", "ordering"],
            "patterns" => &["core", "patterns"],
            "text" => &["core", "text"],
            "collections" => &["core", "ordering", "collections"],
            "grid" => &["core", "text", "grid"],
            "graph" => &["core", "ordering", "collections", "graph"],
            _ => panic!("declare dependencies for {path}"),
        };
        for import in &module.imports {
            let next = &import.kind.path;
            assert!(
                allowed.contains(&next.split('/').nth(1).unwrap()),
                "{path} imports {next}"
            );
        }
    }
}

fn core_only(library: &Files) -> Files {
    library
        .iter()
        .filter(|(p, _)| p.starts_with("std/core/"))
        .map(|(p, s)| (p.clone(), s.clone()))
        .collect()
}

#[test]
fn core_bootstraps_without_any_higher_layer() {
    let (library, program) = stock();
    let mut core = core_only(&library);
    let exports = program.modules[PRELUDE_PATH]
        .imports
        .iter()
        .filter(|imp| imp.kind.path.starts_with("std/core/"))
        .map(|imp| {
            format!(
                "export import {{ {} }} from \"{}\"",
                imp.kind.names.join(", "),
                imp.kind.path
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    core.insert(PRELUDE_PATH.into(), exports);
    let files = Files::from([(
        "main.rl".into(),
        r#"
        var xs = [1]
        let value = "41".parse { int }
        xs.push(value)
        var counts = map()
        counts[0] = xs[1] + 1
        part 1 = counts.lookup(0)!
        part 2 = (0..3).len()
    "#
        .into(),
    )]);
    let program = compile_bundle("main.rl", &files, &core).unwrap();
    let out = eval::run(&program, &Files::new()).unwrap();
    assert_eq!(out["parts"][0]["value"], json!({"Int":"42"}));
    assert_eq!(out["parts"][1]["value"], json!({"Int":"3"}));
}

#[test]
fn every_higher_module_runs_unchanged_as_project_source() {
    let library = standard_library();
    let mut core = core_only(&library);
    // An empty implicit prelude prevents an accidental dependency on ambient names.
    core.insert(PRELUDE_PATH.into(), String::new());
    let mut files: Files = library
        .iter()
        .filter(|(p, _)| !p.starts_with("std/core/"))
        .map(|(p, source)| (p.replacen("std/", "lib/", 1), source.clone()))
        .collect();
    files.insert("main.rl".into(), r#"
        import { parse, lines, sep, grid, width, sort, trim, set, len, sum, digraph, neighbors, bfs, distance_to, unwrap, dijkstra, edge, best_cost } from "./lib/prelude.rl"
        let rows = "1,2\n3,4".parse { lines { sep(",") { int } } }
        let g = digraph { 1 -> 2; 2 -> 3; }
        let paths = bfs(1, g.neighbors)
        let route = dijkstra(0, { n => [edge(n + 1, cost: 2)] }, goal: { n => n == 2 })
        part 1 = (rows.grid().width(), sum(rows[1]), paths.distance_to(3)!, route.best_cost())
        part 2 = ([3,1,2].sort()[0], " x ".trim(), set([1,2,2]).len())
    "#.into());
    let program = compile_bundle("main.rl", &files, &core).unwrap();
    for path in files.keys() {
        assert!(
            program.modules.contains_key(path),
            "project never loaded {path}"
        );
    }
    let out = eval::run(&program, &Files::new()).unwrap();
    assert_eq!(
        out["parts"][0]["value"],
        json!({"Tuple":[{"Int":"2"},{"Int":"7"},{"Int":"2"},{"Int":"4"}]})
    );
    assert_eq!(
        out["parts"][1]["value"],
        json!({"Tuple":[{"Int":"1"},{"Text":"x"},{"Int":"2"}]})
    );
}

#[test]
fn heap_operations_share_priority_order_and_snapshot_semantics() {
    let files = Files::from([(
        "main.rl".into(),
        r#"
        import { heap_push, heap_pop, heap_replace, heap_sort } from "std/ordering/heap.rl"
        let earlier = { (a, b) => a < b }
        var heap = []
        for x in [4, 2, 1, 1, 5, 3] { heap.heap_push(x, earlier) }
        let snapshot = heap
        let first = heap.heap_pop(earlier)
        heap.heap_replace(7, earlier)
        heap.heap_sort(earlier)
        part 1 = (first, snapshot[0], snapshot.len(), heap)
    "#
        .into(),
    )]);
    let program = compile_bundle("main.rl", &files, &standard_library()).unwrap();
    let out = eval::run(&program, &Files::new()).unwrap();
    assert_eq!(
        out["parts"][0]["value"],
        json!({"Tuple":[{"Int":"1"},{"Int":"1"},{"Int":"6"},{"List":[{"Int":"7"},{"Int":"5"},{"Int":"4"},{"Int":"3"},{"Int":"2"}]}]})
    );
}
