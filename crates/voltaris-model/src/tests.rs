use std::collections::BTreeMap;

use super::*;

fn origin() -> Pos {
    Pos { x: 0.0, y: 0.0 }
}

fn wire(from: &Block, to: &Block) -> Wire {
    Wire {
        id: Uuid::new_v4(),
        bend: None,
        from: PortRef {
            block: from.id,
            port: "out".into(),
        },
        to: PortRef {
            block: to.id,
            port: "in".into(),
        },
    }
}

fn sample() -> (Document, Block, Block) {
    let src = Block::new(BlockKind::Source, "Battery");
    let load = Block::new(BlockKind::Load, "MCU");
    let mut doc = Document::default();
    for b in [&src, &load] {
        doc.apply(Op::AddBlock {
            block: b.clone(),
            pos: origin(),
        })
        .unwrap();
    }
    doc.apply(Op::Connect {
        wire: wire(&src, &load),
    })
    .unwrap();
    (doc, src, load)
}

#[test]
fn port_direction_is_comparable() {
    assert_ne!(PortDirection::In, PortDirection::Out);
}

#[test]
fn undo_redo_roundtrip() {
    let (mut doc, ..) = sample();
    let full = doc.project().clone();
    while doc.can_undo() {
        doc.undo().unwrap();
    }
    assert_eq!(*doc.project(), Project::default());
    while doc.can_redo() {
        doc.redo().unwrap();
    }
    assert_eq!(*doc.project(), full);
}

#[test]
fn remove_block_takes_wires_and_undo_restores_them() {
    let (mut doc, src, _) = sample();
    let before = doc.project().clone();
    doc.apply(Op::RemoveBlock { id: src.id }).unwrap();
    assert!(doc.project().wires.is_empty());
    assert_eq!(doc.project().blocks.len(), 1);
    doc.undo().unwrap();
    assert_eq!(*doc.project(), before);
}

#[test]
fn set_param_and_rename_are_reversible() {
    let (mut doc, src, _) = sample();
    doc.apply(Op::SetParam {
        id: src.id,
        key: "voltage".into(),
        value: 24.0,
    })
    .unwrap();
    doc.apply(Op::Rename {
        id: src.id,
        name: "Main".into(),
    })
    .unwrap();
    let b = doc.project().block(src.id).unwrap();
    assert_eq!((b.params["voltage"], b.name.as_str()), (24.0, "Main"));
    doc.undo().unwrap();
    doc.undo().unwrap();
    let b = doc.project().block(src.id).unwrap();
    assert_eq!((b.params["voltage"], b.name.as_str()), (12.0, "Battery"));
}

#[test]
fn rejects_invalid_edits_without_changing_the_project() {
    let (mut doc, src, load) = sample();
    let before = doc.project().clone();
    let reversed = Wire {
        id: Uuid::new_v4(),
        bend: None,
        from: PortRef {
            block: load.id,
            port: "in".into(),
        },
        to: PortRef {
            block: src.id,
            port: "out".into(),
        },
    };
    assert_eq!(
        doc.apply(Op::Connect { wire: reversed }),
        Err(ModelError::BadDirection)
    );
    assert_eq!(
        doc.apply(Op::Connect {
            wire: wire(&src, &load)
        }),
        Err(ModelError::DuplicateWire)
    );
    assert_eq!(
        doc.apply(Op::SetParam {
            id: src.id,
            key: "voltage".into(),
            value: f64::NAN
        }),
        Err(ModelError::InvalidValue)
    );
    assert_eq!(
        doc.apply(Op::SetParam {
            id: src.id,
            key: "nope".into(),
            value: 1.0
        }),
        Err(ModelError::UnknownParam("nope".into()))
    );
    assert_eq!(*doc.project(), before);
}

#[test]
fn curves_are_validated_sorted_and_reversible() {
    let (mut doc, src, _) = sample();
    let curve = |vin, pts: &[(f64, f64)]| EfficiencyCurve {
        vin,
        points: pts
            .iter()
            .map(|&(iout, eta)| EfficiencyPoint { iout, eta })
            .collect(),
    };
    doc.apply(Op::SetCurves {
        id: src.id,
        curves: vec![
            curve(24.0, &[(0.1, 0.8)]),
            curve(12.0, &[(0.1, 0.9), (1.0, 0.95)]),
        ],
    })
    .unwrap();
    let vins: Vec<f64> = doc
        .project()
        .block(src.id)
        .unwrap()
        .curves
        .iter()
        .map(|c| c.vin)
        .collect();
    assert_eq!(vins, [12.0, 24.0]);
    for bad in [
        vec![curve(12.0, &[(1.0, 0.9), (0.5, 0.9)])],
        vec![curve(12.0, &[(1.0, 1.2)])],
        vec![curve(12.0, &[(1.0, 0.9)]), curve(12.0, &[(1.0, 0.9)])],
        vec![curve(12.0, &[])],
    ] {
        assert_eq!(
            doc.apply(Op::SetCurves {
                id: src.id,
                curves: bad
            }),
            Err(ModelError::InvalidCurves)
        );
    }
    doc.undo().unwrap();
    assert!(doc.project().block(src.id).unwrap().curves.is_empty());
}

#[test]
fn formula_limit_and_range_ops_validate_and_undo() {
    let (mut doc, src, _) = sample();
    let id = src.id;
    let formula = |f: Option<&str>| Op::SetFormula {
        id,
        key: "voltage".into(),
        formula: f.map(Into::into),
    };
    doc.apply(formula(Some("vbat * 2"))).unwrap();
    assert_eq!(
        doc.project().block(id).unwrap().formulas["voltage"],
        "vbat * 2"
    );
    assert!(matches!(
        doc.apply(formula(Some("1 +"))),
        Err(ModelError::BadFormula(_))
    ));
    assert!(matches!(
        doc.apply(Op::SetFormula {
            id,
            key: "nope".into(),
            formula: Some("1".into())
        }),
        Err(ModelError::UnknownParam(_))
    ));
    doc.apply(Op::SetLimit {
        id,
        key: "i_out_max".into(),
        value: Some(5.0),
    })
    .unwrap();
    assert!(matches!(
        doc.apply(Op::SetLimit {
            id,
            key: "nope".into(),
            value: Some(1.0)
        }),
        Err(ModelError::UnknownLimit(_))
    ));
    doc.apply(Op::SetRange {
        id,
        key: "voltage".into(),
        range: Some(Range {
            min: 10.0,
            max: 14.4,
        }),
    })
    .unwrap();
    assert_eq!(
        doc.apply(Op::SetRange {
            id,
            key: "voltage".into(),
            range: Some(Range { min: 5.0, max: 1.0 })
        }),
        Err(ModelError::BadRange)
    );
    doc.undo().unwrap();
    doc.undo().unwrap();
    doc.undo().unwrap();
    let b = doc.project().block(id).unwrap();
    assert!(b.formulas.is_empty() && b.limits.is_empty() && b.ranges.is_empty());
}

