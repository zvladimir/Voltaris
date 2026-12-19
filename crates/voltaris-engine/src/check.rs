//! Checks of the scheme that need no simulator.

use std::collections::{BTreeMap, BTreeSet};

use voltaris_model::{Block, BlockKind, PortDirection, PortRef, Project, Uuid};

use crate::{DiagCode, Diagnostic, Severity};

/// Scheme checks that do not need the simulator.
pub fn check(project: &Project) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if project.blocks.is_empty() {
        out.push(Diagnostic::new(Severity::Warning, DiagCode::EmptyProject));
        return out;
    }
    let nets = voltaris_circuit::assign_nets(project);
    let by_id: std::collections::HashMap<_, _> = project.blocks.iter().map(|b| (b.id, b)).collect();
    let direction = |r: &PortRef| -> Option<PortDirection> {
        by_id.get(&r.block)?.port(&r.port).map(|p| p.direction)
    };
    // A junction is only a point on a net: its ports neither supply nor ask for anything.
    let junction = |r: &PortRef| {
        by_id
            .get(&r.block)
            .is_some_and(|b| b.kind == BlockKind::Junction)
    };
    let mut outs: BTreeMap<&String, usize> = BTreeMap::new();
    let mut ins: BTreeMap<&String, usize> = BTreeMap::new();
    for (port, net) in &nets {
        if junction(port) {
            continue;
        }
        match direction(port) {
            Some(PortDirection::Out) => *outs.entry(net).or_default() += 1,
            Some(PortDirection::In) => *ins.entry(net).or_default() += 1,
            _ => {}
        }
    }
    let enabled = |r: &PortRef| by_id.get(&r.block).is_some_and(|b| b.is_enabled());
    for (port, net) in &nets {
        // A switched-off block takes part in nothing: its open input is not an error.
        if direction(port) == Some(PortDirection::In)
            && !junction(port)
            && enabled(port)
            && !outs.contains_key(net)
        {
            let mut d = Diagnostic::new(Severity::Error, DiagCode::NetWithoutSource).at(port.block);
            d.port = Some(port.port.clone());
            out.push(d);
        }
        // An output that feeds nothing is probably a forgotten wire (a warning: it may be
        // deliberate while the scheme is being drawn).
        if direction(port) == Some(PortDirection::Out)
            && !junction(port)
            && enabled(port)
            && !ins.contains_key(net)
        {
            let mut d = Diagnostic::new(Severity::Warning, DiagCode::UnusedOutput).at(port.block);
            d.port = Some(port.port.clone());
            out.push(d);
        }
    }
    for b in &project.blocks {
        if b.kind == BlockKind::Source && b.param("resistance") <= 0.0 {
            let shared = nets
                .get(&PortRef {
                    block: b.id,
                    port: "out".into(),
                })
                .and_then(|n| outs.get(n))
                .is_some_and(|&c| c > 1);
            if shared {
                out.push(
                    Diagnostic::new(Severity::Warning, DiagCode::ParallelIdealSource).at(b.id),
                );
            }
        }
        if matches!(
            b.kind,
            BlockKind::Cable | BlockKind::Fuse | BlockKind::Shunt | BlockKind::Connector
        ) && b.param("resistance") <= 0.0
        {
            out.push(Diagnostic::new(Severity::Warning, DiagCode::ZeroResistance).at(b.id));
        }
        if b.kind == BlockKind::Converter && b.param("vout") <= 0.0 {
            out.push(
                Diagnostic::new(Severity::Warning, DiagCode::ConverterVoutNotPositive)
                    .at(b.id)
                    .numbers(&[("vout", b.param("vout"), "V")]),
            );
        }
        if b.kind == BlockKind::Load
            && ["power", "current", "resistance", "capacitance"]
                .iter()
                .all(|k| b.param(k) == 0.0)
        {
            out.push(Diagnostic::new(Severity::Warning, DiagCode::LoadDoesNothing).at(b.id));
        }
        if b.kind == BlockKind::Custom {
            let problem = match &b.custom {
                None => Some("the block has no model".to_owned()),
                Some(m) => m.validate(&b.ports, &b.params).err().map(|e| e.to_string()),
            };
            if let Some(why) = problem {
                let mut d = Diagnostic::new(Severity::Error, DiagCode::CustomModelInvalid).at(b.id);
                d.detail = Some(why);
                out.push(d);
            }
        }
        if b.kind == BlockKind::Converter && b.curves.len() == 1 {
            out.push(Diagnostic::new(Severity::Warning, DiagCode::EfficiencySingleCurve).at(b.id));
        }
    }
    out
}

/// Blocks that no source can reach, as (loads, others): following the energy from the sources
/// through switched-on blocks (a series passive both ways, everything else from its inputs to its outputs),
/// their input net never gets any. A load or a converter with nothing behind its input cannot be
/// solved (it asks for current from a net with nothing behind it), so when the calculation fails
/// they are left out, as if switched off, and the rest is still calculated.
pub fn unsupplied(project: &Project) -> (Vec<Uuid>, Vec<Uuid>) {
    let nets = voltaris_circuit::assign_nets(project);
    let net_of = |b: &Block, port: &str| {
        nets.get(&PortRef {
            block: b.id,
            port: port.into(),
        })
    };
    let ports = |b: &Block, direction: PortDirection| -> Vec<&String> {
        b.ports
            .iter()
            .filter(|p| p.direction == direction)
            .filter_map(|p| net_of(b, &p.name))
            .collect()
    };
    let mut live: BTreeSet<&String> = BTreeSet::new();
    for b in project
        .blocks
        .iter()
        .filter(|b| b.is_enabled() && b.gives_energy())
    {
        live.extend(ports(b, PortDirection::Out));
    }
    // Nets reached from the sources, block by block. A chain of N blocks listed against the
    // flow would need N sweeps, so the sweeps go on until nothing changes.
    loop {
        let before = live.len();
        for b in project
            .blocks
            .iter()
            .filter(|b| b.is_enabled() && !matches!(b.kind, BlockKind::Source | BlockKind::Load))
        {
            if b.kind == BlockKind::Connector {
                // A connector's pins are independent: each pair passes energy on its own.
                for k in 1..=b.connector_pins() {
                    let (Some(a), Some(o)) =
                        (net_of(b, &format!("in{k}")), net_of(b, &format!("out{k}")))
                    else {
                        continue;
                    };
                    if live.contains(a) {
                        live.insert(o);
                    }
                    if live.contains(o) {
                        live.insert(a);
                    }
                }
                continue;
            }
            let (ins, outs) = (ports(b, PortDirection::In), ports(b, PortDirection::Out));
            if ins.iter().any(|n| live.contains(n)) {
                live.extend(outs.iter().copied());
            }
            if matches!(
                b.kind,
                BlockKind::Cable | BlockKind::Fuse | BlockKind::Shunt
            ) && outs.iter().any(|n| live.contains(n))
            {
                live.extend(ins.iter().copied());
            }
        }
        if live.len() == before {
            break;
        }
    }
    let (mut loads, mut others) = (Vec::new(), Vec::new());
    for b in project
        .blocks
        .iter()
        .filter(|b| b.is_enabled() && b.kind != BlockKind::Source)
    {
        let ins = ports(b, PortDirection::In);
        if ins.is_empty() || ins.iter().any(|n| live.contains(n)) {
            continue;
        }
        if b.kind == BlockKind::Load {
            loads.push(b.id);
        } else if b.kind != BlockKind::Junction {
            others.push(b.id);
        }
    }
    (loads, others)
}
