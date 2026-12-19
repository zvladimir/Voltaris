//! The core as the frontend uses it, without a window: opening the example, calculating,
//! undo and the calculation cache, updates as patches, and the errors it reports.

use std::path::{Path, PathBuf};

use voltaris_core::{Core, DocState, DocUpdate, ErrorCode, OutOfStep, Result};
use voltaris_jobs::{Config, Manager, WorkerSpec};
use voltaris_model::{Block, Op, Pos, Project, Uuid, Variable};

/// No test here starts a sweep, so the worker program is never run.
fn core() -> Core {
    Core::new(Manager::new(Config::new(WorkerSpec::new("unused")), |_| {}))
}

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rover.voltaris")
}

fn block<'a>(p: &'a Project, name: &str) -> &'a Block {
    p.blocks.iter().find(|b| b.name == name).unwrap()
}

/// What the frontend holds: the state, kept up to date with the updates the core sends.
struct Client {
    core: Core,
    doc: DocState,
}

impl Client {
    fn open() -> Self {
        let core = core();
        let DocUpdate::Full(doc) = core.open_project(example()).unwrap().0 else {
            panic!("opening a project sends the whole state");
        };
        Self { core, doc }
    }

    /// Applies the answer of a command and returns the state.
    fn take(&mut self, update: Result<DocUpdate>) -> &DocState {
        self.doc
            .apply(update.unwrap())
            .expect("every update follows the previous one");
        &self.doc
    }

    /// The state built from patches is the state the core has.
    fn check(&mut self) {
        let DocUpdate::Full(full) = self.core.state().unwrap() else {
            panic!("state() sends the whole state");
        };
        let mut mine = serde_json::to_value(&self.doc).unwrap();
        let theirs = serde_json::to_value(&full).unwrap();
        mine["seq"] = theirs["seq"].clone();
        assert_eq!(mine, theirs, "the patched state matches the core");
        self.doc = full;
    }
}

#[test]
fn the_rover_example_opens_and_calculates() {
    let mut c = Client::open();
    let p = &c.doc.project;
    assert_eq!((p.blocks.len(), p.wires.len()), (9, 8));
    assert!(p.variables.len() == 2 && p.profiles.len() == 2 && p.scenarios.len() == 3);
    assert!(p.charts.len() == 1 && p.tables.len() == 1 && p.texts.len() == 1);
    assert!(c.doc.result.is_none() && !c.doc.dirty);

    let update = c.core.calculate();
    let state = c.take(update);
    let r = state.result.as_ref().unwrap();
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    assert!(!state.result_stale);
    let p = &state.project;
    // The formulas took effect: the battery is `vbat`, the motors take `motor_power`.
    let bat = &r.blocks[&block(p, "Battery 4S").id];
    assert!(bat.v_out.unwrap() > 14.0 && bat.v_out.unwrap() < 14.8);
    let motors = &r.blocks[&block(p, "Motors").id];
    assert!((motors.p_in.unwrap() - 30.0).abs() < 0.01);
    let mcu = &r.blocks[&block(p, "MCU").id];
    assert!((mcu.v_in.unwrap() - 3.3).abs() < 0.05);
    assert!(r.summary.eta.unwrap() > 0.5);
    c.check();
}

