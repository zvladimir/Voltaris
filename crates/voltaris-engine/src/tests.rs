//! Checks against analytic solutions. They run on our own engine; with
//! `VOLTARIS_TEST_ENGINE=ngspice` they run on ngspice instead (it must be installed; set
//! `VOLTARIS_NGSPICE` if it is not on `PATH`).

use super::*;
use voltaris_model::{
    Block, BlockKind, DiodePoint, Document, EfficiencyCurve, EfficiencyPoint, Op, PortRef, Pos,
    Project, Uuid, Wire,
};

/// The engine the checks run on.
fn test_engine() -> &'static dyn Engine {
    match std::env::var("VOLTARIS_TEST_ENGINE").as_deref() {
        Ok("ngspice") => engine(EngineKind::Ngspice),
        _ => engine(EngineKind::Voltaris),
    }
}

fn op_of(project: &Project) -> OpResult {
    test_engine().op(project, &RunControl::default())
}

struct Scheme {
    doc: Document,
}

impl Scheme {
    fn new() -> Self {
        Self {
            doc: Document::default(),
        }
    }

    fn add(&mut self, kind: BlockKind, name: &str, params: &[(&str, f64)]) -> Uuid {
        let mut block = Block::new(kind, name);
        for (k, v) in params {
            block.params.insert((*k).into(), *v);
        }
        let id = block.id;
        self.doc
            .apply(Op::AddBlock {
                block,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .unwrap();
        id
    }

    fn wire(&mut self, from: Uuid, to: Uuid) {
        self.connect(from, "out", to, "in");
    }

    fn connect(&mut self, from: Uuid, from_port: &str, to: Uuid, to_port: &str) {
        self.doc
            .apply(Op::Connect {
                wire: Wire {
                    id: Uuid::new_v4(),
                    bend: None,
                    from: PortRef {
                        block: from,
                        port: from_port.into(),
                    },
                    to: PortRef {
                        block: to,
                        port: to_port.into(),
                    },
                },
            })
            .unwrap();
    }

    fn formula(&mut self, id: Uuid, key: &str, text: &str) {
        self.doc
            .apply(Op::SetFormula {
                id,
                key: key.into(),
                formula: Some(text.into()),
            })
            .unwrap();
    }

    fn var(&mut self, name: &str, value: f64) {
        self.doc
            .apply(Op::SetVariable {
                name: name.into(),
                var: Some(voltaris_model::Variable {
                    name: name.into(),
                    value,
                    unit: String::new(),
                    formula: None,
                }),
            })
            .unwrap();
    }

    fn profile(
        &mut self,
        load: Uuid,
        quantity: voltaris_model::ProfileQuantity,
        points: &[(f64, f64)],
    ) {
        use voltaris_model::{Interpolation, LoadProfile, ProfilePoint, ProfileShape};
        let p = LoadProfile {
            id: Uuid::new_v4(),
            name: "p".into(),
            quantity,
            shape: ProfileShape::Table {
                points: points
                    .iter()
                    .map(|&(t, value)| ProfilePoint { t, value })
                    .collect(),
                interpolation: Interpolation::Step,
            },
        };
        self.doc
            .apply(Op::SetProfile {
                id: p.id,
                profile: Some(p.clone()),
            })
            .unwrap();
        self.doc
            .apply(Op::SetBlockProfile {
                id: load,
                profile: Some(p.id),
            })
            .unwrap();
    }

    fn tran(&self, cfg: &TranConfig) -> TranResult {
        let r = test_engine().tran(self.doc.project(), cfg, &RunControl::default());
        assert!(!r.has_errors(), "{:?}", r.diagnostics);
        r
    }

    fn curves(&mut self, id: Uuid, curves: Vec<(f64, Vec<(f64, f64)>)>) {
        let curves = curves
            .into_iter()
            .map(|(vin, pts)| EfficiencyCurve {
                vin,
                points: pts
                    .into_iter()
                    .map(|(iout, eta)| EfficiencyPoint { iout, eta })
                    .collect(),
            })
            .collect();
        self.doc.apply(Op::SetCurves { id, curves }).unwrap();
    }

    fn run(&self) -> OpResult {
        let r = op_of(self.doc.project());
        assert!(!r.has_errors(), "{:?}", r.diagnostics);
        r
    }
}

fn close(a: Option<f64>, b: f64, rel: f64) {
    let a = a.expect("value present");
    assert!(
        (a - b).abs() <= rel * b.abs().max(1e-9),
        "{a} is not within {rel} of {b}"
    );
}

#[test]
fn source_with_resistance_feeding_constant_power_load() {
    // V = 12 - 0.1 * (P / V)  =>  V = (12 + sqrt(144 - 0.4 P)) / 2
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.1)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 10.0)]);
    s.wire(src, load);
    let r = s.run();
    let v = (12.0 + (144.0f64 - 4.0).sqrt()) / 2.0;
    close(r.blocks[&load].v_in, v, 1e-4);
    close(r.blocks[&load].p_in, 10.0, 1e-4);
    close(r.blocks[&src].i_out, 10.0 / v, 1e-4);
    close(r.blocks[&src].p_loss, (10.0 / v) * (10.0 / v) * 0.1, 1e-3);
    close(r.summary.eta, 10.0 / (12.0 * 10.0 / v), 1e-3);
}

#[test]
fn cable_drop_and_loss() {
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.0)],
    );
    let cable = s.add(BlockKind::Cable, "C", &[("resistance", 0.5)]);
    let load = s.add(BlockKind::Load, "L", &[("power", 6.0)]);
    s.wire(src, cable);
    s.wire(cable, load);
    let r = s.run();
    // Source resistance is raised to R_MIN: V*(12 - V)/(0.5 + 0.001) = 6 at the load.
    let rt = 0.5 + R_MIN;
    let v = (12.0 + (144.0f64 - 4.0 * rt * 6.0).sqrt()) / 2.0;
    close(r.blocks[&load].v_in, v, 1e-4);
    let i = 6.0 / v;
    close(r.blocks[&cable].i_in, i, 1e-4);
    close(r.blocks[&cable].p_loss, i * i * 0.5, 1e-3);
}

#[test]
fn converter_with_constant_efficiency() {
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.0)],
    );
    let conv = s.add(
        BlockKind::Converter,
        "B",
        &[("vout", 5.0), ("efficiency", 0.9), ("rout", 0.001)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 4.5)]);
    s.wire(src, conv);
    s.wire(conv, load);
    let r = s.run();
    let b = &r.blocks[&conv];
    close(b.v_out, 5.0, 1e-3);
    close(b.p_out, 4.5, 1e-3);
    close(b.p_in, 5.0, 2e-3);
    close(b.eta, 0.9, 1e-3);
    close(Some(r.summary.p_loads), 4.5, 1e-3);
}

#[test]
fn converter_with_efficiency_curves_interpolates_vin_and_iout() {
    // Two curves; at Vin = 18 V (halfway) and Iout = 0.5 A the efficiency is the mean of
    // the per-curve values 0.8 (12 V: 0.7..0.9 over 0..1 A) and 0.9 (24 V: 0.8..1.0).
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 18.0), ("resistance", 0.0)],
    );
    let conv = s.add(BlockKind::Converter, "B", &[("vout", 5.0), ("rout", 0.001)]);
    let load = s.add(BlockKind::Load, "L", &[("power", 2.5)]);
    s.curves(
        conv,
        vec![
            (24.0, vec![(0.0, 0.8), (1.0, 1.0)]),
            (12.0, vec![(0.0, 0.7), (1.0, 0.9)]),
        ],
    );
    s.wire(src, conv);
    s.wire(conv, load);
    let r = s.run();
    close(r.blocks[&conv].i_out, 0.5, 2e-3);
    close(r.blocks[&conv].eta, 0.85, 2e-3);
    assert!(r
        .diagnostics
        .iter()
        .all(|d| d.code != DiagCode::EfficiencyOutOfRange));
}

