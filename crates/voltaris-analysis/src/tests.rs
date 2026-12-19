use super::*;
use voltaris_engine::BlockResult;
use voltaris_model::{Block, BlockKind, Op, PortRef, Pos, Wire};

struct Scheme {
    project: Project,
    result: OpResult,
}

impl Scheme {
    fn new() -> Self {
        Self {
            project: Project::default(),
            result: OpResult::default(),
        }
    }

    fn add(&mut self, kind: BlockKind, name: &str, limits: &[(&str, f64)], r: BlockResult) -> Uuid {
        let mut b = Block::new(kind, name);
        b.limits = limits.iter().map(|(k, v)| ((*k).into(), *v)).collect();
        let id = b.id;
        self.project
            .apply(Op::AddBlock {
                block: b,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .unwrap();
        self.result.blocks.insert(id, r);
        id
    }

    fn wire(&mut self, from: Uuid, to: Uuid) {
        self.project
            .apply(Op::Connect {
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
            })
            .unwrap();
    }

    fn findings(&self) -> Vec<Finding> {
        analyze(&self.project, &self.result, &AnalysisConfig::default())
    }
}

fn result(f: impl FnOnce(&mut BlockResult)) -> BlockResult {
    let mut r = BlockResult::default();
    f(&mut r);
    r
}

#[test]
fn current_limit_exceeded_low_margin_and_fine() {
    let mut s = Scheme::new();
    let over = s.add(
        BlockKind::Cable,
        "over",
        &[("i_in_max", 5.0)],
        result(|r| r.i_in = Some(6.0)),
    );
    let near = s.add(
        BlockKind::Cable,
        "near",
        &[("i_in_max", 5.0)],
        result(|r| r.i_in = Some(4.5)),
    );
    let fine = s.add(
        BlockKind::Cable,
        "fine",
        &[("i_in_max", 5.0)],
        result(|r| r.i_in = Some(2.0)),
    );
    // A reverse current counts by its size.
    let back = s.add(
        BlockKind::Cable,
        "back",
        &[("i_in_max", 5.0)],
        result(|r| r.i_in = Some(-6.0)),
    );
    let f = s.findings();
    let of = |id| {
        f.iter()
            .filter(move |x| x.block == Some(id))
            .collect::<Vec<_>>()
    };
    assert_eq!(of(over)[0].code, FindingCode::LimitExceeded);
    assert_eq!(of(over)[0].severity, FindingSeverity::Error);
    assert_eq!(of(over)[0].values, [6.0, 5.0]);
    assert_eq!(of(near)[0].code, FindingCode::LowMargin);
    assert!((of(near)[0].values[2] - 0.1).abs() < 1e-12);
    assert!(of(fine).is_empty());
    assert_eq!(of(back)[0].code, FindingCode::LimitExceeded);
    assert_eq!(of(near)[0].key.as_deref(), Some("i_in_max"));
}

#[test]
fn voltage_tolerance_both_ways() {
    let mut s = Scheme::new();
    let low = s.add(
        BlockKind::Load,
        "low",
        &[("v_in_min", 3.0), ("v_in_max", 3.6)],
        result(|r| r.v_in = Some(2.9)),
    );
    let high = s.add(
        BlockKind::Load,
        "high",
        &[("v_in_min", 3.0), ("v_in_max", 3.6)],
        result(|r| r.v_in = Some(3.7)),
    );
    let edge = s.add(
        BlockKind::Load,
        "edge",
        &[("v_in_min", 3.0), ("v_in_max", 3.6)],
        result(|r| r.v_in = Some(3.1)),
    );
    let ok = s.add(
        BlockKind::Load,
        "ok",
        &[("v_in_min", 3.0), ("v_in_max", 3.6)],
        result(|r| r.v_in = Some(3.3)),
    );
    let f = s.findings();
    let codes = |id| {
        f.iter()
            .filter(move |x| x.block == Some(id))
            .map(|x| (x.code, x.key.clone().unwrap()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        codes(low),
        [(FindingCode::LimitExceeded, "v_in_min".into())]
    );
    assert_eq!(
        codes(high),
        [(FindingCode::LimitExceeded, "v_in_max".into())]
    );
    assert_eq!(codes(edge), [(FindingCode::LowMargin, "v_in_min".into())]);
    assert!(codes(ok).is_empty());
}

#[test]
fn power_and_loss_limits_and_missing_results() {
    let mut s = Scheme::new();
    let hot = s.add(
        BlockKind::Converter,
        "ldo",
        &[("p_loss_max", 1.0), ("p_out_max", 10.0)],
        result(|r| {
            r.p_loss = Some(1.5);
            r.p_out = Some(2.0);
        }),
    );
    // No result for the quantity: nothing to compare.
    let silent = s.add(
        BlockKind::Converter,
        "silent",
        &[("i_out_max", 1.0)],
        result(|_| {}),
    );
    let f = s.findings();
    assert!(f.iter().any(|x| x.block == Some(hot)
        && x.key.as_deref() == Some("p_loss_max")
        && x.code == FindingCode::LimitExceeded));
    assert!(!f.iter().any(|x| x.block == Some(silent)));
    assert!(!f.iter().any(|x| x.key.as_deref() == Some("p_out_max")));
}

#[test]
fn low_efficiency_and_dominant_loss() {
    let mut s = Scheme::new();
    let ldo = s.add(
        BlockKind::Converter,
        "ldo",
        &[],
        result(|r| {
            r.eta = Some(0.5);
            r.p_loss = Some(2.0);
        }),
    );
    let buck = s.add(
        BlockKind::Converter,
        "buck",
        &[],
        result(|r| {
            r.eta = Some(0.92);
            r.p_loss = Some(0.4);
        }),
    );
    // Low efficiency but a negligible loss is not worth a warning.
    let tiny = s.add(
        BlockKind::Converter,
        "tiny",
        &[],
        result(|r| {
            r.eta = Some(0.3);
            r.p_loss = Some(0.001);
        }),
    );
    s.result.summary.p_loss = 2.401;
    let f = s.findings();
    let has = |id, code| f.iter().any(|x| x.block == Some(id) && x.code == code);
    assert!(has(ldo, FindingCode::LowEfficiency));
    assert!(has(ldo, FindingCode::DominantLoss));
    assert!(!has(buck, FindingCode::LowEfficiency));
    assert!(!has(buck, FindingCode::DominantLoss));
    assert!(!has(tiny, FindingCode::LowEfficiency));
    let dom = f
        .iter()
        .find(|x| x.code == FindingCode::DominantLoss)
        .unwrap();
    assert_eq!(dom.severity, FindingSeverity::Info);
    assert!((dom.values[0] - 2.0 / 2.401).abs() < 1e-12);
    // A small total loss never counts as dominant.
    s.result.summary.p_loss = 0.2;
    assert!(!s
        .findings()
        .iter()
        .any(|x| x.code == FindingCode::DominantLoss));
}

#[test]
fn single_points_of_failure_and_redundancy() {
    // bat -> buck -> mcu, and bat -> motor: the battery and buck are single points.
    let mut s = Scheme::new();
    let bat = s.add(BlockKind::Source, "bat", &[], result(|_| {}));
    let buck = s.add(BlockKind::Converter, "buck", &[], result(|_| {}));
    let mcu = s.add(BlockKind::Load, "mcu", &[], result(|_| {}));
    let motor = s.add(BlockKind::Load, "motor", &[], result(|_| {}));
    s.wire(bat, buck);
    s.wire(buck, mcu);
    s.wire(bat, motor);
    let spof: BTreeMap<Uuid, f64> = s
        .findings()
        .iter()
        .filter(|f| f.code == FindingCode::SinglePointOfFailure)
        .map(|f| (f.block.unwrap(), f.values[0]))
        .collect();
    assert_eq!(spof, BTreeMap::from([(bat, 2.0), (buck, 1.0)]));

    // A second, independent source feeding the same loads removes the battery's SPOF,
    // and a second buck removes the buck's.
    let bat2 = s.add(BlockKind::Source, "bat2", &[], result(|_| {}));
    let buck2 = s.add(BlockKind::Converter, "buck2", &[], result(|_| {}));
    s.wire(bat2, buck2);
    s.wire(buck2, mcu);
    s.wire(bat2, motor);
    assert!(!s
        .findings()
        .iter()
        .any(|f| f.code == FindingCode::SinglePointOfFailure));
}

#[test]
fn a_load_limit_is_checked_for_one_load() {
    let mut s = Scheme::new();
    let load = s.add(
        BlockKind::Load,
        "L",
        &[("i_in_max", 0.1)],
        result(|r| r.i_in = Some(0.25)),
    );
    s.project
        .apply(Op::SetParam {
            id: load,
            key: "count".into(),
            value: 3.0,
        })
        .unwrap();
    // 0.25 A over three parallel loads is 0.083 A each: below 0.1 A.
    assert!(!s
        .findings()
        .iter()
        .any(|f| f.code == FindingCode::LimitExceeded && f.block == Some(load)));
    s.project
        .apply(Op::SetLimit {
            id: load,
            key: "i_in_max".into(),
            value: Some(0.08),
        })
        .unwrap();
    let f = s
        .findings()
        .into_iter()
        .find(|f| f.code == FindingCode::LimitExceeded && f.block == Some(load))
        .expect("0.083 A is over 0.08 A");
    assert!((f.values[0] - 0.25 / 3.0).abs() < 1e-12);
}

#[test]
fn an_upstream_fuse_must_be_rated_above_the_sum_below_it() {
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[],
        result(|r| {
            r.v_in = Some(12.0);
            r.v_out = Some(12.0);
        }),
    );
    let f2 = s.add(
        BlockKind::Fuse,
        "F2",
        &[("i_in_max", 0.25)],
        result(|r| {
            r.v_in = Some(12.0);
            r.v_out = Some(12.0);
        }),
    );
    let f1 = s.add(
        BlockKind::Fuse,
        "F1",
        &[("i_in_max", 0.15)],
        result(|r| {
            r.v_in = Some(12.0);
            r.v_out = Some(12.0);
        }),
    );
    let f3 = s.add(
        BlockKind::Fuse,
        "F3",
        &[("i_in_max", 0.15)],
        result(|r| {
            r.v_in = Some(12.0);
            r.v_out = Some(12.0);
        }),
    );
    let l1 = s.add(
        BlockKind::Load,
        "L1",
        &[],
        result(|r| {
            r.v_in = Some(12.0);
            r.v_out = Some(12.0);
        }),
    );
    let l3 = s.add(
        BlockKind::Load,
        "L3",
        &[],
        result(|r| {
            r.v_in = Some(12.0);
            r.v_out = Some(12.0);
        }),
    );
    s.wire(src, f2);
    s.wire(f2, f1);
    s.wire(f2, f3);
    s.wire(f1, l1);
    s.wire(f3, l3);

    let found = |s: &Scheme| {
        s.findings()
            .into_iter()
            .filter(|f| f.code == FindingCode::ProtectionCoordination)
            .collect::<Vec<_>>()
    };
    let f = found(&s);
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].block, Some(f2));
    assert_eq!(f[0].values, [0.25, 0.3]);

    // A fuse above the sum is fine.
    s.project
        .apply(Op::SetLimit {
            id: f2,
            key: "i_in_max".into(),
            value: Some(0.5),
        })
        .unwrap();
    assert!(found(&s).is_empty());
}

#[test]
fn a_fuse_on_a_converter_output_asks_less_from_the_input() {
    let mut s = Scheme::new();
    let src = s.add(
        BlockKind::Source,
        "S",
        &[],
        result(|r| {
            r.v_in = Some(12.0);
            r.v_out = Some(12.0);
        }),
    );
    let f2 = s.add(
        BlockKind::Fuse,
        "F2",
        &[("i_in_max", 0.5)],
        result(|r| {
            r.v_in = Some(12.0);
            r.v_out = Some(12.0);
        }),
    );
    let conv = s.add(
        BlockKind::Converter,
        "C",
        &[],
        result(|r| {
            r.v_in = Some(12.0);
            r.v_out = Some(5.0);
            r.eta = Some(0.9);
        }),
    );
    let f1 = s.add(
        BlockKind::Fuse,
        "F1",
        &[("i_in_max", 0.487)],
        result(|r| {
            r.v_in = Some(5.0);
            r.v_out = Some(5.0);
        }),
    );
    let load = s.add(
        BlockKind::Load,
        "L",
        &[],
        result(|r| {
            r.v_in = Some(5.0);
        }),
    );
    s.wire(src, f2);
    s.wire(f2, conv);
    s.wire(conv, f1);
    s.wire(f1, load);

    // 0.487 A at 5 V is 0.225 A at 12 V (with 90 % efficiency), below 0.5 A.
    assert!(!s
        .findings()
        .iter()
        .any(|f| f.code == FindingCode::ProtectionCoordination));

    // At 0.2 A the upstream fuse is too small for the branch's maximum.
    s.project
        .apply(Op::SetLimit {
            id: f2,
            key: "i_in_max".into(),
            value: Some(0.2),
        })
        .unwrap();
    let f = s
        .findings()
        .into_iter()
        .find(|f| f.code == FindingCode::ProtectionCoordination)
        .unwrap();
    assert_eq!(f.block, Some(f2));
    assert!(
        (f.values[1] - 0.487 * 5.0 / 0.9 / 12.0).abs() < 1e-9,
        "{:?}",
        f.values
    );
}

#[test]
fn unpowered_loads_do_not_count_as_lost() {
    let mut s = Scheme::new();
    let bat = s.add(BlockKind::Source, "bat", &[], result(|_| {}));
    let _orphan = s.add(BlockKind::Load, "orphan", &[], result(|_| {}));
    let mcu = s.add(BlockKind::Load, "mcu", &[], result(|_| {}));
    s.wire(bat, mcu);
    let f: Vec<_> = s
        .findings()
        .into_iter()
        .filter(|f| f.code == FindingCode::SinglePointOfFailure)
        .collect();
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].values, [1.0]);
}

#[test]
fn findings_are_sorted_by_severity() {
    let mut s = Scheme::new();
    s.add(
        BlockKind::Cable,
        "warn",
        &[("i_in_max", 5.0)],
        result(|r| r.i_in = Some(4.5)),
    );
    s.add(
        BlockKind::Cable,
        "err",
        &[("i_in_max", 5.0)],
        result(|r| r.i_in = Some(9.0)),
    );
    let sev: Vec<_> = s.findings().iter().map(|f| f.severity).collect();
    assert_eq!(sev, [FindingSeverity::Error, FindingSeverity::Warning]);
}

use std::collections::BTreeMap;