#[test]
fn patches_carry_only_what_changed_and_rebuild_the_state() {
    let mut c = Client::open();
    let update = c.core.calculate();
    c.take(update);
    let motors = block(&c.doc.project, "Motors").id;
    let mcu = block(&c.doc.project, "MCU").id;

    // A move: one place on the canvas, nothing else of the project, no result, no formulas.
    let mut at = c.doc.project.layout[&mcu];
    at.x += 40.0;
    let DocUpdate::Patch(patch) = c.core.apply_op(Op::MoveBlock { id: mcu, pos: at }).unwrap()
    else {
        panic!("an edit sends a patch");
    };
    assert_eq!(patch.project.layout, vec![(mcu, at)]);
    assert!(patch.project.blocks.is_empty() && patch.project.wires.is_empty());
    assert!(patch.result.is_none() && patch.formulas.is_none());
    assert!(!patch.result_stale && patch.dirty);
    c.take(Ok(DocUpdate::Patch(patch)));

    // A parameter: that block only; the result goes stale.
    let update = c.core.apply_op(Op::SetParam {
        id: motors,
        key: "current".into(),
        value: 0.5,
    });
    let DocUpdate::Patch(patch) = update.unwrap() else {
        panic!("an edit sends a patch");
    };
    assert_eq!(patch.project.blocks.len(), 1);
    assert_eq!(patch.project.blocks[0].id, motors);
    assert!(patch.result_stale && patch.result.is_none());
    c.take(Ok(DocUpdate::Patch(patch)));
    c.check();

    // Undo, redo, a calculation, a variable and a scenario switch, each checked against the core.
    for step in 0..6 {
        let update = match step {
            0 => c.core.undo(),
            1 => c.core.redo(),
            2 => c.core.calculate(),
            3 => {
                let mut var = c.doc.project.variables[0].clone();
                var.value += 1.0;
                c.core.apply_op(Op::SetVariable {
                    name: var.name.clone(),
                    var: Some(var),
                })
            }
            4 => {
                let id = c.doc.project.scenarios[0].id;
                c.core.set_active_scenario(Some(id))
            }
            _ => c.core.calculate(),
        };
        c.take(update);
        c.check();
    }
}

#[test]
fn a_patch_that_does_not_follow_the_state_is_refused() {
    let mut c = Client::open();
    let id = c.doc.project.blocks[0].id;
    let first = c
        .core
        .apply_op(Op::MoveBlock {
            id,
            pos: Pos { x: 1.0, y: 1.0 },
        })
        .unwrap();
    let second = c
        .core
        .apply_op(Op::MoveBlock {
            id,
            pos: Pos { x: 2.0, y: 2.0 },
        })
        .unwrap();
    // The second update arrives first: the client cannot apply it and starts over.
    assert_eq!(c.doc.apply(second), Err(OutOfStep));
    c.take(c.core.state());
    // The first one, arriving late, is older than what the client now has.
    assert_eq!(c.doc.apply(first), Err(OutOfStep));
    assert_eq!(c.doc.project.layout[&id], Pos { x: 2.0, y: 2.0 });
}

#[test]
fn undo_brings_back_the_cached_result_instead_of_simulating_again() {
    let mut c = Client::open();
    let update = c.core.calculate();
    let first = c.take(update).result.clone().unwrap();
    let motors = block(&c.doc.project, "Motors").id;

    let update = c.core.apply_op(Op::SetParam {
        id: motors,
        key: "current".into(),
        value: 0.5,
    });
    assert!(
        c.take(update).result_stale,
        "a model edit makes the result stale"
    );
    let update = c.core.calculate();
    let changed = c.take(update).result.clone().unwrap();
    assert_ne!(changed.summary, first.summary);

    let update = c.core.undo();
    assert!(c.take(update).result_stale);
    let update = c.core.calculate();
    let again = c.take(update);
    // Same result to the last field, timing included: it came from the cache.
    assert_eq!(again.result.as_ref(), Some(&first));
    assert!(!again.result_stale);
}

#[test]
fn errors_come_as_codes_with_parameters() {
    let core = core();
    let ghost = Uuid::new_v4();
    let e = core.apply_op(Op::RemoveBlock { id: ghost }).unwrap_err();
    assert_eq!(e.code, ErrorCode::UnknownBlock);
    assert_eq!(e.params["id"], ghost.to_string());

    assert_eq!(core.undo().unwrap_err().code, ErrorCode::NothingToUndo);
    assert_eq!(
        core.save_project(None).unwrap_err().code,
        ErrorCode::NoFilePath
    );
    assert_eq!(
        core.set_active_scenario(Some(ghost)).unwrap_err().code,
        ErrorCode::NoSuchScenario
    );
    assert_eq!(core.run(ghost).unwrap_err().code, ErrorCode::NoSuchRun);
    let missing = core
        .open_project(PathBuf::from("/nonexistent/project.voltaris"))
        .unwrap_err();
    assert_eq!(missing.code, ErrorCode::FileIo);
    assert!(missing.params.contains_key("detail"));
}