#[test]
fn three_efficiency_curves_interpolate_between_the_neighbours_only() {
    // At 30 V the efficiency is the mean of the 24 V and 36 V curves, whatever the 12 V curve says.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 30.0), ("resistance", 0.0)],
    );
    let conv = s.add(BlockKind::Converter, "B", &[("vout", 5.0), ("rout", 0.001)]);
    let load = s.add(BlockKind::Load, "L", &[("power", 4.5)]);
    s.curves(
        conv,
        vec![
            (12.0, vec![(0.1, 0.5), (2.0, 0.5)]),
            (24.0, vec![(0.1, 0.9), (2.0, 0.9)]),
            (36.0, vec![(0.1, 0.8), (2.0, 0.8)]),
        ],
    );
    s.wire(src, conv);
    s.wire(conv, load);
    let r = s.run();
    close(r.blocks[&conv].eta, 0.85, 2e-3);
}

#[test]
fn efficiency_is_clamped_and_flagged_outside_the_data() {
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 48.0), ("resistance", 0.0)],
    );
    let conv = s.add(BlockKind::Converter, "B", &[("vout", 5.0), ("rout", 0.001)]);
    let load = s.add(BlockKind::Load, "L", &[("power", 5.0)]);
    s.curves(
        conv,
        vec![
            (12.0, vec![(0.1, 0.8), (0.5, 0.8)]),
            (24.0, vec![(0.1, 0.9), (0.5, 0.9)]),
        ],
    );
    s.wire(src, conv);
    s.wire(conv, load);
    let r = s.run();
    // Vin above the last curve and Iout above the last point: clamped to 0.9.
    close(r.blocks[&conv].eta, 0.9, 1e-3);
    assert!(r
        .diagnostics
        .iter()
        .any(|d| d.code == DiagCode::EfficiencyOutOfRange && d.block == Some(conv)));
}

#[test]
fn equal_parallel_sources_share_current_equally() {
    let mut s = Scheme::new();
    let a = s.add(
        BlockKind::Source,
        "A",
        &[("voltage", 12.0), ("resistance", 0.1)],
    );
    let b = s.add(
        BlockKind::Source,
        "B",
        &[("voltage", 12.0), ("resistance", 0.1)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 20.0)]);
    s.wire(a, load);
    s.wire(b, load);
    let r = s.run();
    let (ia, ib) = (r.blocks[&a].i_out.unwrap(), r.blocks[&b].i_out.unwrap());
    close(Some(ia), ib, 1e-6);
    // Two 0.1 ohm sources in parallel behave as one 0.05 ohm source.
    let v = (12.0 + (144.0f64 - 4.0 * 0.05 * 20.0).sqrt()) / 2.0;
    close(r.blocks[&load].v_in, v, 1e-4);
    close(Some(ia + ib), 20.0 / v, 1e-4);
}

#[test]
fn unequal_parallel_sources_share_by_droop() {
    let mut s = Scheme::new();
    let a = s.add(
        BlockKind::Source,
        "A",
        &[("voltage", 12.0), ("resistance", 0.1)],
    );
    let b = s.add(
        BlockKind::Source,
        "B",
        &[("voltage", 11.0), ("resistance", 0.1)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 12.0)]);
    s.wire(a, load);
    s.wire(b, load);
    let r = s.run();
    let (ia, ib) = (r.blocks[&a].i_out.unwrap(), r.blocks[&b].i_out.unwrap());
    // Same resistance: the currents differ by (12 - 11) / 0.1 = 10 A.
    close(Some(ia - ib), 10.0, 1e-4);
}

#[test]
fn oring_blocks_reverse_current_and_gives_redundancy() {
    // Main 12 V, backup 11 V, each through an OR-ing diode: the main source carries the load.
    let mut s = Scheme::new();
    let main = s.add(
        BlockKind::Source,
        "Main",
        &[("voltage", 12.0), ("resistance", 0.01)],
    );
    let backup = s.add(
        BlockKind::Source,
        "Backup",
        &[("voltage", 11.0), ("resistance", 0.01)],
    );
    let o1 = s.add(BlockKind::Oring, "D1", &[]);
    let o2 = s.add(BlockKind::Oring, "D2", &[]);
    let load = s.add(BlockKind::Load, "L", &[("power", 12.0)]);
    s.wire(main, o1);
    s.wire(backup, o2);
    s.wire(o1, load);
    s.wire(o2, load);
    let r = s.run();
    assert!(r.blocks[&main].i_out.unwrap() > 0.9);
    assert!(r.blocks[&backup].i_out.unwrap().abs() < 1e-6);
    close(r.blocks[&load].p_in, 12.0, 1e-3);
}

#[test]
fn a_converter_without_input_does_not_pull_down_the_bus_it_is_tied_to() {
    // Two lines (hot-swap, then converter) feed one load. With one hot-swap switched off the
    // converter behind it has no input; its output must stay out of the way, not hold the bus at
    // zero through its droop resistance (the calculation did not converge).
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "Src", &[("voltage", 24.0)]);
    let load = s.add(BlockKind::Load, "L", &[("power", 12.0)]);
    let mut lines = Vec::new();
    for name in ["A", "B"] {
        let hs = s.add(BlockKind::HotSwap, &format!("HS {name}"), &[("uvlo", 10.0)]);
        let conv = s.add(
            BlockKind::Converter,
            &format!("C {name}"),
            &[("vout", 12.0)],
        );
        s.wire(src, hs);
        s.wire(hs, conv);
        s.wire(conv, load);
        lines.push((hs, conv));
    }
    let both = s.run();
    assert!(!both.has_errors(), "{:?}", both.diagnostics);
    close(both.blocks[&load].p_in, 12.0, 1e-3);
    s.doc
        .apply(Op::SetEnabled {
            id: lines[1].0,
            enabled: false,
        })
        .unwrap();
    let one = s.run();
    assert!(!one.has_errors(), "{:?}", one.diagnostics);
    close(one.blocks[&load].p_in, 12.0, 1e-3);
    // The line that is up carries everything; the dead one gives and takes nothing.
    assert!(one.blocks[&lines[0].1].i_out.unwrap() > 0.9);
    assert!(one.blocks[&lines[1].1].i_out.unwrap().abs() < 0.01);
}

#[test]
fn a_load_no_source_reaches_is_reported_and_the_rest_is_still_calculated() {
    // Two lines (hot-swap, converter, load). The hot-swap of line B is switched off: the load
    // behind it has no source at all, and that must not stop the other line from being calculated.
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "Src", &[("voltage", 24.0)]);
    let mut loads = Vec::new();
    let mut hotswaps = Vec::new();
    for name in ["A", "B"] {
        let hs = s.add(
            BlockKind::HotSwap,
            &format!("HS {name}"),
            &[("uvlo", 10.0), ("ilimit", 20.0)],
        );
        let conv = s.add(
            BlockKind::Converter,
            &format!("C {name}"),
            &[("vout", 12.0), ("rout", 0.02)],
        );
        let load = s.add(BlockKind::Load, &format!("L {name}"), &[("power", 12.0)]);
        s.wire(src, hs);
        s.wire(hs, conv);
        s.wire(conv, load);
        loads.push(load);
        hotswaps.push(hs);
    }
    s.doc
        .apply(Op::SetEnabled {
            id: hotswaps[1],
            enabled: false,
        })
        .unwrap();
    let r = op_of(s.doc.project());
    let not_supplied: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagCode::LoadNotSupplied)
        .map(|d| d.block)
        .collect();
    assert_eq!(not_supplied, vec![Some(loads[1])], "{:?}", r.diagnostics);
    assert!(
        !r.has_errors(),
        "the missing supply is a warning: {:?}",
        r.diagnostics
    );
    // Nothing else is wrong, and the line that is up is calculated.
    assert!(!r
        .diagnostics
        .iter()
        .any(|d| d.code == DiagCode::SimulationFailed || d.code == DiagCode::DemandBeyondSupply));
    close(r.blocks[&loads[0]].p_in, 12.0, 1e-3);
}