#[test]
fn a_limit_formula_and_a_number_replace_each_other_reversibly() {
    let (mut doc, src, _) = sample();
    let id = src.id;
    doc.apply(Op::SetLimit {
        id,
        key: "i_out_max".into(),
        value: Some(5.0),
    })
    .unwrap();
    doc.apply(Op::SetLimitFormula {
        id,
        key: "i_out_max".into(),
        formula: Some("rlim".into()),
    })
    .unwrap();
    let b = doc.project().block(id).unwrap();
    assert_eq!(b.limit_formulas["i_out_max"], "rlim");
    assert_eq!(b.limits["i_out_max"], 5.0);

    // A number owns the key; undo brings the formula and the old number back.
    doc.apply(Op::SetLimit {
        id,
        key: "i_out_max".into(),
        value: Some(3.0),
    })
    .unwrap();
    let b = doc.project().block(id).unwrap();
    assert!(b.limit_formulas.is_empty());
    assert_eq!(b.limits["i_out_max"], 3.0);
    doc.undo().unwrap();
    let b = doc.project().block(id).unwrap();
    assert_eq!(b.limit_formulas["i_out_max"], "rlim");
    assert_eq!(b.limits["i_out_max"], 5.0);
}

#[test]
fn a_load_count_is_a_positive_whole_number() {
    let (mut doc, _, load) = sample();
    for bad in [0.0, 0.5, 2.5, -1.0] {
        assert_eq!(
            doc.apply(Op::SetParam {
                id: load.id,
                key: "count".into(),
                value: bad,
            }),
            Err(ModelError::InvalidValue),
            "{bad}"
        );
    }
    doc.apply(Op::SetParam {
        id: load.id,
        key: "count".into(),
        value: 6.0,
    })
    .unwrap();
    assert_eq!(doc.project().block(load.id).unwrap().parallel_count(), 6.0);
}

#[test]
fn diode_points_fit_the_exponential_law() {
    let vt = 0.025_852;
    // The same curve as vf = 0.7 V at 1 A with n = 1.
    let points = [
        DiodePoint {
            current: 0.01,
            voltage: 0.7 - vt * 100.0_f64.ln(),
        },
        DiodePoint {
            current: 1.0,
            voltage: 0.7,
        },
    ];
    let (is, n) = diode_fit(&points, vt).unwrap();
    assert!((n - 1.0).abs() < 1e-9, "{n}");
    assert!((n * vt * (1.0 / is).ln() - 0.7).abs() < 1e-9);
    // More points on the same curve change nothing.
    let more = [
        points[0],
        DiodePoint {
            current: 0.1,
            voltage: 0.7 - vt * 10.0_f64.ln(),
        },
        points[1],
    ];
    let (_, n) = diode_fit(&more, vt).unwrap();
    assert!((n - 1.0).abs() < 1e-9, "{n}");
    // Junk cannot define a curve.
    assert!(diode_fit(&[], vt).is_none());
    assert!(diode_fit(
        &[DiodePoint {
            current: 0.0,
            voltage: 0.7
        }],
        vt
    )
    .is_none());
    assert_eq!(
        validate_diode_points(&[
            DiodePoint {
                current: 1.0,
                voltage: 0.7
            },
            DiodePoint {
                current: 1.0,
                voltage: 0.8
            },
        ]),
        Err(ModelError::InvalidValue)
    );
}

#[test]
fn diode_points_are_sorted_and_reversible() {
    let (mut doc, ..) = sample();
    let mut d = Block::new(BlockKind::Oring, "D");
    d.id = Uuid::new_v4();
    doc.apply(Op::AddBlock {
        block: d.clone(),
        pos: origin(),
    })
    .unwrap();
    doc.apply(Op::SetDiodePoints {
        id: d.id,
        points: vec![
            DiodePoint {
                current: 1.0,
                voltage: 0.8,
            },
            DiodePoint {
                current: 0.1,
                voltage: 0.6,
            },
        ],
    })
    .unwrap();
    let points = &doc.project().block(d.id).unwrap().diode_points;
    assert_eq!(points[0].current, 0.1);
    doc.undo().unwrap();
    assert!(doc.project().block(d.id).unwrap().diode_points.is_empty());
}

#[test]
fn connector_pins_change_the_port_pairs_and_restore_removed_wires() {
    let mut doc = Document::default();
    let src = Block::new(BlockKind::Source, "S");
    let conn = Block::new(BlockKind::Connector, "X1");
    let id = conn.id;
    for b in [&src, &conn] {
        doc.apply(Op::AddBlock {
            block: b.clone(),
            pos: origin(),
        })
        .unwrap();
    }
    assert_eq!(conn.ports.len(), 4, "two pins make two in/out pairs");
    doc.apply(Op::Connect {
        wire: Wire {
            id: Uuid::new_v4(),
            bend: None,
            from: PortRef {
                block: src.id,
                port: "out".into(),
            },
            to: PortRef {
                block: id,
                port: "in2".into(),
            },
        },
    })
    .unwrap();

    // One pin: in2/out2 go, and the wire on in2 with them.
    doc.apply(Op::SetPins { id, pins: 1 }).unwrap();
    let b = doc.project().block(id).unwrap();
    assert_eq!(b.ports.len(), 2);
    assert_eq!(b.param("pins"), 1.0);
    assert!(doc.project().wires.is_empty());

    // Undo brings the ports and the wire back.
    doc.undo().unwrap();
    let b = doc.project().block(id).unwrap();
    assert_eq!(b.ports.len(), 4);
    assert_eq!(doc.project().wires.len(), 1);

    // The parameter takes the same path.
    doc.apply(Op::SetParam {
        id,
        key: "pins".into(),
        value: 3.0,
    })
    .unwrap();
    assert_eq!(doc.project().block(id).unwrap().ports.len(), 6);
}