#[test]
fn the_rover_scenarios_and_widgets_make_sense() {
    let c = Client::open();
    for row in c.core.compare_scenarios().unwrap() {
        assert!(
            !row.result.has_errors(),
            "{:?}: {:?}",
            row.scenario,
            row.result.diagnostics
        );
    }
    let p = &c.doc.project;
    // The widgets refer to blocks that exist.
    let ids: Vec<Uuid> = p.blocks.iter().map(|b| b.id).collect();
    assert!(p.tables[0].blocks.iter().all(|b| ids.contains(b)));
    // A timeline is possible: profiles are assigned to loads.
    assert_eq!(p.suggested_horizon(), Some(8.0));
    assert!(p.timeline(8.0, 1_500).unwrap().len() > 10);
}

#[test]
fn the_engine_is_chosen_by_the_user_and_results_remember_it() {
    use voltaris_engine::EngineKind;

    let mut c = Client::open();
    // Our own engine is the default and needs nothing outside the application.
    assert_eq!(c.core.engine().unwrap(), EngineKind::Voltaris);
    assert!(c
        .core
        .engines()
        .iter()
        .any(|e| e.kind == EngineKind::Voltaris && e.available));

    let update = c.core.calculate();
    let r = c.take(update).result.clone().unwrap();
    assert_eq!(r.engine, Some(EngineKind::Voltaris));
    assert!(!r.has_errors());

    // ngspice calculates the same model; the old result is not reused.
    let update = c.core.set_engine(EngineKind::Ngspice);
    assert!(c.take(update).result_stale);
    let update = c.core.calculate();
    let r = c.take(update).result.clone().unwrap();
    assert_eq!(r.engine, Some(EngineKind::Ngspice));
    if r.has_errors() {
        return; // no ngspice on this machine
    }

    // Back to our engine: its result comes from the cache.
    let update = c.core.set_engine(EngineKind::Voltaris);
    c.take(update);
    let update = c.core.calculate();
    let r = c.take(update).result.clone().unwrap();
    assert_eq!(r.engine, Some(EngineKind::Voltaris));
    assert!(!r.has_errors());
}

#[test]
fn the_engines_can_be_compared_on_the_open_project() {
    let c = Client::open();
    let comparison = c.core.compare_engines().unwrap();
    if comparison
        .ngspice_codes
        .contains(&voltaris_engine::DiagCode::NgspiceUnavailable)
    {
        return; // no ngspice on this machine
    }
    assert!(comparison.blocks > 0);
    assert!(
        comparison.differences.is_empty(),
        "{:?}",
        comparison.differences
    );
}

#[test]
fn renaming_a_block_updates_the_formulas_that_refer_to_it() {
    let core = core();
    core.open_project(example()).unwrap();
    let DocUpdate::Full(doc) = core.state().unwrap() else {
        panic!("the whole state");
    };
    let mcu = block(&doc.project, "MCU").id;
    let battery = block(&doc.project, "Battery 4S").id;
    core.apply_op(Op::SetFormula {
        id: battery,
        key: "resistance".into(),
        formula: Some("MCU.power / 10".into()),
    })
    .unwrap();
    core.apply_op(Op::Rename {
        id: mcu,
        name: "Brain 2".into(),
    })
    .unwrap();
    let s = core.snapshot().unwrap();
    let f = &block(&s.project, "Battery 4S").formulas["resistance"];
    assert!(f.contains("\"Brain 2\".power"), "{f}");
    assert!(s.formula_errors.is_empty(), "{:?}", s.formula_errors);
    // One undo brings back the name and the formula.
    core.undo().unwrap();
    let s = core.snapshot().unwrap();
    assert!(block(&s.project, "Battery 4S").formulas["resistance"].contains("MCU.power"));
    assert_eq!(s.project.block(mcu).unwrap().name, "MCU");
}

