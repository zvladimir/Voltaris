//! Project → circuit: every block becomes behavioral elements; ports on the same net share a
//! node.

use std::collections::BTreeMap;

use voltaris_model::{
    Block, BlockKind, CustomModel, EfficiencyCurve, PortDirection, PortRef, ProfileQuantity,
    Project, Waveform,
};

use crate::custom::port_currents;

use voltaris_solver::{
    branch, call, i, max, min, num, v, Circuit, Element, Expr, SourceValue, GROUND,
};

use crate::{
    assign_nets, expr_from_formula, resistance, BlockNodes, Efficiency, ProjectCircuit, Stamped,
    V_FLOOR,
};

/// A converter output ramps up linearly over this input voltage (smooth undervoltage lockout).
const V_START: f64 = 0.5;
/// Thermal voltage at 27 °C: the one the solver and the netlist of ngspice use for a diode.
const VT: f64 = voltaris_solver::THERMAL_VOLTAGE;

/// The source whose voltage scales what every load draws, from 0 to 1 (see
/// [`BuildOptions::demand`]).
pub const DEMAND: &str = "vxdemand";

/// What the circuit is for.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuildOptions {
    /// The power and current every load asks for are scaled by the voltage of [`DEMAND`] (0 to 1),
    /// to raise the demand from zero.
    pub demand: bool,
    /// Transient run: the sources rise from zero in this many seconds.
    pub startup_ramp: Option<f64>,
    /// Transient run: the loads follow their profiles over `[0, profiles]` seconds.
    pub profiles: Option<f64>,
}

/// A waveform as a `pwl(time, …)` expression. Jumps (equal times) become ramps of `edge`
/// seconds, because `pwl` needs strictly increasing times.
fn pwl_expr(w: &Waveform, edge: f64) -> Expr {
    let mut args = vec![Expr::Time];
    let mut last = f64::NEG_INFINITY;
    for &(t, value) in &w.points {
        let t = if t <= last { last + edge } else { t };
        last = t;
        args.push(num(t));
        args.push(num(value));
    }
    call("pwl", args)
}

/// A formula without names has no environment to look anything up in.
struct NoNames;

impl voltaris_model::Env for NoNames {
    fn var(&self, name: &str) -> Result<f64, voltaris_model::EvalError> {
        Err(voltaris_model::EvalError::UnknownVariable(name.into()))
    }

    fn reference(&self, block: &str, param: &str) -> Result<f64, voltaris_model::EvalError> {
        Err(voltaris_model::EvalError::UnknownReference {
            block: block.into(),
            param: param.into(),
        })
    }
}

/// Efficiency of a converter as an expression of the voltages at `vin` and `vout` and the output
/// current `iout`; a number when it does not depend on them.
fn efficiency_expr(block: &Block, vin: &str, vout: &str, iout: &Expr) -> Expr {
    // A formula over the operating point (the resolver leaves only Vin, Vout, Iout in it).
    if let Some(text) = block.formulas.get("efficiency") {
        let parsed = voltaris_model::parse_formula(text).ok();
        // Without Vin, Vout or Iout it is a number: no need to evaluate it in every iteration.
        if let Some(e) = &parsed {
            let (mut vars, mut refs) = (Vec::new(), Vec::new());
            voltaris_model::names(e, &mut vars, &mut refs);
            if vars.is_empty() && refs.is_empty() {
                if let Ok(x) = voltaris_model::eval(e, &NoNames) {
                    if x.is_finite() {
                        return num(x.clamp(0.01, 1.0));
                    }
                }
            }
        }
        let translated = parsed.and_then(|e| {
            expr_from_formula(&e, &|n| match n {
                "Vin" => Some(v(vin)),
                "Vout" => Some(v(vout)),
                "Iout" => Some(iout.clone()),
                _ => None,
            })
            .ok()
        });
        if let Some(t) = translated {
            // Keep it physical: a formula must not make the converter create energy or stall.
            return max(num(0.01), min(num(1.0), t));
        }
    }
    let curves: &[EfficiencyCurve] = &block.curves;
    if curves.is_empty() {
        return num(block.param("efficiency"));
    }
    let eta_of = |c: &EfficiencyCurve| -> Expr {
        let first = c.points[0];
        let last = c.points[c.points.len() - 1];
        if c.points.len() == 1 {
            return num(first.eta);
        }
        // pwl() extrapolates, so the argument is clamped to hold the end values instead.
        let mut args = vec![min(max(iout.clone(), num(first.iout)), num(last.iout))];
        for p in &c.points {
            args.push(num(p.iout));
            args.push(num(p.eta));
        }
        call("pwl", args)
    };
    if curves.len() == 1 {
        return eta_of(&curves[0]);
    }
    let vs: Vec<f64> = curves.iter().map(|c| c.vin).collect();
    let clamped = min(max(v(vin), num(vs[0])), num(vs[vs.len() - 1]));
    // Linear interpolation between neighbouring curves as a sum of "hat" weights. A weight lists
    // its value at every curve voltage: pwl() extrapolates the end segments, so a weight that
    // stops at its neighbours would go negative elsewhere and the weights would not add up to 1.
    curves
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let mut args = vec![clamped.clone()];
            for (j, x) in vs.iter().enumerate() {
                args.push(num(*x));
                args.push(num(if j == k { 1.0 } else { 0.0 }));
            }
            eta_of(c) * call("pwl", args)
        })
        .reduce(|a, b| a + b)
        .expect("there is a curve")
}