#[test]
fn a_connector_sums_pin_losses_and_checks_each_pin() {
    let mut s = Scheme::new();
    let a = s.add(BlockKind::Source, "A", &[("resistance", 0.01)]);
    let b = s.add(BlockKind::Source, "B", &[("resistance", 0.01)]);
    let x = s.add(
        BlockKind::Connector,
        "X1",
        &[("pins", 2.0), ("resistance", 0.1), ("i_max", 5.0)],
    );
    let l1 = s.add(
        BlockKind::Load,
        "L1",
        &[("power", 0.0), ("resistance", 1.0)],
    );
    let l2 = s.add(
        BlockKind::Load,
        "L2",
        &[("power", 0.0), ("resistance", 1.0)],
    );
    s.connect(a, "out", x, "in1");
    s.connect(b, "out", x, "in2");
    s.connect(x, "out1", l1, "in");
    s.connect(x, "out2", l2, "in");

    let r = op_of(s.doc.project());
    let i = 12.0 / (0.01 + 0.1 + 1.0);
    let own = &r.blocks[&x];
    close(own.i_in, 2.0 * i, 1e-3);
    close(own.p_loss, 2.0 * i * i * 0.1, 1e-3);
    let pins: Vec<_> = r
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagCode::PinOvercurrent)
        .collect();
    assert_eq!(pins.len(), 2, "{:?}", r.diagnostics);
    assert!(pins.iter().any(|d| d.port.as_deref() == Some("in1")));
    assert!(pins.iter().any(|d| d.port.as_deref() == Some("in2")));
}

#[test]
fn net_without_source_is_an_error_and_nothing_is_simulated() {
    let mut s = Scheme::new();
    let load = s.add(BlockKind::Load, "L", &[]);
    let diags = check(s.doc.project());
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].code, DiagCode::NetWithoutSource);
    assert_eq!(diags[0].block, Some(load));
    // Every calculation leaves out what no source reaches, whichever way it is started: the
    // load shows as off with a warning and nothing is simulated for it.
    let r = run_op_own(s.doc.project(), &RunControl::default());
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    assert!(r
        .diagnostics
        .iter()
        .any(|d| d.code == DiagCode::LoadNotSupplied && d.block == Some(load)));
}

#[test]
fn parallel_ideal_sources_are_flagged() {
    let mut s = Scheme::new();
    let a = s.add(BlockKind::Source, "A", &[("resistance", 0.0)]);
    let b = s.add(BlockKind::Source, "B", &[("resistance", 0.1)]);
    let load = s.add(BlockKind::Load, "L", &[]);
    s.wire(a, load);
    s.wire(b, load);
    let diags = check(s.doc.project());
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].code, DiagCode::ParallelIdealSource);
    assert_eq!(diags[0].block, Some(a));
}

#[test]
fn an_unused_output_is_flagged() {
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "S", &[]);
    let diags = check(s.doc.project());
    assert!(diags
        .iter()
        .any(|d| d.code == DiagCode::UnusedOutput && d.block == Some(src)));
}

#[test]
fn suspicious_parameters_are_flagged_as_warnings() {
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "S", &[]);
    let cable = s.add(BlockKind::Cable, "C", &[("resistance", 0.0)]);
    let conv = s.add(BlockKind::Converter, "B", &[("vout", 0.0)]);
    let load = s.add(
        BlockKind::Load,
        "L",
        &[
            ("power", 0.0),
            ("current", 0.0),
            ("resistance", 0.0),
            ("capacitance", 0.0),
        ],
    );
    s.wire(src, cable);
    s.wire(cable, conv);
    s.wire(conv, load);
    let diags = check(s.doc.project());
    let codes: Vec<_> = diags.iter().map(|d| d.code).collect();
    assert!(codes.contains(&DiagCode::ZeroResistance), "{codes:?}");
    assert!(
        codes.contains(&DiagCode::ConverterVoutNotPositive),
        "{codes:?}"
    );
    assert!(codes.contains(&DiagCode::LoadDoesNothing), "{codes:?}");
    assert!(diags.iter().all(|d| d.severity == Severity::Warning));
}

#[test]
fn a_hot_swap_below_its_lockout_is_reported() {
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.0)],
    );
    let hs = s.add(BlockKind::HotSwap, "HS", &[("uvlo", 20.0), ("ilimit", 0.0)]);
    let load = s.add(
        BlockKind::Load,
        "L",
        &[("power", 0.0), ("resistance", 10.0)],
    );
    s.wire(src, hs);
    s.wire(hs, load);
    let r = op_of(s.doc.project());
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == DiagCode::HotSwapLockedOut)
        .expect("the lockout is reported");
    assert_eq!(d.block, Some(hs));
    assert_eq!(d.params["uvlo"].value, 20.0);
}

#[test]
fn missing_ngspice_is_reported() {
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "S", &[]);
    let load = s.add(BlockKind::Load, "L", &[]);
    s.wire(src, load);
    let r = run_op_with(s.doc.project(), &Ngspice::with_path("/nonexistent/ngspice"));
    assert!(r
        .diagnostics
        .iter()
        .any(|d| d.code == DiagCode::SimulationFailed));
}

#[test]
fn empty_project_is_only_a_warning() {
    let r = run_op_with(&Project::default(), &Ngspice::with_path("/nonexistent"));
    assert_eq!(r.diagnostics[0].code, DiagCode::EmptyProject);
    assert!(!r.has_errors());
}

#[test]
fn op_takes_milliseconds_on_a_typical_scheme() {
    // Open question 5: is .op fast enough to recalculate after every edit?
    let mut s = Scheme::new();
    let bat = s.add(
        BlockKind::Source,
        "Bat",
        &[("voltage", 12.0), ("resistance", 0.05)],
    );
    let cable = s.add(BlockKind::Cable, "Cable", &[]);
    let buck = s.add(BlockKind::Converter, "Buck", &[("vout", 5.0)]);
    let ldo = s.add(
        BlockKind::Converter,
        "LDO",
        &[("vout", 3.3), ("efficiency", 0.66)],
    );
    let l5 = s.add(BlockKind::Load, "L5", &[("power", 5.0)]);
    let l33 = s.add(BlockKind::Load, "L33", &[("power", 1.0)]);
    s.wire(bat, cable);
    s.wire(cable, buck);
    s.wire(buck, ldo);
    s.wire(buck, l5);
    s.wire(ldo, l33);
    let r = s.run();
    eprintln!(
        "typical scheme: {:.1} ms, {} attempt(s)",
        r.elapsed_ms, r.attempts
    );
    assert_eq!(r.attempts, 1);
    assert!(r.elapsed_ms < 1000.0);
}

#[test]
fn load_beyond_source_capability_is_reported_not_faked() {
    // Max deliverable power is V²/(4R) = 36 W; a 100 W load has no operating point.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 1.0)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 100.0)]);
    s.wire(src, load);
    let r = op_of(s.doc.project());
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == DiagCode::LoadNotSupplied)
        .expect("brownout is flagged");
    assert_eq!(d.block, Some(load));
    assert!(d.values[2] < 1.0, "delivered power is tiny: {:?}", d.values);
}

