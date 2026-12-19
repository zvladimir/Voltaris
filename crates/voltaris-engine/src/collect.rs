//! Per-block results from the values an engine found.

use std::collections::BTreeMap;

use voltaris_circuit::{Efficiency, ProjectCircuit, Stamped};
use voltaris_model::{Block, BlockKind, CustomModel, PortDirection, PortRef, Project};

use voltaris_circuit::{block_load_current, resistance, V_FLOOR};

use crate::{BlockResult, DiagCode, Diagnostic, OpResult, Severity, Summary};

/// Turns raw ngspice vectors into per-block results and the system summary.
pub(crate) fn collect(
    project: &Project,
    circuit: &ProjectCircuit,
    values: &BTreeMap<String, f64>,
    result: &mut OpResult,
) {
    let get = |key: &str| -> Option<f64> {
        let x = *values.get(key)?;
        x.is_finite().then_some(x)
    };
    let mut summary = Summary::default();

    for b in &project.blocks {
        let Some(n) = circuit.nodes.get(&b.id) else {
            continue;
        };
        let (v_in, v_out) = (
            n.in_net.as_deref().and_then(get),
            n.out_net.as_deref().and_then(get),
        );
        let mut r = BlockResult {
            v_in,
            v_out,
            ..BlockResult::default()
        };
        if n.off {
            // Open ports: nothing flows, and the block has nothing to be checked against.
            let zero = Some(0.0);
            r.off = true;
            (r.i_in, r.i_out, r.p_in, r.p_out, r.p_loss) = (zero, zero, zero, zero, zero);
            result.blocks.insert(b.id, r);
            continue;
        }
        let read = match &n.stamped {
            // Only a point on a net: no result of its own.
            Stamped::Nothing => None,
            Stamped::Source { internal } => read_source(b, internal, &get, &mut r, &mut summary),
            Stamped::Cable { middle } => read_cable(b, middle.as_ref(), &get, &mut r),
            Stamped::Oring { middle } => read_oring(b, middle, &get, &mut r),
            Stamped::HotSwap { current } => {
                read_hot_swap(b, current, &get, &mut r, &mut result.diagnostics)
            }
            Stamped::Connector => read_connector(b, circuit, &get, &mut r, &mut result.diagnostics),
            Stamped::Load { draws, capacitor } => read_load(
                project,
                b,
                (draws.as_ref(), capacitor.as_ref()),
                &get,
                &mut r,
                &mut summary,
                &mut result.diagnostics,
            ),
            Stamped::Converter {
                output_current,
                efficiency,
                ..
            } => read_converter(
                b,
                output_current,
                efficiency,
                &get,
                &mut r,
                &mut result.diagnostics,
            ),
            Stamped::Custom { currents } => {
                custom_result(b, circuit, currents, values, &mut r, &mut summary);
                result.blocks.insert(b.id, r);
                continue;
            }
        };
        if read.is_none() {
            continue;
        }
        r.eta = match (r.p_in, r.p_out) {
            (Some(pi), Some(po)) if pi > 1e-12 && b.kind != BlockKind::Load => Some(po / pi),
            _ => None,
        };
        result.blocks.insert(b.id, r);
    }

    summary.p_loss = summary.p_sources - summary.p_loads;
    summary.eta = if summary.p_sources > 1e-12 {
        Some(summary.p_loads / summary.p_sources)
    } else {
        None
    };
    result.summary = summary;
}

/// Reads one result of the solution by its key; `None` when it is missing or not a number.
type Reading<'a> = &'a dyn Fn(&str) -> Option<f64>;

/// A source: its internal node, its output, and the resistance between them. `None` when the
/// solution lacks one of the voltages (the block gets no result).
fn read_source(
    b: &Block,
    internal: &str,
    get: Reading<'_>,
    r: &mut BlockResult,
    summary: &mut Summary,
) -> Option<()> {
    let rs = resistance(b, "resistance");
    let (vo, vi) = (r.v_out?, get(internal)?);
    let i = (vi - vo) / rs;
    r.i_out = Some(i);
    r.p_out = Some(vo * i);
    r.p_in = Some(vi * i);
    r.p_loss = Some(i * i * rs);
    summary.p_sources += vi * i;
    Some(())
}

/// What flows through something in series, from the voltages at its two ends: both currents are
/// the same, and the loss is the drop across it.
fn set_series(r: &mut BlockResult, i: f64) -> Option<()> {
    let (vi, vo) = (r.v_in?, r.v_out?);
    r.i_in = Some(i);
    r.i_out = Some(i);
    r.p_in = Some(vi * i);
    r.p_out = Some(vo * i);
    r.p_loss = Some((vi - vo) * i);
    Some(())
}