/// Current drawn by a constant-power load of `power` watts at `v` volts (see [`V_FLOOR`]).
pub fn load_current(power: f64, v: f64) -> f64 {
    power * (1.0 / v.max(V_FLOOR)).min(v / (V_FLOOR * V_FLOOR))
}

/// Current of a load block at `v` volts: constant power, constant current and resistance add up.
pub fn block_load_current(block: &Block, v: f64) -> f64 {
    let r = block.param("resistance");
    let count = block.parallel_count();
    load_current(block.param("power") * count, v)
        + block.param("current") * count
        + if r > 0.0 { v * count / r } else { 0.0 }
}

/// Rough voltage of every net, used as the initial guess so that Newton starts on the working
/// (high-voltage) operating point: sources and converters give their setpoints, cables and
/// OR-ing elements pass the voltage on.
fn initial_guess(project: &Project, nets: &BTreeMap<PortRef, String>) -> BTreeMap<String, f64> {
    let net = |b: &Block, port: &str| {
        nets.get(&PortRef {
            block: b.id,
            port: port.into(),
        })
    };
    let mut guess: BTreeMap<String, f64> = BTreeMap::new();
    for b in project.blocks.iter().filter(|b| b.is_enabled()) {
        let setpoint = match b.kind {
            BlockKind::Source => b.param("voltage"),
            BlockKind::Converter => b.param("vout"),
            _ => continue,
        };
        if let Some(n) = net(b, "out") {
            let v = guess.entry(n.clone()).or_insert(setpoint);
            *v = v.max(setpoint);
        }
    }
    // Pass voltages through series passives / OR-ing elements until nothing changes.
    for _ in 0..project.blocks.len() {
        let mut changed = false;
        for b in &project.blocks {
            // A switched-off block passes nothing on: guessing the voltage behind it starts Newton
            // far from the dead net it ends on.
            if !b.is_enabled()
                || !matches!(
                    b.kind,
                    BlockKind::Cable
                        | BlockKind::Fuse
                        | BlockKind::Shunt
                        | BlockKind::Oring
                        | BlockKind::HotSwap
                )
            {
                continue;
            }
            if let (Some(i), Some(o)) = (net(b, "in"), net(b, "out")) {
                if let (Some(&v), false) = (guess.get(i), guess.contains_key(o)) {
                    guess.insert(o.clone(), v);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    guess
}

fn resistor(name: String, a: &str, b: &str, r: f64) -> Element {
    Element::Resistor {
        name,
        a: a.into(),
        b: b.into(),
        r,
    }
}

/// The circuit of `project`, whose parameters are all numbers (formulas resolved).
pub fn build(project: &Project, options: &BuildOptions) -> ProjectCircuit {
    let nets = assign_nets(project);
    let net = |b: &Block, port: &str| -> Option<String> {
        nets.get(&PortRef {
            block: b.id,
            port: port.into(),
        })
        .cloned()
    };
    let ground = || GROUND.to_owned();

    let mut elements: Vec<Element> = Vec::new();
    if options.demand {
        elements.push(Element::VoltageSource {
            name: DEMAND.into(),
            p: "xdemand".into(),
            n: ground(),
            value: SourceValue::Dc(1.0),
        });
    }
    let mut nodes = BTreeMap::new();
    // Result keys beyond the nets and internal nodes that a transient run records.
    let mut extra: Vec<String> = Vec::new();

    for (idx, b) in project.blocks.iter().enumerate() {
        let n = format!("b{idx}");
        let mut bn = BlockNodes {
            in_net: net(b, "in"),
            out_net: net(b, "out"),
            ..BlockNodes::default()
        };
        elements.push(Element::Comment(format!(
            "{:?} \"{}\"",
            b.kind,
            b.name.replace('\n', " ")
        )));
        // A switched-off block is not in the circuit at all: its nets stay as they are, with
        // whatever else is connected to them.
        if !b.is_enabled() {
            elements.push(Element::Comment("switched off".into()));
            bn.off = true;
            nodes.insert(b.id, bn);
            continue;
        }
        match b.kind {
            // Its two ports are one net (see `assign_nets`): nothing to add.
            BlockKind::Junction => {}
            BlockKind::Source => {
                let out = bn.out_net.clone().unwrap_or_default();
                let int = format!("{n}_int");
                let voltage = b.param("voltage");
                elements.push(Element::VoltageSource {
                    name: format!("V{n}"),
                    p: int.clone(),
                    n: ground(),
                    // Switched on at t = 0: the source rises linearly.
                    value: match options.startup_ramp {
                        Some(ramp) => SourceValue::Ramp {
                            rise: ramp.max(1e-9),
                            value: voltage,
                        },
                        None => SourceValue::Dc(voltage),
                    },
                });
                elements.push(resistor(
                    format!("R{n}_s"),
                    &int,
                    &out,
                    resistance(b, "resistance"),
                ));
                bn.stamped = Stamped::Source { internal: int };
            }
            // Every pin is its own series contact: one resistor from its input to its output.
            BlockKind::Connector => {
                let r = resistance(b, "resistance");
                for k in 1..=b.connector_pins() {
                    let a = net(b, &format!("in{k}")).unwrap_or_default();
                    let o = net(b, &format!("out{k}")).unwrap_or_default();
                    elements.push(resistor(format!("R{n}_{k}"), &a, &o, r));
                }
                bn.stamped = Stamped::Connector;
            }
            // A fuse and a shunt are series resistances as well; only their limits differ.
            BlockKind::Cable | BlockKind::Fuse | BlockKind::Shunt => {
                let (a, o) = (
                    bn.in_net.clone().unwrap_or_default(),
                    bn.out_net.clone().unwrap_or_default(),
                );
                let r = resistance(b, "resistance");
                if b.param("inductance") > 0.0 {
                    // Series R then L; the current is measured through R, the node between them
                    // is `internal`.
                    let mid = format!("{n}_mid");
                    elements.push(resistor(format!("R{n}"), &a, &mid, r));
                    elements.push(Element::Inductor {
                        name: format!("L{n}"),
                        a: mid.clone(),
                        b: o,
                        l: b.param("inductance"),
                    });
                    bn.stamped = Stamped::Cable { middle: Some(mid) };
                } else {
                    elements.push(resistor(format!("R{n}"), &a, &o, r));
                    bn.stamped = Stamped::Cable { middle: None };
                }
            }
            BlockKind::Oring => {
                let (a, o) = (
                    bn.in_net.clone().unwrap_or_default(),
                    bn.out_net.clone().unwrap_or_default(),
                );
                let mid = format!("{n}_mid");
                // Saturation current from the forward voltage at 1 A: vf = n Vt ln(1 A / Is).
                // NOTE: with an emission coefficient of 1 a diode of a few tens of millivolts (the
                // ideal-diode controller of an OR-ing) leaks Is = exp(-vf / Vt) backwards, 0.14 A at
                // 50 mV. A sharper knee (n < 1) removes the leak, but it moves where Newton lands in
                // `multichannel` (a hot-swap loaded exactly to its current limit), so it is not
                // applied yet; see the bug list.
                let vf = b.param("vf").clamp(0.05, 3.0);
                let (is, emission) = match b.diode_fit(VT) {
                    Some((is, n)) => (is, n),
                    None => ((-vf / VT).exp(), 1.0),
                };
                elements.push(Element::Diode {
                    name: format!("D{n}"),
                    a,
                    k: mid.clone(),
                    is,
                    n: emission,
                });
                elements.push(resistor(format!("R{n}_on"), &mid, &o, resistance(b, "ron")));
                bn.stamped = Stamped::Oring { middle: mid };
            }
            BlockKind::HotSwap => {
                let (a, o) = (
                    bn.in_net.clone().unwrap_or_default(),
                    bn.out_net.clone().unwrap_or_default(),
                );
                let ron = resistance(b, "ron");
                // 0 means no limit (the same reading as the over-current warning in the engine).
                let ilimit = b.current_limit();
                let ramp = b.param("ramp");
                // Switch on when the input is above the lockout (over a 0.2 V window).
                let enable = min(
                    num(1.0),
                    max(num(0.0), (v(&a) - b.param("uvlo")) / 0.2 + 0.5),
                );
                let gate = if ramp > 0.0 {
                    // The gate follows `enable` as a first-order lag: it reaches ~95 % after `ramp`
                    // and sits exactly at `enable` in an operating point.
                    let g = format!("{n}_g");
                    elements.push(Element::Lag {
                        name: g.clone(),
                        node: g.clone(),
                        input: enable,
                        tau: ramp / 3.0,
                    });
                    min(num(1.0), max(num(0.0), v(g)))
                } else {
                    enable
                };
                // Linear (1 / ron) well below the limit, then a smooth knee at `ilimit`:
                // I = x / (1 + (x / ilimit)^4)^(1/4), written without powers (stiff for ngspice).
                // The linear current gets a node of its own, so the knee reads it instead of
                // evaluating it five times; a probe measures what flows.
                let lin = format!("{n}_x");
                elements.push(Element::VoltageSource {
                    name: format!("B{n}_x"),
                    p: lin.clone(),
                    n: ground(),
                    value: SourceValue::Expr(gate * (v(&a) - v(&o)) / ron),
                });
                let x = v(&lin);
                let through = match ilimit {
                    Some(ilimit) => {
                        let sq = x.clone() / ilimit * x.clone() / ilimit;
                        x / call("sqrt", vec![call("sqrt", vec![num(1.0) + sq.clone() * sq])])
                    }
                    None => x,
                };
                let sense = format!("vsi{n}");
                elements.push(Element::CurrentSource {
                    name: format!("B{n}"),
                    from: a,
                    to: format!("{n}_s"),
                    value: through,
                });
                elements.push(Element::Probe {
                    name: sense.clone(),
                    a: format!("{n}_s"),
                    b: o,
                });
                bn.stamped = Stamped::HotSwap {
                    current: branch(&sense),
                };
            }
            BlockKind::Load => {
                let a = bn.in_net.clone().unwrap_or_default();
                // In a transient run a load follows its profile: the profile value replaces the
                // number of the parameter it drives.
                let driven = options.profiles.and_then(|stop| {
                    let p = project.profile_of(b)?;
                    let w = p.waveform(stop).ok()?;
                    Some((p.quantity, pwl_expr(&w, (stop * 1e-6).max(1e-9))))
                });
                // The parameters describe one load: `count` of them are in parallel.
                let count = b.parallel_count();
                let scaled = |e: Expr| {
                    if count == 1.0 {
                        e
                    } else {
                        e * num(count)
                    }
                };
                let power = scaled(match &driven {
                    Some((ProfileQuantity::Power, e)) => e.clone(),
                    _ => num(b.param("power")),
                });
                // Starting from zero, the loads come on after the sources are up (linearly between
                // two and three times the ramp). Constant-power loads draw `P / V`, which is huge
                // at a few tenths of a volt: switched on from the start they hold the start-up of
                // a current-limited supply (a hot-swap) at that collapsed state for ever.
                let on = options.startup_ramp.map(|ramp| {
                    let ramp = ramp.max(1e-9);
                    min(num(1.0), max(num(0.0), (Expr::Time - 2.0 * ramp) / ramp))
                });
                let gated = |e: Expr| match &on {
                    Some(on) => e * on.clone(),
                    None => e,
                };
                let mut expr = gated(
                    power
                        * min(
                            num(1.0) / max(v(&a), num(V_FLOOR)),
                            v(&a) / (V_FLOOR * V_FLOOR),
                        ),
                );
                match &driven {
                    Some((ProfileQuantity::Current, e)) => expr = expr + gated(scaled(e.clone())),
                    // A constant-current load fades out below V_FLOOR, so that a net it cannot be
                    // supplied on does not go to minus billions of volts. Above it nothing changes.
                    _ if b.param("current") != 0.0 => {
                        expr = expr
                            + gated(
                                scaled(num(b.param("current")))
                                    * min(num(1.0), max(v(&a), num(0.0)) / V_FLOOR),
                            )
                    }
                    _ => {}
                }
                let mut capacitor = None;
                if b.param("capacitance") > 0.0 {
                    // Capacitor behind a probe, so its charging current can be read. The ESR sits
                    // between the net and the capacitor.
                    let sense = format!("vsc{n}");
                    let plate = if b.param("esr") > 0.0 {
                        elements.push(resistor(
                            format!("R{n}_esr"),
                            &a,
                            &format!("{n}_esr"),
                            b.param("esr") / count,
                        ));
                        format!("{n}_esr")
                    } else {
                        a.clone()
                    };
                    elements.push(Element::Capacitor {
                        name: format!("C{n}"),
                        a: plate,
                        b: format!("{n}_cap"),
                        c: b.param("capacitance") * count,
                    });
                    elements.push(Element::Probe {
                        name: sense.clone(),
                        a: format!("{n}_cap"),
                        b: ground(),
                    });
                    extra.push(branch(&sense));
                    capacitor = Some(branch(&sense));
                }
                // In a demand sweep the power and current a load asks for rise from zero; a
                // resistance has one operating point anyway and stays as it is.
                if options.demand {
                    expr = v("xdemand") * expr;
                }
                if b.param("resistance") > 0.0 {
                    // Parallel resistances: count of them is `R / count`.
                    expr = if count == 1.0 {
                        expr + v(&a) / b.param("resistance")
                    } else {
                        expr + v(&a) * num(count) / b.param("resistance")
                    };
                }
                let mut draws = None;
                if driven.is_some() {
                    // Following a profile, the current is only known in the circuit: a probe in
                    // series measures it.
                    let sense = format!("vsl{n}");
                    elements.push(Element::CurrentSource {
                        name: format!("B{n}"),
                        from: a,
                        to: format!("{n}_s"),
                        value: expr,
                    });
                    elements.push(Element::Probe {
                        name: sense.clone(),
                        a: format!("{n}_s"),
                        b: ground(),
                    });
                    draws = Some(branch(&sense));
                } else {
                    // Otherwise the results compute it from the voltage (`block_load_current`):
                    // every element and node less makes ngspice faster.
                    elements.push(Element::CurrentSource {
                        name: format!("B{n}"),
                        from: a,
                        to: ground(),
                        value: expr,
                    });
                }
                bn.stamped = Stamped::Load { draws, capacitor };
            }
            BlockKind::Custom => {
                // Every port draws the current its formula gives, from the net into the block;
                // a probe in series measures it for the results.
                let first = |d| b.ports.iter().find(|p| p.direction == d);
                bn.in_net = first(PortDirection::In).and_then(|p| net(b, &p.name));
                bn.out_net = first(PortDirection::Out).and_then(|p| net(b, &p.name));
                let mut currents_into = BTreeMap::new();
                let (_, has_out) = CustomModel::roles(&b.ports);
                let currents = b
                    .custom
                    .as_ref()
                    .map(|m| port_currents(b, m, &|p| net(b, p)))
                    .unwrap_or_default();
                for (k, port) in b.ports.iter().enumerate() {
                    // A ground port is the reference itself: nothing to measure.
                    let Some(outer) =
                        net(b, &port.name).filter(|_| port.direction != PortDirection::Gnd)
                    else {
                        continue;
                    };
                    let mut value = currents.get(&port.name).cloned().unwrap_or(num(0.0));
                    // A load asks for less while the demand rises from zero.
                    if options.demand && !has_out {
                        value = v("xdemand") * value;
                    }
                    let (mid, sense) = (format!("{n}_p{k}"), format!("vsx{n}_{k}"));
                    elements.push(Element::CurrentSource {
                        name: format!("B{n}_{k}"),
                        from: outer,
                        to: mid.clone(),
                        value,
                    });
                    elements.push(Element::Probe {
                        name: sense.clone(),
                        a: mid,
                        b: ground(),
                    });
                    extra.push(branch(&sense));
                    currents_into.insert(port.name.clone(), branch(&sense));
                }
                bn.stamped = Stamped::Custom {
                    currents: currents_into,
                };
            }
            BlockKind::Converter => {
                let (a, o) = (
                    bn.in_net.clone().unwrap_or_default(),
                    bn.out_net.clone().unwrap_or_default(),
                );
                let (oint, eta) = (format!("{n}_oint"), format!("{n}_eta"));
                let rout = resistance(b, "rout");
                // A probe after the droop resistance measures the output current. (Written out
                // from the node voltages instead, it would save a little more, but it moves where
                // Newton lands in schemes with several operating points; see
                // `crates/voltaris-bench/BASELINE.md`, stage 6.)
                let sense = format!("vso{n}");
                let io = i(&sense);
                // Ideal output behind a droop resistance, so parallel converters share current.
                elements.push(Element::VoltageSource {
                    name: format!("B{n}_v"),
                    p: oint.clone(),
                    n: ground(),
                    value: SourceValue::Expr(
                        num(b.param("vout")) * min(num(1.0), max(v(&a), num(0.0)) / V_START),
                    ),
                });
                // The droop resistance grows to 10 kOhm as the input dies, so that a converter
                // without input (a hot-swap before it is off) does not pull the bus it is tied to
                // down to zero through its droop resistance: that short made such schemes fail.
                // With the input up it is exactly `rout`.
                let up = min(num(1.0), max(v(&a), num(0.0)) / V_START);
                let os = format!("{n}_os");
                elements.push(Element::CurrentSource {
                    name: format!("B{n}_ro"),
                    from: oint.clone(),
                    to: os.clone(),
                    value: (v(&oint) - v(&os))
                        / (num(rout) + num(1e4) * (num(1.0) - up.clone()) * (num(1.0) - up)),
                });
                elements.push(Element::Probe {
                    name: sense.clone(),
                    a: format!("{n}_os"),
                    b: o.clone(),
                });
                let efficiency = efficiency_expr(b, &a, &o, &io);
                // A constant goes straight into the input current; an efficiency that depends on
                // the operating point gets a node, so that the results can read it.
                let (efficiency_seen, eta_term) = match efficiency.as_num() {
                    Some(value) => (Efficiency::Constant(value), efficiency),
                    None => {
                        elements.push(Element::VoltageSource {
                            name: format!("B{n}_eta"),
                            p: eta.clone(),
                            n: ground(),
                            value: SourceValue::Expr(efficiency),
                        });
                        (Efficiency::Node(eta.clone()), v(&eta))
                    }
                };
                // Input current from the energy balance: Iin = Pout / (eta * Vin).
                elements.push(Element::CurrentSource {
                    name: format!("B{n}_in"),
                    from: a.clone(),
                    to: ground(),
                    value: max(io, num(0.0)) * v(&o) / (eta_term * max(v(&a), num(V_FLOOR))),
                });
                if b.param("cin") > 0.0 {
                    elements.push(Element::Capacitor {
                        name: format!("C{n}_in"),
                        a: a.clone(),
                        b: ground(),
                        c: b.param("cin"),
                    });
                }
                if b.param("cout") > 0.0 {
                    elements.push(Element::Capacitor {
                        name: format!("C{n}_out"),
                        a: o,
                        b: ground(),
                        c: b.param("cout"),
                    });
                }
                bn.stamped = Stamped::Converter {
                    internal: oint,
                    output_current: branch(&sense),
                    efficiency: efficiency_seen,
                };
            }
        }
        nodes.insert(b.id, bn);
    }

    // Leak from every net to ground; keeps floating nets from making the matrix singular.
    elements.push(Element::Comment(
        "auxiliary: leak to ground on every net".into(),
    ));
    let mut seen: Vec<&String> = nets.values().collect();
    seen.sort();
    seen.dedup();
    for name in seen {
        elements.push(resistor(format!("Rxleak_{name}"), name, GROUND, LEAK));
    }
    // Not for a start from zero: there the guess would be taken as the initial state.
    let guess = if options.startup_ramp.is_some() {
        BTreeMap::new()
    } else {
        initial_guess(project, &nets)
    };

    // What a transient run records: every net and every internal node the results read.
    let mut record: Vec<String> = nets.values().cloned().collect();
    for bn in nodes.values() {
        record.extend(bn.recorded());
    }
    record.sort();
    record.dedup();
    record.extend(extra);

    ProjectCircuit {
        circuit: Circuit {
            elements,
            record,
            guess,
            parameter: options.demand.then(|| DEMAND.to_owned()),
        },
        nodes,
        nets,
    }
}

/// Resistance of the leak from a net to ground.
const LEAK: f64 = 1e9;

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use voltaris_model::{Op, PortRef, Pos, Uuid, Wire};
    use voltaris_solver::{branch, Element};

    use super::*;

    /// The contract with the engine: every result key a block's nodes name is the current through
    /// a probe or a voltage source that the circuit really has.
    #[test]
    fn the_result_keys_of_every_block_name_an_element_of_the_circuit() {
        let mut project = Project::default();
        let mut previous: Option<Uuid> = None;
        for (i, (kind, params)) in [
            (BlockKind::Source, vec![]),
            (BlockKind::Converter, vec![]),
            (BlockKind::HotSwap, vec![]),
            (BlockKind::Oring, vec![]),
            (BlockKind::Cable, vec![("inductance", 1e-6)]),
            (BlockKind::Load, vec![("capacitance", 1e-3)]),
        ]
        .into_iter()
        .enumerate()
        {
            let mut block = Block::new(kind, format!("B{i}"));
            for (k, v) in params {
                block.params.insert(k.into(), v);
            }
            let id = block.id;
            project
                .apply(Op::AddBlock {
                    block,
                    pos: Pos { x: 0.0, y: 0.0 },
                })
                .unwrap();
            if let Some(from) = previous {
                let end = |block, port: &str| PortRef {
                    block,
                    port: port.into(),
                };
                project
                    .apply(Op::Connect {
                        wire: Wire {
                            id: Uuid::new_v4(),
                            bend: None,
                            from: end(from, "out"),
                            to: end(id, "in"),
                        },
                    })
                    .unwrap();
            }
            previous = Some(id);
        }
        let built = build(&project, &BuildOptions::default());
        let currents: BTreeSet<String> = built
            .circuit
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Probe { name, .. } | Element::VoltageSource { name, .. } => {
                    Some(branch(name))
                }
                _ => None,
            })
            .collect();
        let mut checked = 0;
        for nodes in built.nodes.values() {
            let keys: Vec<&String> = match &nodes.stamped {
                Stamped::HotSwap { current } => vec![current],
                Stamped::Converter { output_current, .. } => vec![output_current],
                Stamped::Load { draws, capacitor } => draws.iter().chain(capacitor).collect(),
                Stamped::Custom { currents } => currents.values().collect(),
                _ => Vec::new(),
            };
            for key in keys {
                assert!(
                    currents.contains(key),
                    "{key} is not a current of the circuit"
                );
                checked += 1;
            }
        }
        assert!(checked >= 3, "only {checked} result keys were checked");
    }
}
