//! Golden files for the example projects: what the calculation sees must not change by accident.
//!
//! Per example, `tests/golden/` holds the netlist of the nominal case and of every scenario
//! (compared as text) and a `.values` file with the computed formula values and the `.op` results
//! (numbers compared with a small relative tolerance, accounting for the difference of large
//! powers when comparing losses). The `.op` part needs ngspice and is skipped without it.
//!
//! After an intended change: `UPDATE_GOLDEN=1 cargo test -p voltaris-project --test golden`, then
//! review the diff of `tests/golden/`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use voltaris_engine::{netlist_text, run_op, Ngspice, OpResult};
use voltaris_model::{resolve, Project, Uuid};

const EXAMPLES: [&str; 2] = ["rover", "multichannel"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn updating() -> bool {
    std::env::var_os("UPDATE_GOLDEN").is_some()
}

/// Compares `actual` with the golden file `name` (or rewrites it when updating).
fn check_text(name: &str, actual: &str) {
    let path = golden_dir().join(name);
    if updating() {
        fs::create_dir_all(golden_dir()).unwrap();
        fs::write(&path, actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing {}; run with UPDATE_GOLDEN=1", path.display()));
    assert!(
        expected == actual,
        "{name} differs from the golden file; if intended, run with UPDATE_GOLDEN=1\n\
         --- expected\n{expected}\n--- actual\n{actual}"
    );
}

fn parse_values(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|l| l.split_once(" = "))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn same(expected: &str, actual: &str, absolute_tolerance: f64) -> bool {
    match (expected.parse::<f64>(), actual.parse::<f64>()) {
        // ngspice runs with reltol=1e-6; another build may land a little off that.
        (Ok(e), Ok(a)) => (e - a).abs() <= 1e-9 + absolute_tolerance + 1e-5 * e.abs().max(a.abs()),
        _ => expected == actual,
    }
}

/// A small loss is the difference of two much larger powers. Their relative solver tolerance
/// becomes an absolute tolerance on the loss; the individual powers are still checked separately.
fn loss_tolerance(key: &str, values: &BTreeMap<String, String>) -> f64 {
    let Some(block) = key.strip_suffix(".p_loss").filter(|k| k.starts_with("op[")) else {
        return 0.0;
    };
    let (input, output) = if block.ends_with(" summary") {
        ("p_sources", "p_loads")
    } else {
        ("p_in", "p_out")
    };
    let power = |field: &str| values.get(&format!("{block}.{field}"))?.parse::<f64>().ok();
    match (power(input), power(output)) {
        (Some(input), Some(output)) => 1e-6 * (input.abs() + output.abs()),
        _ => 0.0,
    }
}

#[test]
fn small_power_losses_allow_the_solver_tolerance_of_both_port_powers() {
    let key = "op[Full load, TX] 5 V diode A.p_loss";
    let expected = parse_values(
        "op[Full load, TX] 5 V diode A.p_in = 5.797877546e0\n\
         op[Full load, TX] 5 V diode A.p_out = 5.727048966e0\n\
         op[Full load, TX] 5 V diode A.p_loss = 7.082858029e-2\n",
    );
    let loss = &expected[key];
    let tolerance = loss_tolerance(key, &expected);
    // The value from the Ubuntu CI runner differs by about 3.4 µW.
    assert!(same(loss, "7.083201078e-2", tolerance));
    assert!(!same(loss, "7.092858029e-2", tolerance));
    assert_eq!(
        loss_tolerance("op[Full load, TX] 5 V diode A.p_in", &expected),
        0.0
    );
    assert!(!same(loss, "7.083201078e-2", 0.0));
}

/// Compares `key = value` lines; numbers within tolerance, everything else exactly.
fn check_values(name: &str, actual: &str) {
    let path = golden_dir().join(name);
    if updating() {
        fs::create_dir_all(golden_dir()).unwrap();
        fs::write(&path, actual).unwrap();
        return;
    }
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing {}; run with UPDATE_GOLDEN=1", path.display()));
    let (expected, actual) = (parse_values(&text), parse_values(actual));
    let mut problems = Vec::new();
    for (k, e) in &expected {
        match actual.get(k) {
            Some(a) if same(e, a, loss_tolerance(k, &expected)) => {}
            Some(a) => problems.push(format!("{k}: expected {e}, got {a}")),
            None => problems.push(format!("{k}: missing")),
        }
    }
    for k in actual.keys().filter(|k| !expected.contains_key(*k)) {
        problems.push(format!("{k}: new"));
    }
    assert!(
        problems.is_empty(),
        "{name} differs from the golden file; if intended, run with UPDATE_GOLDEN=1\n{}",
        problems.join("\n")
    );
}

/// Block names are unique in the examples and read better than ids.
fn names(p: &Project) -> BTreeMap<Uuid, String> {
    let names: BTreeMap<Uuid, String> = p.blocks.iter().map(|b| (b.id, b.name.clone())).collect();
    let mut seen = std::collections::BTreeSet::new();
    assert!(
        names.values().all(|n| seen.insert(n)),
        "block names are unique"
    );
    names
}

/// `Full load, TX` → `full-load-tx`.
fn slug(name: &str) -> String {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn num(v: f64) -> String {
    format!("{v:.9e}")
}

fn write_op(out: &mut String, case: &str, r: &OpResult, names: &BTreeMap<Uuid, String>) {
    for (id, b) in &r.blocks {
        let fields = [
            ("v_in", b.v_in),
            ("v_out", b.v_out),
            ("i_in", b.i_in),
            ("i_out", b.i_out),
            ("p_in", b.p_in),
            ("p_out", b.p_out),
            ("p_loss", b.p_loss),
            ("eta", b.eta),
        ];
        for (field, v) in fields {
            let v = v.map_or_else(|| "none".to_owned(), num);
            writeln!(out, "op[{case}] {}.{field} = {v}", names[id]).unwrap();
        }
    }
    let s = &r.summary;
    writeln!(out, "op[{case}] summary.p_sources = {}", num(s.p_sources)).unwrap();
    writeln!(out, "op[{case}] summary.p_loads = {}", num(s.p_loads)).unwrap();
    writeln!(out, "op[{case}] summary.p_loss = {}", num(s.p_loss)).unwrap();
    let eta = s.eta.map_or_else(|| "none".to_owned(), num);
    writeln!(out, "op[{case}] summary.eta = {eta}").unwrap();
    let mut codes: Vec<String> = r
        .diagnostics
        .iter()
        .map(|d| {
            let block = d.block.map_or("-", |id| names[&id].as_str());
            format!("{:?}:{:?}@{block}", d.severity, d.code)
        })
        .collect();
    codes.sort();
    writeln!(out, "op[{case}] diagnostics = [{}]", codes.join(", ")).unwrap();
}

#[test]
fn examples_match_their_golden_files() {
    let simulate = Ngspice::locate().is_some();
    if !simulate {
        eprintln!("ngspice not found: the .op part of the golden files is not checked");
    }
    for example in EXAMPLES {
        let path = root().join(format!("examples/{example}.voltaris"));
        let text = fs::read_to_string(&path).unwrap();
        let project = voltaris_project::from_str(&text)
            .expect("the example opens")
            .project;

        // Saving what was opened loses nothing.
        let saved = voltaris_project::to_string(&project, &[]).unwrap();
        let reopened = voltaris_project::from_str(&saved).unwrap().project;
        assert_eq!(
            reopened, project,
            "{example}: save and reopen give the same project"
        );

        let names = names(&project);
        let mut cases = vec![("nominal".to_owned(), project.clone())];
        for s in &project.scenarios {
            cases.push((s.name.clone(), project.with_scenario(s)));
        }

        let mut values = String::new();
        let resolved = resolve(&project).expect("the example's formulas resolve");
        let resolved_values = voltaris_model::resolve_values(&project).unwrap();
        assert_eq!(
            resolved_values.parameters, resolved.values,
            "{example}: the values alone match the full resolution"
        );
        assert_eq!(
            resolved_values.variables, resolved.variables,
            "{example}: the variable values alone match the full resolution"
        );
        for (id, params) in &resolved.values {
            for (key, v) in params {
                writeln!(values, "formula {}.{key} = {}", names[id], num(*v)).unwrap();
            }
        }
        for (case, p) in &cases {
            let file = format!("{example}.{}.cir", slug(case));
            check_text(&file, &netlist_text(p).expect("the netlist builds"));
            if simulate || updating() {
                write_op(&mut values, case, &run_op(p), &names);
            }
        }
        if simulate {
            check_values(&format!("{example}.values"), &values);
        } else if updating() {
            panic!("ngspice is needed to update the golden files");
        }
    }
}
