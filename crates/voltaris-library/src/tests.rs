use std::collections::BTreeMap;

use super::*;
use voltaris_engine::{run_op_own, DiagCode, RunControl};
use voltaris_model::{
    Block, BlockKind, Component, Document, EfficiencyCurve, EfficiencyPoint, ModelError, Op,
    PortRef, Pos, Range, Uuid, Wire,
};

#[test]
fn every_builtin_component_is_valid() {
    let all = builtin();
    assert!(all.len() >= 16);
    for c in all {
        c.validate().unwrap_or_else(|e| panic!("{}: {e}", c.id));
        assert!(
            c.name.contains_key("en") && c.name.contains_key("ru"),
            "{}",
            c.id
        );
    }
}

#[test]
fn ids_are_unique_and_every_category_is_known() {
    let mut ids: Vec<_> = builtin().iter().map(|c| (&c.id, c.version)).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
    assert!(builtin()
        .iter()
        .all(|c| category_rank(&c.category) != usize::MAX));
    // Sorted by category, so a palette can group without sorting again.
    let ranks: Vec<_> = builtin()
        .iter()
        .map(|c| category_rank(&c.category))
        .collect();
    assert!(ranks.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn validation_catches_mistakes() {
    let base = builtin()
        .iter()
        .find(|c| c.id == "source.ideal")
        .unwrap()
        .clone();
    let mut c = base.clone();
    c.name.remove("en");
    assert_eq!(c.validate(), Err(ModelError::BadComponent));
    let mut c = base.clone();
    c.params.insert("power".into(), 1.0);
    assert!(matches!(c.validate(), Err(ModelError::UnknownParam(_))));
    let mut c = base.clone();
    c.limits.insert("nope".into(), 1.0);
    assert!(matches!(c.validate(), Err(ModelError::UnknownLimit(_))));
    let mut c = base.clone();
    c.formulas.insert("voltage".into(), "1 +".into());
    assert!(matches!(c.validate(), Err(ModelError::BadFormula(_))));
    let mut c = base.clone();
    c.ranges
        .insert("voltage".into(), Range { min: 1.0, max: 2.0 });
    assert!(
        matches!(c.validate(), Err(ModelError::BadRange)),
        "nominal 12 is outside"
    );
    let mut c = base;
    c.curves = vec![EfficiencyCurve {
        vin: 12.0,
        points: vec![EfficiencyPoint {
            iout: 1.0,
            eta: 0.9,
        }],
    }];
    assert_eq!(c.validate(), Err(ModelError::InvalidCurves));
}

#[test]
fn find_prefers_project_components_and_falls_back_to_builtin() {
    let builtin_ref = builtin()[0].reference();
    assert_eq!(find(&[], &builtin_ref).unwrap().id, builtin_ref.id);
    let mut mine = builtin()[0].clone();
    mine.note = Some([("en".to_owned(), "project copy".to_owned())].into());
    let found = find(std::slice::from_ref(&mine), &builtin_ref).unwrap();
    assert_eq!(
        found
            .note
            .as_ref()
            .and_then(|n| n.get("en"))
            .map(String::as_str),
        Some("project copy")
    );
    assert!(find(
        &[],
        &ComponentRef {
            id: "nope".into(),
            version: 1
        }
    )
    .is_none());
}

#[test]
fn from_block_makes_a_valid_component_that_instantiates_back() {
    let mut b = Block::new(BlockKind::Converter, "My buck");
    b.params.insert("vout".into(), 9.0);
    b.limits.insert("i_out_max".into(), 2.0);
    b.formulas
        .insert("efficiency".into(), "0.5 + 0.4 * Iout".into());
    let c = Component::from_block(
        &b,
        "user.my-buck".into(),
        BTreeMap::from([("en".into(), "My buck".into())]),
        "Converters".into(),
    );
    c.validate().unwrap();
    let again = c.instantiate("Copy");
    assert_eq!(again.params, b.params);
    assert_eq!(again.limits, b.limits);
    assert_eq!(again.formulas, b.formulas);
}

/// Built-in components connect into a power tree that ngspice solves without complaints.
#[test]
fn builtin_components_form_a_working_power_tree() {
    let get = |id: &str| {
        builtin()
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let mut doc = Document::default();
    let mut add = |id: &str, name: &str, set: &[(&str, f64)]| -> Block {
        let mut b = get(id).instantiate(name);
        b.params
            .extend(set.iter().map(|(k, v)| ((*k).to_owned(), *v)));
        doc.apply(Op::AddBlock {
            block: b.clone(),
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
        b
    };
    // The one voltage source stands in for a battery: set its voltage and resistance.
    let bat = add(
        "source.ideal",
        "Battery",
        &[("voltage", 14.8), ("resistance", 0.2)],
    );
    let fuse = add("passive.fuse", "Fuse", &[]);
    let buck = add("converter.buck-generic", "Buck", &[]);
    let ldo = add("converter.ldo", "LDO", &[]);
    let mcu = add("load.constant-power", "MCU", &[("power", 0.3)]);
    let motor = add("load.constant-power", "Motor", &[("power", 1.0)]);
    let led = add("load.resistive", "LED strip", &[]);
    let wire = |from: &Block, to: &Block| Op::Connect {
        wire: Wire {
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
        },
    };
    for op in [
        wire(&bat, &fuse),
        wire(&fuse, &buck),
        wire(&buck, &ldo),
        wire(&ldo, &mcu),
        wire(&buck, &motor),
        wire(&buck, &led),
    ] {
        doc.apply(op).unwrap();
    }
    let r = run_op_own(doc.project(), &RunControl::default());
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    // Buck 14.8 V to 5 V, LDO 5 V to 3.3 V: efficiency 66 %, from the formula.
    let eta = r.blocks[&ldo.id].eta.unwrap();
    assert!((eta - 0.66).abs() < 0.01, "{eta}");
    let v = r.blocks[&mcu.id].v_in.unwrap();
    assert!((v - 3.3).abs() < 0.05, "{v}");
    // The curves are for 12 V and 24 V inputs; 14.8 V lies between them: no range warning.
    assert!(!r
        .diagnostics
        .iter()
        .any(|d| d.code == DiagCode::EfficiencyOutOfRange && d.block == Some(buck.id)));
}

#[test]
fn a_sized_cable_gets_its_resistance_from_the_geometry() {
    let c = builtin()
        .iter()
        .find(|c| c.id == "passive.cable-sized")
        .unwrap();
    let block = c.instantiate("Bus");
    let g = block.geometry.clone().expect("the block keeps the size");
    assert_eq!(block.params["resistance"], g.resistance());
    // 1 m of 1.6 mm copper wire.
    assert!((block.params["resistance"] - 8.58e-3).abs() < 2e-5);

    // Carrying 2 A, the cable drops 17 mV (the solver's tiny series resistance of an ideal source
    // adds a little).
    let mut doc = Document::default();
    let mut src = Block::new(BlockKind::Source, "Src");
    src.params.insert("voltage".into(), 12.0);
    let mut load = Block::new(BlockKind::Load, "Load");
    load.params.insert("power".into(), 0.0);
    load.params.insert("current".into(), 2.0);
    for b in [&src, &block, &load] {
        doc.apply(Op::AddBlock {
            block: b.clone(),
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
    }
    for (a, b) in [(&src, &block), (&block, &load)] {
        doc.apply(Op::Connect {
            wire: Wire {
                id: Uuid::new_v4(),
                bend: None,
                from: PortRef {
                    block: a.id,
                    port: "out".into(),
                },
                to: PortRef {
                    block: b.id,
                    port: "in".into(),
                },
            },
        })
        .unwrap();
    }
    let r = run_op_own(doc.project(), &RunControl::default());
    let at_load = r.blocks[&load.id].v_in.unwrap();
    let drop = 12.0 - at_load;
    assert!((0.0171..0.0200).contains(&drop), "{drop}");
}

#[test]
fn only_cables_may_carry_a_geometry() {
    let mut c = builtin()
        .iter()
        .find(|c| c.id == "passive.cable-sized")
        .unwrap()
        .clone();
    c.validate().unwrap();
    c.geometry.as_mut().unwrap().length = 0.0;
    assert_eq!(c.validate(), Err(ModelError::BadGeometry));
    let mut other = builtin()
        .iter()
        .find(|c| c.id == "load.resistive")
        .unwrap()
        .clone();
    other.geometry = builtin()
        .iter()
        .find(|c| c.id == "passive.cable-sized")
        .unwrap()
        .geometry
        .clone();
    assert_eq!(other.validate(), Err(ModelError::BadGeometry));
}

#[test]
fn the_custom_components_work_together() {
    let mut doc = Document::default();
    let mut add = |id: &str, name: &str| -> Block {
        let b = builtin()
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("{id}"))
            .instantiate(name);
        doc.apply(Op::AddBlock {
            block: b.clone(),
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
        b
    };
    let src = add("custom.source-curve", "Supply");
    let conv = add("custom.converter-table", "Converter");
    let load = add("custom.load-table", "Load");
    for (from, to) in [(&src, &conv), (&conv, &load)] {
        doc.apply(Op::Connect {
            wire: Wire {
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
            },
        })
        .unwrap();
    }
    let r = run_op_own(doc.project(), &RunControl::default());
    assert!(!r.has_errors(), "{:?}", r.diagnostics);
    // The load takes 0.5 A at 5 V; the converter puts out 5 V (less its droop).
    let l = &r.blocks[&load.id];
    assert!((l.v_in.unwrap() - 5.0).abs() < 0.05, "{l:?}");
    assert!((l.i_in.unwrap() - 0.5).abs() < 0.02, "{l:?}");
    let c = &r.blocks[&conv.id];
    assert!(c.eta.unwrap() > 0.7 && c.eta.unwrap() < 0.95, "{c:?}");
    // Power is conserved: the source gives what the load takes plus the converter's loss.
    let s = &r.summary;
    assert!(
        (s.p_sources - s.p_loads - c.p_loss.unwrap()).abs() < 0.01,
        "{s:?}"
    );
    assert!(s.p_loads > 2.0);
}