#[test]
fn a_heavy_load_settles_on_the_working_operating_point() {
    // 30 W from 12 V behind 1 Ω: V (12 - V) = 30 has two roots, 6 ± √6 V, and the floor of the
    // load model adds one near zero. Started from zero, ngspice lands near zero; the initial
    // guess (`.nodeset`) is what takes it to the working point.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 1.0)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 30.0)]);
    s.wire(src, load);
    let r = s.run();
    let v = r.blocks[&load].v_in.unwrap();
    assert!((v - (6.0 + 6f64.sqrt())).abs() < 1e-3, "v = {v}");
    assert_eq!(r.attempts, 1);
}

#[test]
fn demand_beyond_the_supply_says_how_much_it_can_give() {
    // At most V²/(4R) = 36 W come out of 12 V behind 1 Ω; the load asks for 40 W. Raising the
    // demand, the working point ends at 36/40 = 90 % (the sweep sees 85 %, its last step before).
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 1.0)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 40.0)]);
    s.wire(src, load);
    let r = op_of(s.doc.project());
    let short = r
        .diagnostics
        .iter()
        .find(|d| d.code == DiagCode::DemandBeyondSupply)
        .expect("the shortfall is reported");
    assert!(
        (0.8..=0.9).contains(&short.values[0]),
        "reached {:?}",
        short.values
    );
    // At full demand the load is where the scheme ends up: without supply.
    assert!(r
        .diagnostics
        .iter()
        .any(|d| d.code == DiagCode::LoadNotSupplied && d.block == Some(load)));
}

#[test]
fn formulas_and_variables_feed_the_calculation() {
    // Source voltage = vbat * 2 = 24 V, load power = 5 + extra.
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "S", &[("resistance", 0.1)]);
    let load = s.add(BlockKind::Load, "L", &[]);
    s.var("vbat", 12.0);
    s.var("extra", 5.0);
    s.formula(src, "voltage", "vbat * 2");
    s.formula(load, "power", "5 + extra");
    s.wire(src, load);
    let r = s.run();
    let v = (24.0 + (576.0f64 - 4.0 * 0.1 * 10.0).sqrt()) / 2.0;
    close(r.blocks[&load].v_in, v, 1e-4);
    close(r.blocks[&load].p_in, 10.0, 1e-4);
}

#[test]
fn efficiency_formula_over_the_operating_point() {
    // An ideal LDO: eta = Vout / Vin = 3.3 / 5.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 5.0), ("resistance", 0.0)],
    );
    let ldo = s.add(
        BlockKind::Converter,
        "LDO",
        &[("vout", 3.3), ("rout", 0.001)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 1.65)]);
    s.formula(ldo, "efficiency", "vout / Vin");
    s.wire(src, ldo);
    s.wire(ldo, load);
    let r = s.run();
    close(r.blocks[&ldo].eta, 0.66, 2e-3);
    close(r.blocks[&ldo].p_in, 1.65 / 0.66, 3e-3);
    // The formula sees Iout too: efficiency halves above 0.4 A.
    s.formula(ldo, "efficiency", "Iout > 0.4 ? 0.4 : 0.8");
    let r = s.run();
    close(r.blocks[&ldo].eta, 0.4, 1e-3);
}

#[test]
fn load_adds_constant_current_and_resistance() {
    // V = 12 - 0.1 * (1 + V / 12)
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.1)],
    );
    let load = s.add(
        BlockKind::Load,
        "L",
        &[("power", 0.0), ("current", 1.0), ("resistance", 12.0)],
    );
    s.wire(src, load);
    let r = s.run();
    let v = 11.9 / (1.0 + 0.1 / 12.0);
    close(r.blocks[&load].v_in, v, 1e-5);
    close(r.blocks[&load].i_in, 1.0 + v / 12.0, 1e-5);
    close(r.blocks[&src].i_out, 1.0 + v / 12.0, 1e-4);
}

#[test]
fn a_load_count_multiplies_its_demand() {
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.0)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 1.0), ("count", 3.0)]);
    s.wire(src, load);
    let r = s.run();
    close(r.blocks[&load].p_in, 3.0, 1e-3);
    close(r.blocks[&load].i_in, 0.25, 1e-3);
}

#[test]
fn a_load_count_puts_its_resistances_in_parallel() {
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.0)],
    );
    let load = s.add(
        BlockKind::Load,
        "L",
        &[("power", 0.0), ("resistance", 12.0), ("count", 2.0)],
    );
    s.wire(src, load);
    let r = s.run();
    // Two 12 Ohm loads in parallel are 6 Ohm: 2 A at 12 V.
    close(r.blocks[&load].i_in, 2.0, 1e-3);
    close(r.blocks[&load].p_in, 24.0, 1e-3);
}

#[test]
fn formula_errors_are_diagnostics_and_nothing_is_simulated() {
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "S", &[]);
    let load = s.add(BlockKind::Load, "L", &[]);
    s.wire(src, load);
    s.formula(src, "voltage", "missing * 2");
    s.formula(load, "power", "1 / 0");
    let r = run_op_with(s.doc.project(), &Ngspice::with_path("/nonexistent"));
    assert_eq!(r.attempts, 0);
    let codes: Vec<_> = r
        .diagnostics
        .iter()
        .map(|d| (d.code, d.block, d.port.as_deref()))
        .collect();
    assert_eq!(codes.len(), 2, "{codes:?}");
    assert!(codes.contains(&(DiagCode::FormulaUnknownName, Some(src), Some("voltage"))));
    assert!(codes.contains(&(DiagCode::FormulaDomain, Some(load), Some("power"))));
    assert_eq!(r.diagnostics[0].severity, Severity::Error);
}

#[test]
fn netlist_text_is_what_ngspice_gets() {
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "S", &[("voltage", 12.0)]);
    let load = s.add(BlockKind::Load, "L", &[("power", 3.0)]);
    s.wire(src, load);
    let text = netlist_text(s.doc.project()).unwrap();
    assert!(text.contains("V") && text.contains(".control") && text.ends_with(".end\n"));
    assert!(text.contains("DC 12"), "{text}");
    // Formulas are resolved in the text.
    s.formula(src, "voltage", "6 * 2 + 1");
    assert!(netlist_text(s.doc.project()).unwrap().contains("DC 13"));
    s.formula(src, "voltage", "oops");
    assert_eq!(
        netlist_text(s.doc.project()).unwrap_err()[0].code,
        DiagCode::FormulaUnknownName
    );
}

/// Value of a series at the sample closest to `t`.
fn at(r: &TranResult, t: f64, get: impl Fn(&OpResult) -> Option<f64>) -> f64 {
    let i = r
        .times
        .iter()
        .enumerate()
        .min_by(|a, b| (a.1 - t).abs().total_cmp(&(b.1 - t).abs()))
        .unwrap()
        .0;
    get(&r.points[i]).expect("quantity present")
}

#[test]
fn a_current_limited_start_up_with_constant_power_loads_reaches_the_working_point() {
    // A hot-swap (8 A limit) into a converter and constant-power loads. With the loads on from
    // zero volts they ask for P / V, far above the limit at a few tenths of a volt, and the
    // start-up used to stay at 0.2 V for ever (110 W in the hot-swap).
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "Bat",
        &[("voltage", 14.0), ("resistance", 0.05)],
    );
    let hs = s.add(
        BlockKind::HotSwap,
        "HS",
        &[("ilimit", 8.0), ("ramp", 0.002), ("uvlo", 9.0)],
    );
    let motors = s.add(BlockKind::Load, "Motors", &[("power", 12.0)]);
    let buck = s.add(
        BlockKind::Converter,
        "Buck",
        &[("vout", 5.0), ("rout", 0.01), ("efficiency", 0.9)],
    );
    let mcu = s.add(BlockKind::Load, "MCU", &[("power", 6.0)]);
    s.wire(src, hs);
    s.wire(hs, motors);
    s.wire(hs, buck);
    s.wire(buck, mcu);
    let r = s.tran(&TranConfig {
        t_stop: 0.1,
        t_step: 0.001,
        startup_ramp: Some(0.005),
        use_profiles: false,
    });
    assert!(
        !r.diagnostics.iter().any(|d| d.severity == Severity::Error),
        "{:?}",
        r.diagnostics
    );
    let end = at(&r, 0.1, |p| p.blocks[&motors].v_in);
    assert!(end > 13.0, "the rail stayed at {end} V");
    let rail = at(&r, 0.1, |p| p.blocks[&mcu].v_in);
    assert!((rail - 5.0).abs() < 0.2, "{rail}");
}

