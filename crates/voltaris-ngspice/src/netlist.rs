//! Netlist text for ngspice, written from the elements of a [`Circuit`].

use std::fmt::Write as _;

use voltaris_circuit::{BuildOptions, ProjectCircuit};
use voltaris_model::Project;
use voltaris_solver::{v, Circuit, Element, Expr, SourceValue, GROUND};

use voltaris_circuit::DEMAND;

/// Resistance of the leak that keeps the node of a lag from floating.
const R_LEAK: f64 = 1e9;

/// Extra `.options` lines tried on successive attempts after a failure.
pub const OPTION_LADDER: &[&str] = &[
    "",
    ".options itl1=500 itl2=200 gminsteps=50",
    ".options itl1=1000 itl2=500 gmin=1e-9 gminsteps=100 srcsteps=100 reltol=1e-4",
];

pub struct Netlist {
    /// What the text is written from; the results are read through it.
    pub circuit: ProjectCircuit,
    /// Netlist body without the `.control` section and options; see [`Netlist::render`].
    body: String,
    /// Vectors a transient run records (`v(n3)`, `i(vsb0_in)`).
    pub probes: Vec<String>,
}

impl Netlist {
    /// Full netlist text for one attempt (`options` is a `.options` line or empty).
    pub fn render(&self, options: &str) -> String {
        let mut text = self.body.clone();
        self.push_nodesets(&mut text);
        Self::finish_op(text, options)
    }

    /// The loads' demand swept up to full (`dc` over [`DEMAND`]) in [`DEMAND_STEPS`] steps,
    /// every point starting from the one before, and every vector written to [`SWEEP_FILE`] (an
    /// ASCII rawfile: `wrdata` takes seconds for thousands of vectors, `write` milliseconds). For
    /// a netlist from [`build_demand`]. The first point (one step of demand, not zero: with no
    /// current an OR-ing diode leaves its node undefined) is found with the initial guess, where a
    /// light load has just one operating point; ngspice applies `.nodeset` to that point only.
    pub fn render_demand_sweep(&self) -> String {
        let mut text = self.body.clone();
        self.push_nodesets(&mut text);
        let step = num(1.0 / f64::from(DEMAND_STEPS));
        let _ = write!(
            text,
            ".control\nset numdgt=15\nset filetype=ascii\n\
             dc {DEMAND} {step} 1 {step}\nwrite {SWEEP_FILE}\n.endc\n.end\n",
        );
        text
    }

    fn push_nodesets(&self, text: &mut String) {
        for (net, v) in &self.circuit.circuit.guess {
            let _ = writeln!(text, ".nodeset v({net})={}", num(*v));
        }
    }

    fn finish_op(mut text: String, options: &str) -> String {
        if !options.is_empty() {
            text.push_str(options);
            text.push('\n');
        }
        text.push_str(".control\nset numdgt=15\nop\nprint all\n.endc\n.end\n");
        text
    }

    /// Transient run: `tran`, resample on an even grid, write all probes to [`TRAN_FILE`].
    pub fn render_tran(&self, t_step: f64, t_stop: f64, uic: bool, options: &str) -> String {
        let mut text = self.body.clone();
        self.push_nodesets(&mut text);
        if !options.is_empty() {
            text.push_str(options);
            text.push('\n');
        }
        let probes = self.probes.join(" ");
        let uic = if uic { " uic" } else { "" };
        let _ = write!(
            text,
            ".control\nset numdgt=15\nset wr_singlescale\nset wr_vecnames\n\
             tran {step} {stop} 0 {step}{uic}\nlinearize {probes}\nwrdata {TRAN_FILE} {probes}\n.endc\n.end\n",
            step = num(t_step),
            stop = num(t_stop),
        );
        text
    }
}

/// The vector a transient run records for a result key: `v(node)`, or `i(source)` for a current.
pub fn probe(key: &str) -> String {
    match key.strip_suffix("#branch") {
        Some(source) => format!("i({source})"),
        None => format!("v({key})"),
    }
}

/// File a transient run writes its vectors to (in ngspice's working directory).
pub const TRAN_FILE: &str = "tran.txt";

/// Rawfile a demand sweep writes its vectors to (see [`Netlist::render_demand_sweep`]).
pub const SWEEP_FILE: &str = "sweep.raw";

/// Steps of the demand sweep from no load to the full load.
pub const DEMAND_STEPS: u32 = 20;

fn num(x: f64) -> String {
    format!("{x}")
}