#[test]
fn variables_are_validated_sorted_and_reversible() {
    let (mut doc, ..) = sample();
    let set = |name: &str, value: f64| Op::SetVariable {
        name: name.into(),
        var: Some(Variable {
            name: name.into(),
            value,
            unit: "V".into(),
            formula: None,
        }),
    };
    doc.apply(set("vcc", 3.3)).unwrap();
    doc.apply(set("vbat", 12.0)).unwrap();
    doc.apply(set("vcc", 5.0)).unwrap();
    let names: Vec<_> = doc
        .project()
        .variables
        .iter()
        .map(|v| (v.name.as_str(), v.value))
        .collect();
    assert_eq!(names, [("vbat", 12.0), ("vcc", 5.0)]);
    for bad in ["1x", "a b", "", "Vin", "min"] {
        assert!(
            matches!(doc.apply(set(bad, 1.0)), Err(ModelError::BadVariable(_))),
            "{bad}"
        );
    }
    assert_eq!(doc.apply(set("x", f64::NAN)), Err(ModelError::InvalidValue));
    doc.apply(Op::SetVariable {
        name: "vcc".into(),
        var: None,
    })
    .unwrap();
    assert_eq!(doc.project().variables.len(), 1);
    doc.undo().unwrap();
    assert_eq!(doc.project().variables[1].value, 5.0);
    doc.undo().unwrap();
    assert_eq!(doc.project().variables[1].value, 3.3);
}

#[test]
fn scenarios_apply_corner_values_and_drop_formulas() {
    let (mut doc, src, load) = sample();
    for (id, key, min, max) in [
        (src.id, "voltage", 10.0, 14.0),
        (load.id, "power", 0.5, 2.0),
    ] {
        doc.apply(Op::SetRange {
            id,
            key: key.into(),
            range: Some(Range { min, max }),
        })
        .unwrap();
    }
    doc.apply(Op::SetFormula {
        id: src.id,
        key: "voltage".into(),
        formula: Some("12".into()),
    })
    .unwrap();
    let scenario = Scenario {
        profiles: Vec::new(),
        switches: Vec::new(),
        id: Uuid::new_v4(),
        name: "Low input, high load".into(),
        picks: vec![
            ScenarioPick {
                block: src.id,
                key: "voltage".into(),
                pick: Pick::Min,
            },
            ScenarioPick {
                block: load.id,
                key: "power".into(),
                pick: Pick::Max,
            },
            // Dangling picks are skipped.
            ScenarioPick {
                block: Uuid::new_v4(),
                key: "x".into(),
                pick: Pick::Max,
            },
            ScenarioPick {
                block: load.id,
                key: "current".into(),
                pick: Pick::Max,
            },
        ],
    };
    doc.apply(Op::SetScenario {
        id: scenario.id,
        scenario: Some(scenario.clone()),
    })
    .unwrap();
    let eff = doc.project().with_scenario(&scenario);
    let s = eff.block(src.id).unwrap();
    assert_eq!(s.params["voltage"], 10.0);
    assert!(s.formulas.is_empty(), "the pick replaces the formula");
    assert_eq!(eff.block(load.id).unwrap().params["power"], 2.0);
    // The project itself is untouched.
    assert_eq!(doc.project().block(src.id).unwrap().params["voltage"], 12.0);
    doc.apply(Op::SetScenario {
        id: scenario.id,
        scenario: None,
    })
    .unwrap();
    assert!(doc.project().scenarios.is_empty());
    doc.undo().unwrap();
    assert_eq!(doc.project().scenarios, [scenario]);
    let unknown = Uuid::new_v4();
    assert_eq!(
        doc.apply(Op::SetScenario {
            id: unknown,
            scenario: None
        }),
        Err(ModelError::UnknownScenario(unknown))
    );
}

#[test]
fn components_instantiate_and_embed() {
    let mut c = Component {
        id: "user.buck-5v".into(),
        version: 1,
        name: BTreeMap::from([
            ("en".into(), "Buck 5 V".into()),
            ("ru".into(), "Понижающий 5 В".into()),
        ]),
        category: "Converters".into(),
        kind: BlockKind::Converter,
        params: BTreeMap::from([("vout".into(), 5.0), ("efficiency".into(), 0.93)]),
        formulas: BTreeMap::new(),
        limits: BTreeMap::from([("i_out_max".into(), 3.0)]),
        limit_formulas: BTreeMap::new(),
        ranges: BTreeMap::new(),
        curves: Vec::new(),
        diode_points: Vec::new(),
        custom: None,
        ports: Vec::new(),
        geometry: None,
        datasheet: None,
        note: None,
    };
    assert_eq!(c.display_name("ru"), "Понижающий 5 В");
    assert_eq!(c.display_name("eo"), "Buck 5 V");
    let b = c.instantiate("Buck 1");
    assert_eq!(b.kind, BlockKind::Converter);
    assert_eq!(b.params["efficiency"], 0.93);
    assert_eq!(
        b.params["rout"], 0.01,
        "kind defaults stay for unlisted parameters"
    );
    assert_eq!(b.limits["i_out_max"], 3.0);
    assert_eq!(b.component, Some(c.reference()));

    let (mut doc, ..) = sample();
    doc.apply(Op::SetComponent {
        component: c.clone(),
    })
    .unwrap();
    c.version = 2;
    doc.apply(Op::SetComponent {
        component: c.clone(),
    })
    .unwrap();
    assert_eq!(doc.project().components.len(), 2);
    doc.apply(Op::RemoveComponent {
        id: "user.buck-5v".into(),
        version: 1,
    })
    .unwrap();
    doc.undo().unwrap();
    assert_eq!(doc.project().components.len(), 2);
    doc.undo().unwrap();
    doc.undo().unwrap();
    assert!(doc.project().components.is_empty());
    c.name.remove("en");
    assert_eq!(
        doc.apply(Op::SetComponent { component: c }),
        Err(ModelError::BadComponent)
    );
}

fn profile(shape: ProfileShape) -> LoadProfile {
    LoadProfile {
        id: Uuid::new_v4(),
        name: "p".into(),
        quantity: ProfileQuantity::Power,
        shape,
    }
}