#[test]
fn rc_charging_follows_the_exponential() {
    // 5 V through 1 kOhm into 1 uF: V(t) = 5 (1 - exp(-t / RC)), RC = 1 ms.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 5.0), ("resistance", 0.0)],
    );
    let cable = s.add(BlockKind::Cable, "R", &[("resistance", 1000.0)]);
    let load = s.add(
        BlockKind::Load,
        "C",
        &[("power", 0.0), ("capacitance", 1e-6)],
    );
    s.wire(src, cable);
    s.wire(cable, load);
    let r = s.tran(&TranConfig {
        t_stop: 5e-3,
        t_step: 50e-6,
        startup_ramp: Some(1e-6),
        use_profiles: false,
    });
    assert_eq!(r.times.len(), 101);
    for t in [0.2e-3, 0.5e-3, 1e-3, 2e-3, 3e-3, 4.5e-3] {
        let want = 5.0 * (1.0 - (-(t - 0.5e-6) / 1e-3f64).exp());
        let got = at(&r, t, |p| p.blocks[&load].v_in);
        assert!((got - want).abs() < 0.005 * 5.0, "t={t}: {got} vs {want}");
    }
    // The charging current is V/R at the start and decays the same way: I = (V - v) / R.
    let i = at(&r, 1e-3, |p| p.blocks[&load].i_in);
    assert!((i - 5.0 * (-1.0f64).exp() / 1000.0).abs() < 2e-5, "{i}");
    // Starting empty: nothing at t = 0.
    assert!(at(&r, 0.0, |p| p.blocks[&load].v_in).abs() < 1e-3);
}

#[test]
fn rl_current_rises_with_the_inductor_time_constant() {
    // 5 V into 10 Ohm + 10 mH + 10 Ohm: I(t) = 0.25 (1 - exp(-t R / L)), tau = 0.5 ms.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 5.0), ("resistance", 0.0)],
    );
    let cable = s.add(
        BlockKind::Cable,
        "L",
        &[("resistance", 10.0), ("inductance", 10e-3)],
    );
    let load = s.add(
        BlockKind::Load,
        "R",
        &[("power", 0.0), ("resistance", 10.0)],
    );
    s.wire(src, cable);
    s.wire(cable, load);
    let r = s.tran(&TranConfig {
        t_stop: 3e-3,
        t_step: 20e-6,
        startup_ramp: Some(1e-6),
        use_profiles: false,
    });
    let tau = 10e-3 / (20.0 + R_MIN);
    for t in [0.2e-3, 0.5e-3, 1e-3, 2e-3, 2.8e-3] {
        let want = 0.25 * (1.0 - (-(t - 0.5e-6) / tau).exp());
        let got = at(&r, t, |p| p.blocks[&cable].i_in);
        assert!((got - want).abs() < 0.005 * 0.25, "t={t}: {got} vs {want}");
    }
}

#[test]
fn load_step_droops_by_delta_i_times_r_with_tau_rc() {
    // 12 V behind 0.5 Ohm, 100 uF across the load, a constant-current load stepping from 0.2 A to
    // 1.2 A at t = 1 ms. Before: 11.9 V. After: 11.4 + 0.5 exp(-t'/(R C)), R C = 50 us.
    use voltaris_model::ProfileQuantity;
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.5)],
    );
    let load = s.add(
        BlockKind::Load,
        "L",
        &[("power", 0.0), ("capacitance", 100e-6)],
    );
    s.profile(load, ProfileQuantity::Current, &[(0.0, 0.2), (1e-3, 1.2)]);
    s.wire(src, load);
    let r = s.tran(&TranConfig {
        t_stop: 2e-3,
        t_step: 5e-6,
        startup_ramp: None,
        use_profiles: true,
    });
    let v = |t: f64| at(&r, t, |p| p.blocks[&load].v_in);
    assert!(
        (v(0.5e-3) - 11.9).abs() < 1e-3,
        "steady before the step: {}",
        v(0.5e-3)
    );
    for dt in [25e-6, 50e-6, 100e-6, 150e-6, 300e-6] {
        let want = 11.4 + 0.5 * (-dt / 50e-6f64).exp();
        let got = v(1e-3 + dt);
        assert!((got - want).abs() < 0.01, "dt={dt}: {got} vs {want}");
    }
    assert!((v(1.95e-3) - 11.4).abs() < 1e-3, "settles at V - delta I R");
    // The source delivers the load current and the capacitor's discharge: 0.832 A at one tau.
    let i = at(&r, 1e-3 + 50e-6, |p| p.blocks[&src].i_out);
    assert!(
        (i - (12.0 - (11.4 + 0.5 * (-1.0f64).exp())) / 0.5).abs() < 0.02,
        "{i}"
    );
    // The load's own input current includes the capacitor, so it equals the source current.
    let i_load = at(&r, 1e-3 + 50e-6, |p| p.blocks[&load].i_in);
    assert!((i_load - i).abs() < 0.02, "{i_load} vs {i}");
}

#[test]
fn transient_problems_are_reported_without_simulating() {
    let ok = TranConfig {
        t_stop: 1e-3,
        t_step: 1e-5,
        startup_ramp: None,
        use_profiles: false,
    };
    let ng = Ngspice::with_path("/nonexistent");
    let mut s = Scheme::new();
    let load = s.add(BlockKind::Load, "L", &[]);
    s.formula(load, "power", "no_such_name");
    let r = run_tran_with(s.doc.project(), &ok, &ng, &RunControl::default());
    assert_eq!(r.diagnostics[0].code, DiagCode::FormulaUnknownName);
    assert!(r.times.is_empty());
    let r = run_tran_with(
        s.doc.project(),
        &TranConfig {
            t_step: 0.0,
            ..ok.clone()
        },
        &ng,
        &RunControl::default(),
    );
    assert_eq!(r.diagnostics[0].code, DiagCode::TranConfigInvalid);
    assert!(r.times.is_empty());
}

#[test]
fn diode_drop_follows_the_exponential_law_from_vf_at_one_amp() {
    // 5 V -> diode (vf 0.7 V at 1 A, 50 mOhm) -> 100 Ohm: the drop is vf + Vt ln(I / 1 A).
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 5.0), ("resistance", 0.0)],
    );
    let d = s.add(BlockKind::Oring, "D", &[("vf", 0.7), ("ron", 0.05)]);
    let load = s.add(
        BlockKind::Load,
        "L",
        &[("power", 0.0), ("resistance", 100.0)],
    );
    s.wire(src, d);
    s.wire(d, load);
    let r = s.run();
    let b = &r.blocks[&d];
    let i = b.i_in.unwrap();
    assert!(i > 0.04 && i < 0.05, "{i}");
    let drop = b.v_in.unwrap() - b.v_out.unwrap() - i * 0.05;
    let want = 0.7 + 0.025_852 * i.ln();
    assert!((drop - want).abs() < 2e-3, "{drop} vs {want}");
    // A lower forward voltage (Schottky) drops less and passes more.
    let mut t = Scheme::new();
    let src2 = t.add(
        BlockKind::Source,
        "S",
        &[("voltage", 5.0), ("resistance", 0.0)],
    );
    let d2 = t.add(BlockKind::Oring, "D", &[("vf", 0.38), ("ron", 0.05)]);
    let load2 = t.add(
        BlockKind::Load,
        "L",
        &[("power", 0.0), ("resistance", 100.0)],
    );
    t.wire(src2, d2);
    t.wire(d2, load2);
    let r2 = t.run();
    assert!(r2.blocks[&d2].i_in.unwrap() > i);
}