#[test]
fn insert_block_adds_names_and_wires_in_one_undo_step() {
    use voltaris_core::{BlockSource, InsertBlock};
    let core = core();
    core.new_project().unwrap();
    let spec = |source, name: &str, from| InsertBlock {
        source,
        name: Some(name.to_owned()),
        x: None,
        y: None,
        connect_from: from,
    };
    let battery = core
        .insert_block(spec(
            BlockSource::Component {
                id: "source.ideal".into(),
                version: None,
            },
            "Battery",
            None,
        ))
        .unwrap();
    let load = core
        .insert_block(spec(
            BlockSource::Kind(voltaris_model::BlockKind::Load),
            "Motor",
            Some(battery.id),
        ))
        .unwrap();
    assert!(load.wired);
    let doc = core.snapshot().unwrap();
    assert_eq!(doc.project.block(load.id).unwrap().name, "Motor");
    assert_eq!(doc.project.wires.len(), 1);
    let (a, b) = (
        doc.project.layout[&battery.id],
        doc.project.layout[&load.id],
    );
    assert!(b.x > a.x, "the load is placed to the right of its source");

    // A taken name or an unknown component changes nothing.
    let busy = core.insert_block(spec(
        BlockSource::Kind(voltaris_model::BlockKind::Load),
        "Motor",
        None,
    ));
    assert_eq!(busy.err().map(|e| e.code), Some(ErrorCode::BadName));
    let unknown = core.insert_block(spec(
        BlockSource::Component {
            id: "no.such".into(),
            version: None,
        },
        "X",
        None,
    ));
    assert_eq!(
        unknown.err().map(|e| e.code),
        Some(ErrorCode::NoSuchComponent)
    );
    assert_eq!(core.snapshot().unwrap().project.blocks.len(), 2);

    // Block, name and wire go away together.
    core.undo().unwrap();
    let doc = core.snapshot().unwrap();
    assert_eq!((doc.project.blocks.len(), doc.project.wires.len()), (1, 0));
}

#[test]
fn a_transient_result_names_the_model_it_was_computed_for() {
    let mut c = Client::open();
    let config = voltaris_engine::TranConfig {
        t_stop: 1e-3,
        t_step: 1e-5,
        startup_ramp: None,
        use_profiles: false,
    };
    let output = c.core.run_transient(config).unwrap();
    assert_eq!(output.model_hash, c.doc.model_hash);

    // Any edit that changes the calculation makes the state report another hash.
    let id = c
        .doc
        .project
        .blocks
        .iter()
        .find_map(|b| b.params.get("vout").map(|_| b.id));
    let id = id.expect("the example has a converter with a vout");
    let update = c.core.apply_op(Op::SetParam {
        id,
        key: "vout".into(),
        value: 4.0,
    });
    c.take(update);
    assert_ne!(output.model_hash, c.doc.model_hash);
}

#[test]
fn opening_a_file_reports_dropped_models_in_its_answer_and_keeps_no_state() {
    let core = core();
    let (_, dropped) = core.open_project(example()).unwrap();
    assert!(
        dropped.is_empty(),
        "the example has no dropped SPICE models"
    );
    // Opening again does not bring back anything from a previous open.
    let (_, again) = core.open_project(example()).unwrap();
    assert!(again.is_empty());
}