#[test]
fn profile_ops_validate_and_undo() {
    let (mut doc, _, load) = sample();
    let p = profile(ProfileShape::Constant { value: 2.0 });
    doc.apply(Op::SetProfile {
        id: p.id,
        profile: Some(p.clone()),
    })
    .unwrap();
    doc.apply(Op::SetBlockProfile {
        id: load.id,
        profile: Some(p.id),
    })
    .unwrap();
    assert_eq!(doc.project().block(load.id).unwrap().profile, Some(p.id));

    let ghost = Uuid::new_v4();
    assert_eq!(
        doc.apply(Op::SetBlockProfile {
            id: load.id,
            profile: Some(ghost)
        }),
        Err(ModelError::UnknownProfile(ghost))
    );
    let bad = profile(ProfileShape::Constant { value: -1.0 });
    assert_eq!(
        doc.apply(Op::SetProfile {
            id: bad.id,
            profile: Some(bad)
        }),
        Err(ModelError::BadProfile)
    );
    assert_eq!(
        doc.apply(Op::SetProfile {
            id: ghost,
            profile: None
        }),
        Err(ModelError::UnknownProfile(ghost))
    );
    doc.undo().unwrap();
    doc.undo().unwrap();
    assert!(doc.project().profiles.is_empty());
    assert_eq!(doc.project().block(load.id).unwrap().profile, None);
}

#[test]
fn timeline_samples_both_sides_of_jumps_and_applies_profile_values() {
    let (mut doc, src, load) = sample();
    // 1 W until t = 2 s, then 5 W until t = 4 s.
    let p = LoadProfile {
        id: Uuid::new_v4(),
        name: "step".into(),
        quantity: ProfileQuantity::Power,
        shape: ProfileShape::Table {
            points: vec![
                ProfilePoint { t: 0.0, value: 1.0 },
                ProfilePoint { t: 2.0, value: 5.0 },
            ],
            interpolation: Interpolation::Step,
        },
    };
    doc.apply(Op::SetProfile {
        id: p.id,
        profile: Some(p.clone()),
    })
    .unwrap();
    doc.apply(Op::SetBlockProfile {
        id: load.id,
        profile: Some(p.id),
    })
    .unwrap();
    let project = doc.project();
    assert_eq!(project.suggested_horizon(), Some(2.0));
    let samples = project.timeline(4.0, 100).unwrap();
    let times: Vec<(f64, bool)> = samples.iter().map(|s| (s.t, s.after)).collect();
    assert_eq!(times, [(0.0, true), (2.0, false), (2.0, true), (4.0, true)]);
    let waves = project.waveforms(4.0).unwrap();
    let power = |s| project.at_time(s, &waves).block(load.id).unwrap().params["power"];
    assert_eq!(
        samples.iter().map(|s| power(*s)).collect::<Vec<_>>(),
        [1.0, 1.0, 5.0, 5.0]
    );
    // The source is not a load: a profile on it changes nothing.
    let mut other = project.clone();
    other
        .blocks
        .iter_mut()
        .find(|b| b.id == src.id)
        .unwrap()
        .profile = Some(p.id);
    assert!(other
        .waveforms(4.0)
        .unwrap()
        .iter()
        .all(|(id, _)| *id == load.id));
    // Too many samples are refused.
    assert!(project.timeline(4.0, 3).is_err());
}

#[test]
fn a_slope_adds_an_even_grid_and_scenarios_swap_profiles() {
    let (mut doc, _, load) = sample();
    let ramp = LoadProfile {
        id: Uuid::new_v4(),
        name: "ramp".into(),
        quantity: ProfileQuantity::Current,
        shape: ProfileShape::Table {
            points: vec![
                ProfilePoint { t: 0.0, value: 0.0 },
                ProfilePoint {
                    t: 10.0,
                    value: 1.0,
                },
            ],
            interpolation: Interpolation::Linear,
        },
    };
    doc.apply(Op::SetProfile {
        id: ramp.id,
        profile: Some(ramp.clone()),
    })
    .unwrap();
    let scenario = Scenario {
        id: Uuid::new_v4(),
        name: "Ramp".into(),
        picks: Vec::new(),
        profiles: vec![ScenarioProfile {
            block: load.id,
            profile: Some(ramp.id),
        }],
        switches: Vec::new(),
    };
    let project = doc.project().with_scenario(&scenario);
    assert_eq!(project.block(load.id).unwrap().profile, Some(ramp.id));
    assert_eq!(doc.project().block(load.id).unwrap().profile, None);
    let samples = project.timeline(10.0, 1000).unwrap();
    assert_eq!(samples.len(), 101);
    let waves = project.waveforms(10.0).unwrap();
    let mid = project.at_time(
        TimelineSample {
            t: 5.0,
            after: true,
        },
        &waves,
    );
    assert_eq!(mid.block(load.id).unwrap().params["current"], 0.5);
}

fn chart(w: f64, h: f64) -> ChartWidget {
    ChartWidget {
        id: Uuid::new_v4(),
        title: "Power".into(),
        source: ChartSource::Timeline,
        unit: ChartUnit::W,
        series: vec![ChartSeriesRef {
            block: None,
            quantity: Quantity::PLoads,
        }],
        width: w,
        height: h,
    }
}

#[test]
fn chart_widgets_are_added_moved_resized_and_removed_with_undo() {
    let (mut doc, ..) = sample();
    let c = chart(320.0, 200.0);
    let at = Pos { x: 40.0, y: 60.0 };
    doc.apply(Op::SetChart {
        id: c.id,
        chart: Some(c.clone()),
        pos: Some(at),
    })
    .unwrap();
    assert_eq!(doc.project().charts, std::slice::from_ref(&c));
    assert_eq!(doc.project().layout[&c.id], at);

    // A chart is moved like a block.
    let to = Pos { x: 500.0, y: 10.0 };
    doc.apply(Op::MoveBlock { id: c.id, pos: to }).unwrap();
    assert_eq!(doc.project().layout[&c.id], to);

    // Resizing from the top-left corner changes size and position together.
    let bigger = ChartWidget {
        width: 400.0,
        ..c.clone()
    };
    doc.apply(Op::SetChart {
        id: c.id,
        chart: Some(bigger.clone()),
        pos: Some(Pos { x: 480.0, y: 10.0 }),
    })
    .unwrap();
    assert_eq!(doc.project().charts[0].width, 400.0);
    doc.undo().unwrap();
    assert_eq!(doc.project().charts[0].width, 320.0);
    assert_eq!(
        doc.project().layout[&c.id],
        to,
        "undo restores the position too"
    );

    doc.apply(Op::SetChart {
        id: c.id,
        chart: None,
        pos: None,
    })
    .unwrap();
    assert!(doc.project().charts.is_empty() && !doc.project().layout.contains_key(&c.id));
    doc.undo().unwrap();
    assert_eq!(
        doc.project().layout[&c.id],
        to,
        "a deleted chart comes back in place"
    );
}