#[test]
fn diode_points_define_the_same_curve_as_vf() {
    // Two points of V = 0.7 V + Vt ln(I / 1 A): the fit recovers the same n = 1 curve.
    let vt = 0.025_852;
    let points = vec![
        DiodePoint {
            current: 0.01,
            voltage: 0.7 - vt * 100.0_f64.ln(),
        },
        DiodePoint {
            current: 1.0,
            voltage: 0.7,
        },
    ];
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 5.0), ("resistance", 0.0)],
    );
    let d = s.add(BlockKind::Oring, "D", &[("vf", 0.2), ("ron", 0.05)]);
    let load = s.add(
        BlockKind::Load,
        "L",
        &[("power", 0.0), ("resistance", 100.0)],
    );
    s.doc.apply(Op::SetDiodePoints { id: d, points }).unwrap();
    s.wire(src, d);
    s.wire(d, load);
    let r = s.run();
    let b = &r.blocks[&d];
    let i = b.i_in.unwrap();
    let drop = b.v_in.unwrap() - b.v_out.unwrap() - i * 0.05;
    let want = 0.7 + vt * i.ln();
    assert!((drop - want).abs() < 2e-3, "{drop} vs {want}");
}

#[test]
fn capacitor_esr_adds_a_step_to_the_node_voltage() {
    // 5 V through 1 kOhm into 1 uF with 100 Ohm ESR: i = (V / (R + esr)) exp(-t / ((R + esr) C)),
    // and the node sees V - i R.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 5.0), ("resistance", 0.0)],
    );
    let r = s.add(BlockKind::Cable, "R", &[("resistance", 1000.0)]);
    let cap = s.add(
        BlockKind::Load,
        "C",
        &[("power", 0.0), ("capacitance", 1e-6), ("esr", 100.0)],
    );
    s.wire(src, r);
    s.wire(r, cap);
    let out = s.tran(&TranConfig {
        t_stop: 5e-3,
        t_step: 25e-6,
        startup_ramp: Some(1e-6),
        use_profiles: false,
    });
    let tau: f64 = 1100.0 * 1e-6;
    for t in [0.1e-3, 0.5e-3, 1e-3, 2e-3, 4e-3] {
        let i = 5.0 / 1100.0 * (-(t - 0.5e-6) / tau).exp();
        let want = 5.0 - i * 1000.0;
        let got = at(&out, t, |p| p.blocks[&cap].v_in);
        assert!((got - want).abs() < 0.01, "t={t}: {got} vs {want}");
    }
}

#[test]
fn hot_swap_conducts_with_ron_and_blocks_below_the_lockout() {
    // 12 V -> hot swap (10 mOhm, 5 A) -> 6 Ohm: I = 12 / 6.01, loss I^2 ron.
    let build = |volts: f64| {
        let mut s = Scheme::new();
        let src = s.add(
            BlockKind::Source,
            "S",
            &[("voltage", volts), ("resistance", 0.0)],
        );
        let hs = s.add(
            BlockKind::HotSwap,
            "HS",
            &[("ron", 0.01), ("ilimit", 20.0), ("uvlo", 4.0)],
        );
        let load = s.add(BlockKind::Load, "L", &[("power", 0.0), ("resistance", 6.0)]);
        s.wire(src, hs);
        s.wire(hs, load);
        (s, hs, load)
    };
    let (s, hs, load) = build(12.0);
    let r = s.run();
    let i = 12.0 / 6.011; // 1 mOhm of source resistance is added as well
    close(r.blocks[&hs].i_in, i, 2e-3);
    close(r.blocks[&hs].p_loss, i * i * 0.01, 5e-3);
    close(r.blocks[&load].v_in, i * 6.0, 2e-3);
    assert!(!r
        .diagnostics
        .iter()
        .any(|d| d.code == DiagCode::CurrentLimited));
    // Below the undervoltage lockout nothing passes.
    let (s, hs, load) = build(3.0);
    let r = s.run();
    assert!(
        r.blocks[&hs].i_in.unwrap().abs() < 1e-4,
        "{:?}",
        r.blocks[&hs]
    );
    assert!(r.blocks[&load].v_in.unwrap().abs() < 1e-3);
}

#[test]
fn a_hot_swap_with_a_zero_limit_has_no_limit() {
    // 12 V into 1 Ohm is 12 A; `ilimit` 0 means no limit, not a limit of nearly nothing.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.0)],
    );
    let hs = s.add(
        BlockKind::HotSwap,
        "HS",
        &[("ron", 0.01), ("ilimit", 0.0), ("uvlo", 4.0)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 0.0), ("resistance", 1.0)]);
    s.wire(src, hs);
    s.wire(hs, load);
    let r = s.run();
    close(r.blocks[&hs].i_in, 12.0 / 1.011, 5e-3);
    assert!(!r
        .diagnostics
        .iter()
        .any(|d| d.code == DiagCode::CurrentLimited));
}

#[test]
fn hot_swap_limits_the_current_and_says_so() {
    // 12 V into 1 Ohm would be 12 A; the limit is 1 A.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.0)],
    );
    let hs = s.add(
        BlockKind::HotSwap,
        "HS",
        &[("ron", 0.01), ("ilimit", 1.0), ("uvlo", 4.0)],
    );
    let load = s.add(BlockKind::Load, "L", &[("power", 0.0), ("resistance", 1.0)]);
    s.wire(src, hs);
    s.wire(hs, load);
    let r = s.run();
    close(r.blocks[&hs].i_in, 1.0, 1e-2);
    close(r.blocks[&load].v_in, 1.0, 1e-2);
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == DiagCode::CurrentLimited)
        .expect("limiting is reported");
    assert_eq!(d.block, Some(hs));
    assert!(d.values[0] > 0.98 && d.values[1] == 1.0);
}

#[test]
fn hot_swap_caps_the_inrush_into_a_big_capacitor() {
    // 12 V switched on at t = 0 into 1 mF behind a hot swap limited to 1 A: the capacitor charges
    // at 1 A, i.e. 1 V/ms, instead of drawing a huge spike.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 12.0), ("resistance", 0.0)],
    );
    let hs = s.add(
        BlockKind::HotSwap,
        "HS",
        &[
            ("ron", 0.01),
            ("ilimit", 1.0),
            ("ramp", 100e-6),
            ("uvlo", 4.0),
        ],
    );
    let cap = s.add(
        BlockKind::Load,
        "C",
        &[("power", 0.0), ("capacitance", 1e-3)],
    );
    s.wire(src, hs);
    s.wire(hs, cap);
    let r = s.tran(&TranConfig {
        t_stop: 20e-3,
        t_step: 100e-6,
        startup_ramp: Some(1e-6),
        use_profiles: false,
    });
    let peak = r
        .points
        .iter()
        .filter_map(|p| p.blocks[&hs].i_in)
        .fold(0.0f64, |m, i| m.max(i.abs()));
    assert!(
        peak > 0.9 && peak < 1.05,
        "inrush is held at the limit: {peak}"
    );
    // Charging at 1 A: about 1 V per millisecond (after the gate is open).
    let v5 = at(&r, 5e-3, |p| p.blocks[&cap].v_in);
    assert!((v5 - 5.0).abs() < 0.4, "{v5}");
    let v10 = at(&r, 10e-3, |p| p.blocks[&cap].v_in);
    assert!((v10 - v5 - 5.0).abs() < 0.2, "{v10} {v5}");
    // And it ends up charged: the capacitor reaches the input voltage.
    let end = at(&r, 20e-3, |p| p.blocks[&cap].v_in);
    assert!(end > 11.5, "{end}");
}