#[test]
fn renaming_a_variable_rewrites_every_formula_that_uses_it() {
    let c = Client::open();
    let id = c.doc.project.blocks[0].id;
    c.core
        .apply_op(Op::SetVariable {
            name: "rlim".into(),
            var: Some(Variable {
                name: "rlim".into(),
                value: 15.0,
                unit: "Ω".into(),
                formula: None,
            }),
        })
        .unwrap();
    c.core
        .apply_op(Op::SetVariable {
            name: "cur".into(),
            var: Some(Variable {
                name: "cur".into(),
                value: 0.0,
                unit: "A".into(),
                formula: Some("rlim * 2".into()),
            }),
        })
        .unwrap();
    c.core
        .apply_op(Op::SetLimitFormula {
            id,
            key: "i_in_max".into(),
            formula: Some("rlim * 0.8".into()),
        })
        .unwrap();

    c.core.rename_variable("rlim", "r_limit").unwrap();
    let p = c.core.state().unwrap();
    let DocUpdate::Full(state) = p else {
        panic!("state is full")
    };
    assert!(state.project.variables.iter().any(|v| v.name == "r_limit"));
    assert!(!state.project.variables.iter().any(|v| v.name == "rlim"));
    let cur = state
        .project
        .variables
        .iter()
        .find(|v| v.name == "cur")
        .unwrap();
    assert!(cur.formula.as_deref().unwrap().contains("r_limit * 2"));
    let block = state.project.blocks.iter().find(|b| b.id == id).unwrap();
    assert!(block.limit_formulas["i_in_max"].contains("r_limit * 0.8"));
}

#[test]
fn a_limit_formula_through_a_computed_variable_reaches_the_calculation() {
    let mut c = Client::open();
    let id = c
        .doc
        .project
        .blocks
        .iter()
        .find(|b| b.kind == voltaris_model::BlockKind::Cable)
        .expect("the rover has a cable")
        .id;
    c.core
        .apply_op(Op::SetVariable {
            name: "rlim".into(),
            var: Some(Variable {
                name: "rlim".into(),
                value: 15.0,
                unit: "Ω".into(),
                formula: None,
            }),
        })
        .unwrap();
    c.core
        .apply_op(Op::SetVariable {
            name: "cur_lim".into(),
            var: Some(Variable {
                name: "cur_lim".into(),
                value: 0.0,
                unit: "A".into(),
                formula: Some("rlim * 10 / 1000.5".into()),
            }),
        })
        .unwrap();
    c.core
        .apply_op(Op::SetLimitFormula {
            id,
            key: "i_in_max".into(),
            formula: Some("cur_lim".into()),
        })
        .unwrap();
    // Catch the local state up with the three edits before a calculation.
    let full = c.core.state().unwrap();
    c.take(Ok(full));
    let update = c.core.calculate();
    c.take(update);
    let computed = c.doc.formula_values[&id]["i_in_max"];
    assert!(
        (computed - 15.0 * 10.0 / 1000.5).abs() < 1e-12,
        "{computed}"
    );
}