#[test]
fn undoing_and_redoing_an_added_chart_keeps_its_position() {
    let (mut doc, ..) = sample();
    let c = chart(300.0, 180.0);
    let at = Pos { x: 7.0, y: 9.0 };
    doc.apply(Op::SetChart {
        id: c.id,
        chart: Some(c.clone()),
        pos: Some(at),
    })
    .unwrap();
    doc.undo().unwrap();
    assert!(doc.project().charts.is_empty());
    assert!(
        !doc.project().layout.contains_key(&c.id),
        "no layout entry is left behind"
    );
    doc.redo().unwrap();
    assert_eq!(doc.project().layout[&c.id], at);
    assert_eq!(doc.project().charts, [c]);
}

#[test]
fn chart_limits_are_enforced() {
    let (mut doc, ..) = sample();
    for bad in [
        chart(10.0, 200.0),
        chart(200.0, 9999.0),
        chart(f64::NAN, 200.0),
    ] {
        assert_eq!(
            doc.apply(Op::SetChart {
                id: bad.id,
                chart: Some(bad),
                pos: None
            }),
            Err(ModelError::BadChart)
        );
    }
    let mut many = chart(200.0, 200.0);
    many.series = vec![
        ChartSeriesRef {
            block: None,
            quantity: Quantity::PLoss
        };
        CHART_MAX_SERIES + 1
    ];
    assert_eq!(
        doc.apply(Op::SetChart {
            id: many.id,
            chart: Some(many),
            pos: None
        }),
        Err(ModelError::BadChart)
    );
    // A curve of another unit does not fit the axis.
    let mut wrong = chart(200.0, 200.0);
    wrong.series[0].quantity = Quantity::VIn;
    assert_eq!(
        doc.apply(Op::SetChart {
            id: wrong.id,
            chart: Some(wrong),
            pos: None
        }),
        Err(ModelError::BadChart)
    );
    let ghost = Uuid::new_v4();
    assert_eq!(
        doc.apply(Op::SetChart {
            id: ghost,
            chart: None,
            pos: None
        }),
        Err(ModelError::UnknownChart(ghost))
    );
    assert_eq!(
        doc.apply(Op::MoveBlock {
            id: ghost,
            pos: Pos { x: 0.0, y: 0.0 }
        }),
        Err(ModelError::UnknownBlock(ghost))
    );
}

fn table(blocks: Vec<Uuid>) -> TableWidget {
    TableWidget {
        id: Uuid::new_v4(),
        title: "Rails".into(),
        blocks,
        system: true,
        columns: vec![TableColumn::VIn, TableColumn::PIn, TableColumn::Eta],
        width: 420.0,
        height: 240.0,
    }
}

#[test]
fn table_widgets_work_like_charts_and_there_can_be_several() {
    let (mut doc, src, load) = sample();
    let (a, b) = (table(vec![src.id, load.id]), table(vec![load.id]));
    for (t, x) in [(&a, 10.0), (&b, 500.0)] {
        doc.apply(Op::SetTable {
            id: t.id,
            table: Some(t.clone()),
            pos: Some(Pos { x, y: 0.0 }),
        })
        .unwrap();
    }
    assert_eq!(doc.project().tables.len(), 2);
    doc.apply(Op::MoveBlock {
        id: a.id,
        pos: Pos { x: 99.0, y: 5.0 },
    })
    .unwrap();
    assert_eq!(doc.project().layout[&a.id].x, 99.0);
    // Change the rows and columns of one table only.
    let mut changed = a.clone();
    changed.columns.push(TableColumn::IOut);
    changed.blocks.reverse();
    doc.apply(Op::SetTable {
        id: a.id,
        table: Some(changed.clone()),
        pos: None,
    })
    .unwrap();
    assert!(doc.project().tables.contains(&changed) && doc.project().tables.contains(&b));
    doc.undo().unwrap();
    assert!(doc.project().tables.contains(&a));
    doc.apply(Op::SetTable {
        id: b.id,
        table: None,
        pos: None,
    })
    .unwrap();
    assert_eq!(doc.project().tables.len(), 1);
    assert!(!doc.project().layout.contains_key(&b.id));
    doc.undo().unwrap();
    assert_eq!(
        doc.project().layout[&b.id].x,
        500.0,
        "a deleted table comes back in place"
    );
}

#[test]
fn table_limits_are_enforced() {
    let (mut doc, src, _) = sample();
    let set = |doc: &mut Document, t: TableWidget| {
        doc.apply(Op::SetTable {
            id: t.id,
            table: Some(t),
            pos: Some(origin()),
        })
    };
    let unplaced = table(vec![src.id]);
    assert_eq!(
        doc.apply(Op::SetTable {
            id: unplaced.id,
            table: Some(unplaced),
            pos: None,
        }),
        Err(ModelError::BadTable),
        "a new table needs a place"
    );
    let mut bad = table(vec![src.id]);
    bad.columns = vec![TableColumn::VIn, TableColumn::VIn];
    assert_eq!(set(&mut doc, bad), Err(ModelError::BadTable));
    let mut bad = table(vec![src.id]);
    bad.columns = vec![
        TableColumn::VIn,
        TableColumn::VOut,
        TableColumn::IIn,
        TableColumn::IOut,
        TableColumn::PIn,
        TableColumn::POut,
        TableColumn::PLoss,
        TableColumn::Eta,
    ];
    assert!(
        set(&mut doc, bad.clone()).is_ok(),
        "eight columns are the most"
    );
    let mut many = table(vec![src.id; TABLE_MAX_BLOCKS + 1]);
    many.columns = vec![TableColumn::VIn];
    assert_eq!(set(&mut doc, many), Err(ModelError::BadTable));
    let mut tiny = table(vec![src.id]);
    tiny.width = 5.0;
    assert_eq!(set(&mut doc, tiny), Err(ModelError::BadTable));
    let ghost = Uuid::new_v4();
    assert_eq!(
        doc.apply(Op::SetTable {
            id: ghost,
            table: None,
            pos: None
        }),
        Err(ModelError::UnknownTable(ghost))
    );
}

fn text(body: &str) -> TextWidget {
    TextWidget {
        id: Uuid::new_v4(),
        text: body.into(),
        font_size: 14.0,
        width: 240.0,
        height: 100.0,
    }
}