// ---- custom blocks

impl Scheme {
    fn custom(
        &mut self,
        name: &str,
        params: &[(&str, f64)],
        model: voltaris_model::CustomModel,
    ) -> Uuid {
        self.custom_with_ports(name, None, params, model)
    }

    /// `ports` replaces the default `in` and `out`.
    fn custom_with_ports(
        &mut self,
        name: &str,
        ports: Option<Vec<voltaris_model::Port>>,
        params: &[(&str, f64)],
        model: voltaris_model::CustomModel,
    ) -> Uuid {
        let mut block = Block::new(BlockKind::Custom, name);
        if let Some(ports) = ports {
            block.ports = ports;
        }
        let id = block.id;
        self.doc
            .apply(Op::AddBlock {
                block,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .unwrap();
        self.doc
            .apply(Op::SetCustom {
                id,
                custom: Some(model),
                params: params.iter().map(|(k, v)| ((*k).into(), *v)).collect(),
            })
            .unwrap();
        id
    }
}

fn converter_model() -> voltaris_model::CustomModel {
    use voltaris_model::{CustomModel, Definition, Table};
    let def = |name: &str, formula: &str| Definition {
        name: name.into(),
        formula: formula.into(),
    };
    CustomModel {
        defs: vec![
            def("vref", "vset * min(1, max(V_in, 0) / 0.5)"),
            def("iout", "max((vref - V_out) / rout, 0)"),
            def("eta", "eta_table(iout, V_in)"),
        ],
        currents: [
            (
                "in".to_owned(),
                "iout * V_out / (eta * max(V_in, 0.1))".to_owned(),
            ),
            ("out".to_owned(), "(V_out - vref) / rout".to_owned()),
        ]
        .into(),
        tables: [(
            "eta_table".to_owned(),
            // iout 0..1 A across, Vin 12 V and 24 V down
            Table {
                xs: vec![0.0, 1.0],
                ys: vec![12.0, 24.0],
                values: vec![0.7, 0.9, 0.8, 1.0],
            },
        )]
        .into(),
    }
}

#[test]
fn a_custom_converter_with_a_table_matches_the_built_in_one() {
    let mut custom = Scheme::new();
    let src = custom.add(
        BlockKind::Source,
        "S",
        &[("voltage", 18.0), ("resistance", 0.0)],
    );
    let conv = custom.custom("B", &[("vset", 5.0), ("rout", 0.001)], converter_model());
    let load = custom.add(BlockKind::Load, "L", &[("power", 2.5)]);
    custom.wire(src, conv);
    custom.wire(conv, load);
    let c = custom.run();
    let custom_conv = conv;

    let mut built_in = Scheme::new();
    let src = built_in.add(
        BlockKind::Source,
        "S",
        &[("voltage", 18.0), ("resistance", 0.0)],
    );
    let conv = built_in.add(BlockKind::Converter, "B", &[("vout", 5.0), ("rout", 0.001)]);
    let load = built_in.add(BlockKind::Load, "L", &[("power", 2.5)]);
    built_in.curves(
        conv,
        vec![
            (24.0, vec![(0.0, 0.8), (1.0, 1.0)]),
            (12.0, vec![(0.0, 0.7), (1.0, 0.9)]),
        ],
    );
    built_in.wire(src, conv);
    built_in.wire(conv, load);
    let b = built_in.run();

    let (x, y) = (&c.blocks[&custom_conv], &b.blocks[&conv]);
    close(x.i_out, y.i_out.unwrap(), 1e-4);
    close(x.p_in, y.p_in.unwrap(), 1e-4);
    close(x.eta, 0.85, 2e-3);
    close(Some(c.summary.p_loads), b.summary.p_loads, 1e-4);
    close(Some(c.summary.eta.unwrap()), b.summary.eta.unwrap(), 1e-4);
}

#[test]
fn a_custom_load_follows_its_table() {
    use voltaris_model::{CustomModel, Table};
    // The load draws 1 A at 4 V, 2 A at 8 V and holds the ends outside: at 5 V it draws 1.25 A.
    let model = CustomModel {
        currents: [("in".to_owned(), "draw(V_in)".to_owned())].into(),
        tables: [(
            "draw".to_owned(),
            Table {
                xs: vec![4.0, 8.0],
                ys: vec![],
                values: vec![1.0, 2.0],
            },
        )]
        .into(),
        ..CustomModel::default()
    };
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 5.0), ("resistance", 0.0)],
    );
    let load = s.custom_with_ports(
        "L",
        Some(vec![voltaris_model::Port {
            name: "in".into(),
            direction: voltaris_model::PortDirection::In,
        }]),
        &[],
        model,
    );
    s.wire(src, load);
    let r = s.run();
    close(r.blocks[&load].i_in, 1.25, 1e-3);
    close(Some(r.summary.p_loads), 5.0 * 1.25, 1e-3);
}

#[test]
fn a_broken_custom_model_is_reported_and_nothing_is_simulated() {
    use voltaris_model::CustomModel;
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "S", &[("voltage", 5.0)]);
    let load = s.add(BlockKind::Custom, "L", &[]);
    s.wire(src, load);
    let r = op_of(s.doc.project());
    assert!(r
        .diagnostics
        .iter()
        .any(|d| d.code == DiagCode::CustomModelInvalid && d.block == Some(load)));
    // A model that reads a name nobody defined is refused when it is set.
    let bad = CustomModel {
        currents: [("in".to_owned(), "nope * V_in".to_owned())].into(),
        ..CustomModel::default()
    };
    assert!(s
        .doc
        .apply(Op::SetCustom {
            id: load,
            custom: Some(bad),
            params: Default::default(),
        })
        .is_err());
}

fn switch(s: &mut Scheme, id: Uuid, on: bool) {
    s.doc.apply(Op::SetEnabled { id, enabled: on }).unwrap();
}

#[test]
fn a_switched_off_converter_is_open_and_the_rest_keeps_working() {
    // Two converters feed one load; one is switched off and the other carries everything.
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "S", &[("voltage", 12.0)]);
    let a = s.add(BlockKind::Converter, "A", &[("vout", 5.0)]);
    let b = s.add(BlockKind::Converter, "B", &[("vout", 5.0)]);
    let load = s.add(BlockKind::Load, "L", &[("power", 5.0)]);
    for c in [a, b] {
        s.wire(src, c);
        s.wire(c, load);
    }
    let before = s.run();
    close(
        before.blocks[&a].i_out,
        before.blocks[&b].i_out.unwrap(),
        1e-3,
    );
    switch(&mut s, b, false);
    let r = s.run();
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    assert!(r.blocks[&b].off && !r.blocks[&a].off);
    assert_eq!(r.blocks[&b].i_out, Some(0.0));
    assert_eq!(r.blocks[&b].i_in, Some(0.0));
    close(r.blocks[&load].p_in, 5.0, 1e-3);
    close(r.blocks[&a].i_out, 1.0, 2e-2);
}