/// Netlist text of the circuit's elements.
fn write_body(circuit: &Circuit) -> String {
    // Tight tolerances: block currents are computed from differences of large node voltages.
    let mut body = String::from(
        "* Voltaris netlist (generated)\n.options reltol=1e-6 vntol=1e-9 abstol=1e-12\n",
    );
    for element in &circuit.elements {
        match element {
            Element::Comment(text) => {
                let _ = writeln!(body, "* {text}");
            }
            Element::Resistor { name, a, b, r } => {
                let _ = writeln!(body, "{name} {a} {b} {}", num(*r));
            }
            Element::Capacitor { name, a, b, c } => {
                let _ = writeln!(body, "{name} {a} {b} {}", num(*c));
            }
            Element::Inductor { name, a, b, l } => {
                let _ = writeln!(body, "{name} {a} {b} {}", num(*l));
            }
            Element::Diode { name, a, k, is, n } => {
                if *is > 1e-6 {
                    // A diode that drops tens of millivolts has a large saturation current, and the
                    // junction model would leak it backwards when blocked. The same law as the
                    // own solver's: exponential forward, fading to nothing in reverse.
                    let vd = format!("v({a},{k})");
                    // Past `DIODE_I_MAX` the law goes on as a straight line, as in the own solver,
                    // so the exponential never overflows while Newton iterates. The numbers are
                    // the solver's own.
                    let nvt = n * voltaris_solver::THERMAL_VOLTAGE;
                    let xm = (voltaris_solver::DIODE_I_MAX / is + 1.0).ln();
                    let fade = voltaris_solver::DIODE_REVERSE_FADE;
                    let _ = writeln!(
                        body,
                        "B{name} {a} {k} I = {is}*(exp(min({vd}/{nvt},{xm}))-1+exp(min({vd}/{nvt},{xm}))*max({vd}/{nvt}-{xm},0))/(1+exp(-max(min({vd}/{fade},40),-40)))",
                        is = num(*is),
                        nvt = num(nvt),
                        xm = num(xm),
                        fade = num(fade),
                    );
                } else {
                    let model = format!("DORING{}", name.strip_prefix('D').unwrap_or(name));
                    let _ = writeln!(body, ".model {model} D(IS={} N={})", num(*is), num(*n));
                    let _ = writeln!(body, "{name} {a} {k} {model}");
                }
            }
            Element::VoltageSource { name, p, n, value } => match value {
                SourceValue::Dc(x) => {
                    let _ = writeln!(body, "{name} {p} {n} DC {}", num(*x));
                }
                SourceValue::Ramp { rise, value } => {
                    let _ = writeln!(
                        body,
                        "{name} {p} {n} PWL(0 0 {} {})",
                        num(*rise),
                        num(*value)
                    );
                }
                SourceValue::Expr(e) => {
                    let _ = writeln!(body, "{name} {p} {n} V = {e}");
                }
            },
            Element::CurrentSource {
                name,
                from,
                to,
                value,
            } => {
                let _ = writeln!(body, "{name} {from} {to} I = {value}");
            }
            Element::Probe { name, a, b } => {
                let _ = writeln!(body, "{name} {a} {b} 0");
            }
            Element::Lag {
                name,
                node,
                input,
                tau,
            } => {
                // A capacitor of 1 F with a controlled current: C dv/dt = (input - v) / tau.
                let _ = writeln!(body, "C{name} {node} {GROUND} 1");
                let _ = writeln!(body, "R{name} {node} {GROUND} {}", num(R_LEAK));
                let lag: Expr = (v(node) - input.clone()) / *tau;
                let _ = writeln!(body, "B{name} {node} {GROUND} I = {lag}");
            }
        }
    }
    body
}

pub fn build(project: &Project) -> Netlist {
    build_with(project, None, None)
}

/// Like [`build`], with the power and current every load asks for scaled by the voltage of
/// [`DEMAND`] (0 to 1), for [`Netlist::render_demand_sweep`].
pub fn build_demand(project: &Project) -> Netlist {
    from_circuit(voltaris_circuit::build(
        project,
        &BuildOptions {
            demand: true,
            ..BuildOptions::default()
        },
    ))
}

/// Like [`build`]; the sources can ramp up from zero over `startup_ramp` seconds, and loads follow
/// their profiles over `[0, profiles]` seconds.
pub fn build_with(project: &Project, startup_ramp: Option<f64>, profiles: Option<f64>) -> Netlist {
    let options = BuildOptions {
        demand: false,
        startup_ramp,
        profiles,
    };
    from_circuit(voltaris_circuit::build(project, &options))
}

fn from_circuit(circuit: ProjectCircuit) -> Netlist {
    let probes = circuit
        .circuit
        .record
        .iter()
        .map(|key| probe(key))
        .collect();
    Netlist {
        body: write_body(&circuit.circuit),
        probes,
        circuit,
    }
}