#[test]
fn a_shorted_load_opens_its_fuse_and_the_other_line_keeps_power() {
    use voltaris_model::{BlockKind, PortRef, Wire};

    let mut p = Project::default();
    let src = Block::new(BlockKind::Source, "S");
    let src = {
        let mut b = src;
        b.params.insert("voltage".into(), 12.0);
        b.params.insert("resistance".into(), 0.001);
        b
    };
    let f1 = Block::new(BlockKind::Fuse, "F1");
    let f2 = Block::new(BlockKind::Fuse, "F2");
    let l1 = Block::new(BlockKind::Load, "L1");
    let l2 = Block::new(BlockKind::Load, "L2");
    let mut add = |b: Block| {
        let id = b.id;
        p.apply(Op::AddBlock {
            block: b,
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
        id
    };
    let (src, f1, f2, l1, l2) = (add(src), add(f1), add(f2), add(l1), add(l2));
    for id in [f1, f2] {
        p.apply(Op::SetParam {
            id,
            key: "resistance".into(),
            value: 0.01,
        })
        .unwrap();
        p.apply(Op::SetLimit {
            id,
            key: "i_in_max".into(),
            value: Some(0.05),
        })
        .unwrap();
    }
    for id in [l1, l2] {
        p.apply(Op::SetParam {
            id,
            key: "power".into(),
            value: 0.12,
        })
        .unwrap();
    }
    let wire = |from, to| Op::Connect {
        wire: Wire {
            id: Uuid::new_v4(),
            bend: None,
            from: PortRef {
                block: from,
                port: "out".into(),
            },
            to: PortRef {
                block: to,
                port: "in".into(),
            },
        },
    };
    for (from, to) in [(src, f1), (f1, l1), (src, f2), (f2, l2)] {
        p.apply(wire(from, to)).unwrap();
    }

    let dir = std::env::temp_dir().join(format!("voltaris-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("short.voltaris");
    voltaris_project::save(&p, &[], &path).unwrap();
    let core = core();
    core.open_project(path).unwrap();
    let report = core.fault_analysis(2).unwrap();
    let case = report
        .faults
        .iter()
        .find(|f| f.block == l1 && f.mode == voltaris_analysis::FaultMode::Short)
        .expect("the short of a load is injected");
    assert!(case.calculated, "{case:?}");
    assert!(case.tripped.contains(&f1), "{case:?}");
    assert!(
        !case.electrical_lost_loads.contains(&l2),
        "the other line stays up: {case:?}"
    );
}

#[test]
fn only_the_downstream_fuse_opens_first() {
    use voltaris_model::{BlockKind, PortRef, Wire};

    fn add(p: &mut Project, kind: BlockKind, name: &str) -> Uuid {
        let b = Block::new(kind, name);
        let id = b.id;
        p.apply(Op::AddBlock {
            block: b,
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
        id
    }

    let mut p = Project::default();
    let src = add(&mut p, BlockKind::Source, "S");
    let up = add(&mut p, BlockKind::Fuse, "UP");
    let down = add(&mut p, BlockKind::Fuse, "DOWN");
    let load = add(&mut p, BlockKind::Load, "L");
    p.apply(Op::SetParam {
        id: src,
        key: "voltage".into(),
        value: 12.0,
    })
    .unwrap();
    p.apply(Op::SetParam {
        id: src,
        key: "resistance".into(),
        value: 0.001,
    })
    .unwrap();
    for (id, limit) in [(up, 5.0), (down, 0.15)] {
        p.apply(Op::SetParam {
            id,
            key: "resistance".into(),
            value: 0.1,
        })
        .unwrap();
        p.apply(Op::SetLimit {
            id,
            key: "i_in_max".into(),
            value: Some(limit),
        })
        .unwrap();
    }
    p.apply(Op::SetParam {
        id: load,
        key: "power".into(),
        value: 0.0,
    })
    .unwrap();
    p.apply(Op::SetParam {
        id: load,
        key: "resistance".into(),
        value: 100.0,
    })
    .unwrap();
    let wire = |from, to| Op::Connect {
        wire: Wire {
            id: Uuid::new_v4(),
            bend: None,
            from: PortRef {
                block: from,
                port: "out".into(),
            },
            to: PortRef {
                block: to,
                port: "in".into(),
            },
        },
    };
    for (from, to) in [(src, up), (up, down), (down, load)] {
        p.apply(wire(from, to)).unwrap();
    }

    let dir = std::env::temp_dir().join(format!("voltaris-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("selectivity.voltaris");
    voltaris_project::save(&p, &[], &path).unwrap();
    let core = core();
    core.open_project(path).unwrap();
    let report = core.fault_analysis(2).unwrap();
    let case = report
        .faults
        .iter()
        .find(|f| f.block == load && f.mode == voltaris_analysis::FaultMode::Short)
        .expect("the short of a load is injected");
    assert!(case.tripped.contains(&down), "{case:?}");
    assert!(
        !case.tripped.contains(&up),
        "the upstream fuse stays closed: {case:?}"
    );
}

#[test]
fn the_fault_analysis_lists_cut_sets_and_calculates_the_faults() {
    let c = Client::open();
    let report = c.core.fault_analysis(2).unwrap();
    assert!(!report.cut_sets.is_empty(), "the rover has loads");
    assert!(
        report.cut_sets.iter().any(|s| s.blocks.len() == 1),
        "a single source or converter is a cut set"
    );
    assert!(
        report.faults.iter().any(|f| f.calculated),
        "some faults are calculated"
    );
    // A fault that cuts a load in the graph has a case.
    let cut = &report
        .cut_sets
        .iter()
        .find(|s| s.blocks.len() == 1)
        .unwrap()
        .blocks[0];
    assert!(report.faults.iter().any(|f| f.block == *cut));
}