#[test]
fn text_fields_are_edited_moved_and_removed_with_undo() {
    let (mut doc, ..) = sample();
    let (a, b) = (text("# Title\nBattery is {vbat}"), text("note"));
    for (t, x) in [(&a, 5.0), (&b, 300.0)] {
        doc.apply(Op::SetText {
            id: t.id,
            text: Some(t.clone()),
            pos: Some(Pos { x, y: 1.0 }),
        })
        .unwrap();
    }
    assert_eq!(doc.project().texts.len(), 2);
    doc.apply(Op::MoveBlock {
        id: b.id,
        pos: Pos { x: 7.0, y: 8.0 },
    })
    .unwrap();
    let edited = TextWidget {
        text: "**changed**".into(),
        font_size: 20.0,
        ..a.clone()
    };
    doc.apply(Op::SetText {
        id: a.id,
        text: Some(edited.clone()),
        pos: None,
    })
    .unwrap();
    assert!(doc.project().texts.contains(&edited));
    doc.undo().unwrap();
    assert!(doc.project().texts.contains(&a));
    doc.apply(Op::SetText {
        id: b.id,
        text: None,
        pos: None,
    })
    .unwrap();
    assert!(!doc.project().layout.contains_key(&b.id));
    doc.undo().unwrap();
    assert_eq!(
        doc.project().layout[&b.id].x,
        7.0,
        "a deleted field comes back in place"
    );
}

#[test]
fn text_limits_are_enforced() {
    let (mut doc, ..) = sample();
    let set = |doc: &mut Document, t: TextWidget| {
        doc.apply(Op::SetText {
            id: t.id,
            text: Some(t),
            pos: Some(origin()),
        })
    };
    let unplaced = text("a");
    assert_eq!(
        doc.apply(Op::SetText {
            id: unplaced.id,
            text: Some(unplaced),
            pos: None,
        }),
        Err(ModelError::BadText),
        "a new text field needs a place"
    );
    assert!(set(&mut doc, text(&"x".repeat(TEXT_MAX_BYTES))).is_ok());
    assert_eq!(
        set(&mut doc, text(&"x".repeat(TEXT_MAX_BYTES + 1))),
        Err(ModelError::BadText)
    );
    for size in [7.0, 73.0, f64::NAN] {
        let mut t = text("a");
        t.font_size = size;
        assert_eq!(set(&mut doc, t), Err(ModelError::BadText));
    }
    let mut small = text("a");
    small.width = 10.0; // below the 40 unit minimum
    assert_eq!(set(&mut doc, small), Err(ModelError::BadText));
    let ghost = Uuid::new_v4();
    assert_eq!(
        doc.apply(Op::SetText {
            id: ghost,
            text: None,
            pos: None
        }),
        Err(ModelError::UnknownText(ghost))
    );
}

fn page(title: &str) -> PageWidget {
    PageWidget {
        id: Uuid::new_v4(),
        title: title.into(),
        width: 420.0,
        height: 594.0,
    }
}

#[test]
fn pages_are_added_moved_resized_and_removed_with_undo() {
    let (mut doc, ..) = sample();
    let (a, b) = (page("Page 1"), page("Page 2"));
    for (g, x) in [(&a, 0.0), (&b, 500.0)] {
        doc.apply(Op::SetPage {
            id: g.id,
            page: Some(g.clone()),
            pos: Some(Pos { x, y: 0.0 }),
        })
        .unwrap();
    }
    assert_eq!(doc.project().pages.len(), 2);
    doc.apply(Op::MoveBlock {
        id: b.id,
        pos: Pos { x: 700.0, y: 40.0 },
    })
    .unwrap();
    let wide = PageWidget {
        title: "Summary".into(),
        width: 900.0,
        ..a.clone()
    };
    doc.apply(Op::SetPage {
        id: a.id,
        page: Some(wide.clone()),
        pos: None,
    })
    .unwrap();
    assert!(doc.project().pages.contains(&wide));
    doc.undo().unwrap();
    assert!(doc.project().pages.contains(&a));
    doc.apply(Op::SetPage {
        id: b.id,
        page: None,
        pos: None,
    })
    .unwrap();
    assert!(!doc.project().layout.contains_key(&b.id));
    doc.undo().unwrap();
    assert_eq!(
        doc.project().layout[&b.id].x,
        700.0,
        "a removed page comes back in place"
    );
}

#[test]
fn page_limits_are_enforced() {
    let (mut doc, ..) = sample();
    let set = |doc: &mut Document, g: PageWidget| {
        doc.apply(Op::SetPage {
            id: g.id,
            page: Some(g),
            pos: Some(origin()),
        })
    };
    let unplaced = page("a");
    assert_eq!(
        doc.apply(Op::SetPage {
            id: unplaced.id,
            page: Some(unplaced),
            pos: None,
        }),
        Err(ModelError::BadPage),
        "a new page needs a place"
    );
    assert!(set(&mut doc, page(&"x".repeat(PAGE_TITLE_MAX_BYTES))).is_ok());
    assert_eq!(
        set(&mut doc, page(&"x".repeat(PAGE_TITLE_MAX_BYTES + 1))),
        Err(ModelError::BadPage)
    );
    for (w, h) in [(10.0, 500.0), (500.0, 30_000.0), (f64::NAN, 500.0)] {
        let mut g = page("a");
        (g.width, g.height) = (w, h);
        assert_eq!(set(&mut doc, g), Err(ModelError::BadPage));
    }
    let ghost = Uuid::new_v4();
    assert_eq!(
        doc.apply(Op::SetPage {
            id: ghost,
            page: None,
            pos: None
        }),
        Err(ModelError::UnknownPage(ghost))
    );
}

#[test]
fn failed_batch_rolls_back() {
    let (mut doc, src, _) = sample();
    let before = doc.project().clone();
    let r = doc.apply(Op::Batch {
        ops: vec![
            Op::Rename {
                id: src.id,
                name: "X".into(),
            },
            Op::Disconnect { id: Uuid::new_v4() },
        ],
    });
    assert!(r.is_err());
    assert_eq!(*doc.project(), before);
}