#[test]
fn a_dead_branch_is_a_warning_not_a_failure() {
    // The only converter is off: the load gets nothing, the source and the rest stay valid.
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "S", &[("voltage", 12.0)]);
    let conv = s.add(BlockKind::Converter, "C", &[("vout", 5.0)]);
    let load = s.add(BlockKind::Load, "L", &[("power", 5.0)]);
    let other = s.add(BlockKind::Load, "Other", &[("power", 2.0)]);
    s.wire(src, conv);
    s.wire(conv, load);
    s.wire(src, other);
    switch(&mut s, conv, false);
    let r = s.run();
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    assert!(r.blocks[&load].v_in.unwrap() < 0.01);
    close(r.blocks[&other].p_in, 2.0, 1e-3);
    close(r.blocks[&src].i_out, 2.0 / 12.0, 1e-2);
    switch(&mut s, conv, true);
    let r = s.run();
    assert!(!r.has_errors() && !r.blocks[&conv].off);
    close(r.blocks[&load].p_in, 5.0, 1e-3);
}

#[test]
fn switched_off_source_hot_swap_and_load_are_open() {
    let mut s = Scheme::new();
    let main = s.add(BlockKind::Source, "Main", &[("voltage", 12.0)]);
    let spare = s.add(BlockKind::Source, "Spare", &[("voltage", 12.0)]);
    let hs = s.add(BlockKind::HotSwap, "HS", &[]);
    let load = s.add(BlockKind::Load, "L", &[("power", 6.0)]);
    let idle = s.add(BlockKind::Load, "Idle", &[("power", 6.0)]);
    s.wire(main, hs);
    s.wire(hs, load);
    s.wire(spare, load);
    s.wire(spare, idle);
    switch(&mut s, spare, false);
    switch(&mut s, idle, false);
    let r = s.run();
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    assert!(r.blocks[&spare].off && r.blocks[&idle].off);
    close(r.blocks[&main].i_out, 0.5, 1e-2);
    switch(&mut s, hs, false);
    let r = s.run();
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    // Only the leak of the net is left.
    assert!(r.blocks[&main].i_out.unwrap().abs() < 1e-6);
}

#[test]
fn everything_off_still_calculates() {
    let mut s = Scheme::new();
    let src = s.add(BlockKind::Source, "S", &[]);
    let load = s.add(BlockKind::Load, "L", &[]);
    s.wire(src, load);
    switch(&mut s, src, false);
    switch(&mut s, load, false);
    let r = s.run();
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    assert!(r.blocks.values().all(|b| b.off));
}

#[test]
fn a_junction_joins_many_wires_into_one_net() {
    // Two sources and three loads all meet in one junction.
    let mut s = Scheme::new();
    let a = s.add(
        BlockKind::Source,
        "A",
        &[("voltage", 12.0), ("resistance", 0.1)],
    );
    let b = s.add(
        BlockKind::Source,
        "B",
        &[("voltage", 12.0), ("resistance", 0.1)],
    );
    let j = s.add(BlockKind::Junction, "J", &[]);
    let loads: Vec<_> = (0..3)
        .map(|k| s.add(BlockKind::Load, &format!("L{k}"), &[("power", 6.0)]))
        .collect();
    s.wire(a, j);
    s.wire(b, j);
    for &l in &loads {
        s.doc
            .apply(Op::Connect {
                wire: Wire {
                    id: Uuid::new_v4(),
                    bend: None,
                    from: PortRef {
                        block: j,
                        port: "out".into(),
                    },
                    to: PortRef {
                        block: l,
                        port: "in".into(),
                    },
                },
            })
            .unwrap();
    }
    let r = s.run();
    assert!(
        !r.has_errors() && r.diagnostics.is_empty(),
        "{:?}",
        r.diagnostics
    );
    // 18 W from two equal 0.1 ohm sources: the loads all see the same voltage.
    let v = r.blocks[&loads[0]].v_in;
    assert!(loads.iter().all(|l| r.blocks[l].v_in == v));
    close(r.blocks[&a].i_out, r.blocks[&b].i_out.unwrap(), 1e-6);
    assert!(!r.blocks.contains_key(&j));
}

#[test]
fn switching_off_a_block_in_a_long_chain_turns_off_what_follows() {
    // 60 converters in a row and a load. A block in the middle is switched off: everything after
    // it has nothing behind its input. That used to stop the solver; now the chain after the
    // block is left out, the load is reported, and the part before it is calculated.
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[("voltage", 24.0), ("resistance", 0.001)],
    );
    let mut prev = src;
    let mut chain = Vec::new();
    for i in 0..60 {
        let c = s.add(
            BlockKind::Converter,
            &format!("C{i}"),
            &[("vout", 24.0), ("rout", 0.005), ("efficiency", 0.99)],
        );
        s.wire(prev, c);
        chain.push(c);
        prev = c;
    }
    let load = s.add(BlockKind::Load, "L", &[("power", 10.0)]);
    s.wire(prev, load);
    let up = s.run();
    close(up.blocks[&load].p_in, 10.0, 1e-3);

    s.doc
        .apply(Op::SetEnabled {
            id: chain[30],
            enabled: false,
        })
        .unwrap();
    let r = op_of(s.doc.project());
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    // The load is told about, not calculated; the blocks after the switched-off one are off.
    assert!(r
        .diagnostics
        .iter()
        .any(|d| d.code == DiagCode::LoadNotSupplied && d.block == Some(load)));
    assert!(r.blocks[&chain[30]].off);
    assert!(r.blocks[&chain[45]].off);
    // The part before the switch-off still works: its last block carries nothing.
    assert!(r.blocks[&chain[10]].v_out.unwrap() > 20.0);
    // Switched on again, it is as before.
    s.doc
        .apply(Op::SetEnabled {
            id: chain[30],
            enabled: true,
        })
        .unwrap();
    close(s.run().blocks[&load].p_in, 10.0, 1e-3);
}

#[test]
fn a_custom_source_feeds_what_is_behind_it() {
    let mut s = Scheme::new();
    let mut src = Block::new(BlockKind::Custom, "Custom source");
    src.ports = vec![voltaris_model::Port {
        name: "out".into(),
        direction: voltaris_model::PortDirection::Out,
    }];
    let src_id = src.id;
    s.doc
        .apply(Op::AddBlock {
            block: src,
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
    let load = s.add(BlockKind::Load, "L", &[]);
    s.wire(src_id, load);
    let (loads, others) = unsupplied(s.doc.project());
    assert!(
        loads.is_empty() && others.is_empty(),
        "{loads:?} {others:?}"
    );
}

#[test]
fn a_sweep_counts_its_cases_by_one_rule() {
    use crate::runs::{Sweep, SweepAxis, SweepError, MAX_CASES};
    let axis = |key: &str, start: f64, stop: f64, step: f64| SweepAxis {
        block: Uuid::nil(),
        key: key.into(),
        start,
        stop,
        step,
    };
    let sweep = |axes: Vec<SweepAxis>| Sweep { axes };
    // 0, 0.5, …, 2 is five points; the end point counts although 0.5 is not exact in sums.
    assert_eq!(sweep(vec![axis("a", 0.0, 2.0, 0.5)]).case_count(), Ok(5));
    assert_eq!(
        sweep(vec![axis("a", 0.0, 2.0, 0.5), axis("b", 1.0, 3.0, 1.0)]).case_count(),
        Ok(15)
    );
    assert_eq!(sweep(vec![]).case_count(), Err(SweepError::NoAxes));
    assert_eq!(
        sweep(vec![axis("a", 0.0, 1.0, 0.0)]).case_count(),
        Err(SweepError::BadRange(0))
    );
    assert_eq!(
        sweep(vec![axis("a", 0.0, 1.0, 1.0), axis("a", 0.0, 1.0, 1.0)]).case_count(),
        Err(SweepError::DuplicateAxis(1))
    );
    let wide = (MAX_CASES as f64).sqrt() as usize + 2;
    assert_eq!(
        sweep(vec![
            axis("a", 0.0, wide as f64, 1.0),
            axis("b", 0.0, wide as f64, 1.0)
        ])
        .case_count(),
        Err(SweepError::TooManyCases)
    );
}