/// A cable: the current through its resistor (which, with an inductance, sits between `in` and
/// the middle node).
fn read_cable(
    b: &Block,
    middle: Option<&String>,
    get: Reading<'_>,
    r: &mut BlockResult,
) -> Option<()> {
    let rs = resistance(b, "resistance");
    let (vi, vo) = (r.v_in?, r.v_out?);
    let i = match middle.and_then(|m| get(m)) {
        Some(mid) => (vi - mid) / rs,
        None => (vi - vo) / rs,
    };
    set_series(r, i)
}

/// An OR-ing element: the current through its series on-resistance, behind the diode.
fn read_oring(b: &Block, middle: &str, get: Reading<'_>, r: &mut BlockResult) -> Option<()> {
    let rs = resistance(b, "ron");
    let i = (get(middle)? - r.v_out?) / rs;
    set_series(r, i)
}

fn read_hot_swap(
    b: &Block,
    current: &str,
    get: Reading<'_>,
    r: &mut BlockResult,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<()> {
    let i = get(current)?;
    set_series(r, i)?;
    if let Some(limit) = b.current_limit().filter(|limit| i.abs() >= 0.98 * limit) {
        diagnostics.push(
            Diagnostic::new(Severity::Warning, DiagCode::CurrentLimited)
                .at(b.id)
                .numbers(&[("i", i.abs(), "A"), ("limit", limit, "A")]),
        );
    }
    if let Some(v) = r.v_in {
        let uvlo = b.param("uvlo");
        if v < uvlo {
            diagnostics.push(
                Diagnostic::new(Severity::Warning, DiagCode::HotSwapLockedOut)
                    .at(b.id)
                    .numbers(&[("v", v, "V"), ("uvlo", uvlo, "V")]),
            );
        }
    }
    Some(())
}

/// A connector: every pin is a series contact, so the block's currents and loss are the sums
/// over the pins and each pin is checked against `i_max`.
fn read_connector(
    b: &Block,
    circuit: &ProjectCircuit,
    get: Reading<'_>,
    r: &mut BlockResult,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<()> {
    let rs = resistance(b, "resistance");
    let imax = b.param("i_max");
    let (mut i_in, mut i_out, mut p_in, mut p_out, mut p_loss) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut any = false;
    for k in 1..=b.connector_pins() {
        let volts = |port: String| {
            circuit
                .nets
                .get(&PortRef { block: b.id, port })
                .and_then(|net| get(net))
        };
        let (Some(vi), Some(vo)) = (volts(format!("in{k}")), volts(format!("out{k}"))) else {
            continue;
        };
        let i = (vi - vo) / rs;
        any = true;
        i_in += i;
        i_out += i;
        p_in += vi * i;
        p_out += vo * i;
        p_loss += i * i * rs;
        if imax > 0.0 && i.abs() > imax {
            let mut d = Diagnostic::new(Severity::Error, DiagCode::PinOvercurrent).at(b.id);
            d.port = Some(format!("in{k}"));
            let d = d.numbers(&[
                ("i", i.abs(), "A"),
                ("limit", imax, "A"),
                ("pin", k as f64, ""),
            ]);
            diagnostics.push(d);
        }
    }
    if !any {
        return None;
    }
    r.i_in = Some(i_in);
    r.i_out = Some(i_out);
    r.p_in = Some(p_in);
    r.p_out = Some(p_out);
    r.p_loss = Some(p_loss);
    Some(())
}

#[allow(clippy::too_many_arguments)]
fn read_load(
    project: &Project,
    b: &Block,
    (draws, capacitor): (Option<&String>, Option<&String>),
    get: Reading<'_>,
    r: &mut BlockResult,
    summary: &mut Summary,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<()> {
    let vi = r.v_in?;
    // The current the load draws: read from the netlist (it may follow a profile), plus what
    // charges the load's capacitor.
    let drawn = draws
        .and_then(|key| get(key))
        .unwrap_or_else(|| block_load_current(b, vi));
    let cap = capacitor.and_then(|key| get(key)).unwrap_or(0.0);
    let i = drawn + cap;
    r.i_in = Some(i);
    r.p_in = Some(vi * i);
    summary.p_loads += vi * i;
    if vi < V_FLOOR && (b.param("power") > 0.0 || b.param("current") > 0.0) {
        // With something switched off, a dead load is what the user asked for.
        let severity = if project.blocks.iter().any(|b| !b.is_enabled()) {
            Severity::Warning
        } else {
            Severity::Error
        };
        diagnostics.push(
            Diagnostic::new(severity, DiagCode::LoadNotSupplied)
                .at(b.id)
                .numbers(&[
                    ("v", vi, "V"),
                    ("requested", b.param("power") * b.parallel_count(), "W"),
                    ("delivered", vi * i, "W"),
                ]),
        );
    }
    Some(())
}

fn read_converter(
    b: &Block,
    output_current: &str,
    efficiency: &Efficiency,
    get: Reading<'_>,
    r: &mut BlockResult,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<()> {
    // Efficiency from its node, or the constant the circuit used.
    let (vi, vo, io) = (r.v_in?, r.v_out?, get(output_current)?);
    let eta = match efficiency {
        Efficiency::Constant(value) => *value,
        Efficiency::Node(node) => get(node)?,
    };
    let p_out = vo * io;
    let i_in = io.max(0.0) * vo / (eta * vi.max(V_FLOOR));
    r.i_out = Some(io);
    r.i_in = Some(i_in);
    r.p_out = Some(p_out);
    r.p_in = Some(vi * i_in);
    r.p_loss = Some(vi * i_in - p_out);
    result_efficiency_range(b, vi, io, diagnostics);
    Some(())
}

/// The result of a custom block: the current at every port was measured by a probe (into the
/// block). Without an output port the block counts as a load, without an input port as a source.
fn custom_result(
    b: &Block,
    circuit: &ProjectCircuit,
    currents: &BTreeMap<String, String>,
    values: &BTreeMap<String, f64>,
    r: &mut BlockResult,
    summary: &mut Summary,
) {
    let (mut i_in, mut i_out, mut p_in, mut p_out) = (None, None, None, None);
    for p in &b.ports {
        let Some(&drawn) = currents
            .get(&p.name)
            .and_then(|key| values.get(key))
            .filter(|x| x.is_finite())
        else {
            continue;
        };
        let Some(&volts) = circuit
            .nets
            .get(&PortRef {
                block: b.id,
                port: p.name.clone(),
            })
            .and_then(|net| values.get(net))
        else {
            continue;
        };
        let add = |total: &mut Option<f64>, x: f64| *total = Some(total.unwrap_or(0.0) + x);
        match p.direction {
            PortDirection::In => {
                add(&mut i_in, drawn);
                add(&mut p_in, volts * drawn);
            }
            PortDirection::Out => {
                add(&mut i_out, -drawn);
                add(&mut p_out, -volts * drawn);
            }
            PortDirection::Gnd => {}
        }
    }
    let (has_in, has_out) = CustomModel::roles(&b.ports);
    (r.i_in, r.i_out, r.p_in, r.p_out) = (i_in, i_out, p_in, p_out);
    match (has_in, has_out) {
        (true, false) => summary.p_loads += p_in.unwrap_or(0.0),
        (false, true) => {
            // Nothing is known about what a source draws: count what it delivers.
            r.p_in = p_out;
            summary.p_sources += p_out.unwrap_or(0.0);
        }
        _ => {}
    }
    r.p_loss = r.p_in.zip(r.p_out).map(|(i, o)| i - o);
    r.eta = match (has_in && has_out, r.p_in, r.p_out) {
        (true, Some(pi), Some(po)) if pi > 1e-12 => Some(po / pi),
        _ => None,
    };
}

/// How far past the end of its curves an operating point may be before it is flagged.
const TOLERANCE: f64 = 0.02;

fn result_efficiency_range(b: &Block, vin: f64, iout: f64, out: &mut Vec<Diagnostic>) {
    if b.curves.is_empty() {
        return;
    }
    let (vmin, vmax) = (b.curves[0].vin, b.curves[b.curves.len() - 1].vin);
    let (mut imin, mut imax) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in b.curves.iter().flat_map(|c| &c.points) {
        imin = imin.min(p.iout);
        imax = imax.max(p.iout);
    }
    // Curves with a single point or a single curve cannot say anything about the other axis.
    // A few percent past the data is still the data: the input of a converter is a little under
    // the source voltage because of the drop on the way, and that must not be a warning.
    let outside =
        |x: f64, lo: f64, hi: f64| x < lo - TOLERANCE * lo.abs() || x > hi + TOLERANCE * hi.abs();
    let vin_out = b.curves.len() > 1 && outside(vin, vmin, vmax);
    let iout_out = outside(iout, imin, imax);
    if vin_out || iout_out {
        out.push(
            Diagnostic::new(Severity::Warning, DiagCode::EfficiencyOutOfRange)
                .at(b.id)
                .numbers(&[("vin", vin, "V"), ("iout", iout, "A")]),
        );
    }
}