#[test]
fn new_edit_clears_redo() {
    let (mut doc, src, _) = sample();
    doc.undo().unwrap();
    assert!(doc.can_redo());
    doc.apply(Op::Rename {
        id: src.id,
        name: "Y".into(),
    })
    .unwrap();
    assert!(!doc.can_redo());
}
#[test]
fn a_cable_geometry_sets_the_resistance_and_owns_it() {
    let cable = Block::new(BlockKind::Cable, "Bus");
    let mut doc = Document::default();
    doc.apply(Op::AddBlock {
        block: cable.clone(),
        pos: origin(),
    })
    .unwrap();
    doc.apply(Op::SetParam {
        id: cable.id,
        key: "resistance".into(),
        value: 0.123,
    })
    .unwrap();

    let g = Geometry {
        shape: CrossSection::Rect,
        length: 0.5,
        ..Geometry::default()
    };
    doc.apply(Op::SetGeometry {
        id: cable.id,
        geometry: Some(g.clone()),
    })
    .unwrap();
    let r = g.resistance();
    assert_eq!(doc.project().blocks[0].params["resistance"], r);

    // While there is a size, the resistance cannot be typed in or given a formula.
    for op in [
        Op::SetParam {
            id: cable.id,
            key: "resistance".into(),
            value: 1.0,
        },
        Op::SetFormula {
            id: cable.id,
            key: "resistance".into(),
            formula: Some("2".into()),
        },
    ] {
        assert_eq!(doc.apply(op), Err(ModelError::ResistanceFromGeometry));
    }

    // A longer cable has more resistance; clearing the size keeps the number.
    let longer = Geometry { length: 1.0, ..g };
    doc.apply(Op::SetGeometry {
        id: cable.id,
        geometry: Some(longer),
    })
    .unwrap();
    assert!((doc.project().blocks[0].params["resistance"] - 2.0 * r).abs() < 1e-12);
    doc.apply(Op::SetGeometry {
        id: cable.id,
        geometry: None,
    })
    .unwrap();
    assert!(doc.project().blocks[0].geometry.is_none());
    assert!((doc.project().blocks[0].params["resistance"] - 2.0 * r).abs() < 1e-12);

    // Undo walks back: the size, the longer size, and finally the resistance typed before.
    for _ in 0..3 {
        doc.undo().unwrap();
    }
    assert!(doc.project().blocks[0].geometry.is_none());
    assert_eq!(doc.project().blocks[0].params["resistance"], 0.123);
    doc.redo().unwrap();
    assert_eq!(doc.project().blocks[0].params["resistance"], r);
}

#[test]
fn geometry_needs_a_cable_and_usable_numbers() {
    let mut doc = Document::default();
    let load = Block::new(BlockKind::Load, "Load");
    let mut cable = Block::new(BlockKind::Cable, "Cable");
    cable.formulas.insert("resistance".into(), "0.1".into());
    for b in [&load, &cable] {
        doc.apply(Op::AddBlock {
            block: b.clone(),
            pos: origin(),
        })
        .unwrap();
    }
    let set = |id, g| Op::SetGeometry {
        id,
        geometry: Some(g),
    };
    assert_eq!(
        doc.apply(set(load.id, Geometry::default())),
        Err(ModelError::BadGeometry)
    );
    let bad = Geometry {
        length: 0.0,
        ..Geometry::default()
    };
    assert_eq!(doc.apply(set(cable.id, bad)), Err(ModelError::BadGeometry));
    // A formula for the resistance has to go first.
    assert_eq!(
        doc.apply(set(cable.id, Geometry::default())),
        Err(ModelError::ResistanceFromGeometry)
    );
}

#[test]
fn custom_models_are_checked_and_undone() {
    use crate::{CustomModel, Definition, Table};
    let mut doc = Document::default();
    let block = Block::new(BlockKind::Custom, "C");
    let id = block.id;
    doc.apply(Op::AddBlock {
        block,
        pos: Pos { x: 0.0, y: 0.0 },
    })
    .unwrap();
    let model = |current: &str| CustomModel {
        defs: vec![Definition {
            name: "half".into(),
            formula: "k * V_in / 2".into(),
        }],
        currents: [("in".to_owned(), current.to_owned())].into(),
        tables: [(
            "t".to_owned(),
            Table {
                xs: vec![0.0, 1.0],
                ys: vec![],
                values: vec![0.0, 2.0],
            },
        )]
        .into(),
    };
    let set = |m: CustomModel| Op::SetCustom {
        id,
        custom: Some(m),
        params: [("k".to_owned(), 3.0)].into(),
    };
    // unknown name, bad table call, a port that does not exist, a block reference
    for bad in ["nope", "t(1, 2)", "Other.x", "half +"] {
        assert!(doc.apply(set(model(bad))).is_err(), "{bad}");
    }
    let mut stray = model("half");
    stray.currents.insert("side".into(), "0".into());
    assert!(doc.apply(set(stray)).is_err());
    let mut taken = model("half");
    taken.tables.insert("k".into(), taken.tables["t"].clone());
    assert!(doc.apply(set(taken)).is_err());

    doc.apply(set(model("half + t(V_in)"))).unwrap();
    let block = doc.project().block(id).unwrap();
    assert_eq!(block.params["k"], 3.0);
    doc.apply(Op::SetFormula {
        id,
        key: "k".into(),
        formula: Some("2 + 1".into()),
    })
    .unwrap();
    doc.undo().unwrap();
    doc.undo().unwrap();
    let block = doc.project().block(id).unwrap();
    assert!(block.custom.is_none() && block.params.is_empty());
    doc.redo().unwrap();
    assert!(doc.project().block(id).unwrap().custom.is_some());
    // Only a custom block has a model.
    let plain = Block::new(BlockKind::Load, "L");
    let plain_id = plain.id;
    doc.apply(Op::AddBlock {
        block: plain,
        pos: Pos { x: 0.0, y: 0.0 },
    })
    .unwrap();
    assert!(doc
        .apply(Op::SetCustom {
            id: plain_id,
            custom: None,
            params: Default::default()
        })
        .is_err());
}

