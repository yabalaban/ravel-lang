use ravel_engine::{compile_bundle, eval::run, Diagnostic, Files, PRELUDE_PATH};
use serde_json::{json, Value};

fn execute(source: &str) -> Result<Vec<Value>, Diagnostic> {
    let sources = Files::from([("main.rl".into(), source.into())]);
    let library = Files::from([(
        PRELUDE_PATH.into(),
        include_str!("../../std/prelude.rl").into(),
    )]);
    let program = compile_bundle("main.rl", &sources, &library)?;
    let output = run(&program, &Files::new())?;
    Ok(output["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["value"].clone())
        .collect())
}

fn int(i: i64) -> Value {
    json!({"Int": i.to_string()})
}

#[test]
fn bfs_preserves_neighbor_order_and_handles_isolated_vertices() {
    let parts = execute(
        r#"
let network = graph { 1 -- 3; 1 -- 2; 3 -- 4; 2 -- 4; 1 -- 3; 8; }
let walked = bfs(1, network.neighbors)
part 1 = walked.path_to(4)!
part 2 = walked.distance_to(4)!
part 3 = walked.distance_to(8) == None
part 4 = network.neighbors(8)
part 5 = walked.path_to(1)!
"#,
    )
    .unwrap();
    assert_eq!(
        parts,
        vec![
            json!({"List":[int(1),int(3),int(4)]}),
            int(2),
            json!({"Bool":true}),
            json!({"List":[]}),
            json!({"List":[int(1)]})
        ]
    );
}

#[test]
fn weighted_search_keeps_all_tied_goals_and_predecessors() {
    let parts = execute(
        r#"
let moves = match {
    0 => [edge(1,cost:2), edge(2,cost:1), edge(5,cost:2), edge(6,cost:20)];
    1 => [edge(3,cost:2), edge(4,cost:2)];
    2 => [edge(3,cost:3), edge(6,cost:1)];
    5 => [edge(4,cost:2)];
    _ => [];
}
let result = dijkstra(0, moves, goal: x => x == 3 or x == 4)
part 1 = result.cost
part 2 = result.states_on_any_best_path() == set([0,1,2,3,4,5])
"#,
    )
    .unwrap();
    assert_eq!(parts, vec![int(4), json!({"Bool":true})]);
}

#[test]
fn collection_order_and_shapes() {
    let parts = execute(
        r#"
let values = [2, 2, 3, 1]
let rows = [[1,2],[3,4]].grid()
part 1 = values.windows(2).map(sum)
part 2 = values.zip([4]).len()
part 3 = values.count_distinct_by(x => x)
part 4 = rows.only_position(4)
part 5 = rows.contains_pos((-1,0))
part 6 = values.filter(x => x > 1).min()
part 7 = (0..1000000000000000000000).zip([7,8]).len()
part 8 = (3..6).adjacent_pairs().len()
"#,
    )
    .unwrap();
    assert_eq!(
        parts,
        vec![
            json!({"List":[int(4),int(5),int(4)]}),
            int(1),
            int(3),
            json!({"Tuple":[int(1),int(1)]}),
            json!({"Bool":false}),
            int(2),
            int(2),
            int(2)
        ]
    );
}

#[test]
fn search_and_grid_requirements_fail_with_diagnostics() {
    for (source, code) in [
        (
            "part 1 = dijkstra(0, x => [edge(x+1,cost:0)], goal: x => x == 1).cost",
            "requirement",
        ),
        (
            "part 1 = dijkstra(0, x => [edge(x,cost:1)], goal: x => x == 1).cost",
            "requirement",
        ),
        ("part 1 = [[1], [1,2]].grid()", "requirement"),
        ("part 1 = [1,2].windows(0)", "requirement"),
        (
            "let g = digraph { 1 -> 2; }\npart 1 = g.neighbors(0)",
            "key",
        ),
    ] {
        let err = execute(source).unwrap_err();
        assert_eq!((err.phase, err.code), ("run", code), "{source}: {err:?}");
    }
}