#[test]
fn a_block_is_switched_off_and_on_with_undo() {
    let mut doc = Document::default();
    for kind in [BlockKind::Converter, BlockKind::Cable] {
        let block = Block::new(kind, "B");
        let id = block.id;
        doc.apply(Op::AddBlock {
            block,
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
        assert!(doc.project().block(id).unwrap().is_enabled());
        doc.apply(Op::SetEnabled { id, enabled: false }).unwrap();
        assert!(!doc.project().block(id).unwrap().is_enabled());
        doc.undo().unwrap();
        assert!(doc.project().block(id).unwrap().is_enabled());
    }
}

#[test]
fn a_block_saved_without_the_switch_is_on() {
    let block = Block::new(BlockKind::Load, "L");
    let mut json = serde_json::to_value(&block).unwrap();
    json.as_object_mut().unwrap().remove("enabled");
    let back: Block = serde_json::from_value(json).unwrap();
    assert!(back.is_enabled());
}

#[test]
fn a_scenario_switches_blocks_without_touching_the_scheme() {
    let mut doc = Document::default();
    let conv = Block::new(BlockKind::Converter, "C");
    let cable = Block::new(BlockKind::Cable, "W");
    let (cid, wid) = (conv.id, cable.id);
    for block in [conv, cable] {
        doc.apply(Op::AddBlock {
            block,
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
    }
    let scenario = Scenario {
        id: Uuid::new_v4(),
        name: "Without C".into(),
        picks: Vec::new(),
        profiles: Vec::new(),
        switches: vec![
            ScenarioSwitch {
                block: cid,
                on: false,
                short: false,
            },
            ScenarioSwitch {
                block: wid,
                on: true,
                short: false,
            },
        ],
    };
    let project = doc.project().with_scenario(&scenario);
    assert!(!project.block(cid).unwrap().is_enabled());
    assert!(project.block(wid).unwrap().is_enabled());
    assert!(doc.project().block(cid).unwrap().is_enabled());
}

#[test]
fn a_wire_bend_is_set_undone_and_read_from_old_files() {
    let mut doc = Document::default();
    let a = Block::new(BlockKind::Source, "A");
    let b = Block::new(BlockKind::Load, "B");
    let wire = wire(&a, &b);
    for block in [a, b] {
        doc.apply(Op::AddBlock {
            block,
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
    }
    let id = wire.id;
    doc.apply(Op::Connect { wire }).unwrap();
    doc.apply(Op::SetWireBend {
        id,
        bend: Some(120.0),
    })
    .unwrap();
    assert_eq!(doc.project().wires[0].bend, Some(120.0));
    doc.undo().unwrap();
    assert_eq!(doc.project().wires[0].bend, None);
    assert!(doc
        .apply(Op::SetWireBend {
            id,
            bend: Some(f64::NAN)
        })
        .is_err());
    // A wire saved before the bend existed has none.
    let mut json = serde_json::to_value(&doc.project().wires[0]).unwrap();
    json.as_object_mut().unwrap().remove("bend");
    let back: Wire = serde_json::from_value(json).unwrap();
    assert_eq!(back.bend, None);
}

#[test]
fn names_and_values_are_checked() {
    let mut project = Project::default();
    let a = Block::new(BlockKind::Source, "A");
    let b = Block::new(BlockKind::Load, "B");
    let (ia, ib) = (a.id, b.id);
    for block in [a, b] {
        project
            .apply(Op::AddBlock {
                block,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .unwrap();
    }
    let rename = |p: &mut Project, id, name: &str| {
        p.apply(Op::Rename {
            id,
            name: name.to_owned(),
        })
    };
    assert_eq!(rename(&mut project, ib, ""), Err(ModelError::BadName));
    assert_eq!(rename(&mut project, ib, "   "), Err(ModelError::BadName));
    assert_eq!(rename(&mut project, ib, "a\nb"), Err(ModelError::BadName));
    assert_eq!(rename(&mut project, ib, "A"), Err(ModelError::BadName));
    assert_eq!(
        rename(&mut project, ib, &"x".repeat(101)),
        Err(ModelError::BadName)
    );
    assert!(rename(&mut project, ib, "  Lamp  ").is_ok());
    assert_eq!(project.block(ib).unwrap().name, "Lamp", "names are trimmed");
    assert!(
        rename(&mut project, ib, "Lamp").is_ok(),
        "the same name for itself is fine"
    );

    let set = |p: &mut Project, id, key: &str, value| {
        p.apply(Op::SetParam {
            id,
            key: key.into(),
            value,
        })
    };
    assert_eq!(
        set(&mut project, ib, "power", -10.0),
        Err(ModelError::InvalidValue)
    );
    assert_eq!(
        set(&mut project, ia, "resistance", -1.0),
        Err(ModelError::InvalidValue)
    );
    assert_eq!(
        set(&mut project, ia, "voltage", 1e300),
        Err(ModelError::InvalidValue)
    );
    assert!(
        set(&mut project, ia, "voltage", -12.0).is_ok(),
        "negative rails exist"
    );
    assert!(set(&mut project, ib, "power", 5.0).is_ok());
    assert_eq!(
        project.apply(Op::SetLimit {
            id: ia,
            key: "i_out_max".into(),
            value: Some(-3.0)
        }),
        Err(ModelError::InvalidValue)
    );
}

#[test]
fn set_component_holds_a_component_to_the_rules_of_its_kind() {
    let mut doc = Document::default();
    let good = Component {
        id: "user.test".into(),
        version: 1,
        name: [("en".to_owned(), "Test".to_owned())].into(),
        category: "Sources".into(),
        kind: BlockKind::Source,
        params: [("voltage".to_owned(), 5.0)].into(),
        formulas: Default::default(),
        limits: Default::default(),
        limit_formulas: Default::default(),
        ranges: Default::default(),
        curves: Vec::new(),
        diode_points: Vec::new(),
        custom: None,
        ports: Vec::new(),
        geometry: None,
        datasheet: None,
        note: None,
    };
    let mut bad_param = good.clone();
    bad_param.params.insert("power".into(), 1.0);
    let mut bad_limit = good.clone();
    bad_limit.limits.insert("nope".into(), 1.0);
    let mut no_name = good.clone();
    no_name.name.clear();
    for (c, want) in [
        (bad_param, ModelError::UnknownParam("power".into())),
        (bad_limit, ModelError::UnknownLimit("nope".into())),
        (no_name, ModelError::BadComponent),
    ] {
        assert_eq!(doc.apply(Op::SetComponent { component: c }), Err(want));
    }
    assert!(doc.project().components.is_empty());
    doc.apply(Op::SetComponent { component: good }).unwrap();
    assert_eq!(doc.project().components.len(), 1);
}

#[test]
fn put_sorted_keeps_the_order_whatever_the_history() {
    use crate::op::put_sorted;
    let mut list = vec![1, 3, 5];
    assert_eq!(put_sorted(&mut list, 4, Some(4), |x| *x), None);
    assert_eq!(list, [1, 3, 4, 5]);
    // The entry with the key is replaced where it stands in the order.
    let mut pairs = vec![(1, "a"), (3, "b")];
    assert_eq!(
        put_sorted(&mut pairs, 3, Some((3, "c")), |p| p.0),
        Some((3, "b"))
    );
    assert_eq!(pairs, [(1, "a"), (3, "c")]);
    // `None` removes, and a missing key removes nothing.
    assert_eq!(put_sorted(&mut list, 3, None, |x| *x), Some(3));
    assert_eq!(put_sorted(&mut list, 9, None, |x| *x), None);
    assert_eq!(list, [1, 4, 5]);
}
