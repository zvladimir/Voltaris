//! The circuit of a project as elements: what every engine calculates.
//!
//! [`build`] turns a project (formulas already resolved) into a [`ProjectCircuit`]: nodes and elements
//! with expressions over node voltages, element currents and time. The ngspice engine writes it as
//! netlist text (`voltaris-engine`); the engine of our own (`voltaris-solver`) reads the elements directly. Per
//! block, [`BlockNodes`] says where the results of the block are.
//!
//! Auxiliary elements (leak resistors, minimum resistances) are named with an `x` prefix.

mod build;
mod custom;
mod formula;
mod nets;

use std::collections::BTreeMap;

use voltaris_model::{Block, PortRef, Uuid};
use voltaris_solver::Circuit;

pub use build::{block_load_current, build, load_current, BuildOptions, DEMAND};
pub use formula::expr_from_formula;
pub use nets::assign_nets;

/// Smallest resistance used in series with ideal sources, so parallel sources stay solvable.
pub const R_MIN: f64 = 1e-3;
/// The resistance parameter `key` of a block as the circuit stamps it (never below [`R_MIN`]).
/// The engine reads results back with the same value, so both call this.
pub fn resistance(block: &Block, key: &str) -> f64 {
    block.param(key).max(R_MIN)
}

/// Below this voltage a constant-power load stops drawing P/V and its current falls linearly to
/// zero (continuous at the floor). Without that, a load behind a resistive path has a second,
/// collapsed operating point (V ≈ 0, I = P/V_FLOOR) that Newton iteration can land on.
pub const V_FLOOR: f64 = 0.1;

/// Node names a block's elements use; post-processing reads results from them. What a block of
/// each kind leaves to read is a variant of [`Stamped`]: `build` makes it, the engine matches on
/// it, and the compiler keeps the two in step.
#[derive(Debug, Clone, Default)]
pub struct BlockNodes {
    /// The block is switched off: it has no elements, its ports are open.
    pub off: bool,
    pub in_net: Option<String>,
    pub out_net: Option<String>,
    pub stamped: Stamped,
}

/// Where the results of a block are, by kind. Results are keyed like the solver's output: a node
/// name for a voltage, `<source>#branch` for the current through a voltage source or probe.
#[derive(Debug, Clone, Default)]
pub enum Stamped {
    /// Nothing of its own to read: a junction (a point on a net) or a block that is switched off.
    #[default]
    Nothing,
    /// The node behind the source's own resistance.
    Source { internal: String },
    /// A cable; the node between its resistor and inductor when it has an inductance.
    Cable { middle: Option<String> },
    /// An OR-ing element: the node between its diode and its on-resistance.
    Oring { middle: String },
    /// The result that is the current through the switch, in amperes.
    HotSwap { current: String },
    /// A connector: one series resistance per pin, read from the pin nets.
    Connector,
    Load {
        /// The result that is the current the load itself draws, when it follows a profile
        /// (otherwise the engine computes it from the voltage).
        draws: Option<String>,
        /// The result that is the charging current of the load's capacitor.
        capacitor: Option<String>,
    },
    Converter {
        /// The ideal output node, behind the droop resistance.
        internal: String,
        /// The result that is the output current, in amperes.
        output_current: String,
        efficiency: Efficiency,
    },
    /// Port name → the result that is the current into the block at that port, in amperes.
    Custom { currents: BTreeMap<String, String> },
}

/// The efficiency of a converter as the circuit used it.
#[derive(Debug, Clone)]
pub enum Efficiency {
    Constant(f64),
    /// The efficiency depends on the operating point: the voltage of this node equals it.
    Node(String),
}

impl BlockNodes {
    /// The nodes and results a transient run has to record for this block.
    pub fn recorded(&self) -> Vec<String> {
        match &self.stamped {
            Stamped::Nothing | Stamped::Custom { .. } | Stamped::Connector => Vec::new(),
            Stamped::Source { internal } => vec![internal.clone()],
            Stamped::Cable { middle } => middle.iter().cloned().collect(),
            Stamped::Oring { middle } => vec![middle.clone()],
            Stamped::HotSwap { current } => vec![current.clone()],
            Stamped::Load { draws, .. } => draws.iter().cloned().collect(),
            Stamped::Converter {
                internal,
                output_current,
                efficiency,
            } => {
                let mut keys = vec![internal.clone(), output_current.clone()];
                if let Efficiency::Node(node) = efficiency {
                    keys.push(node.clone());
                }
                keys
            }
        }
    }
}

/// The circuit of a project: the elements the solver reads, and where the results of each block
/// are.
#[derive(Debug, Clone)]
pub struct ProjectCircuit {
    pub circuit: Circuit,
    pub nodes: BTreeMap<Uuid, BlockNodes>,
    /// Port → net name, for diagnostics.
    pub nets: BTreeMap<PortRef, String>,
}

impl ProjectCircuit {
    /// Whether a solution is near the working operating point: no net ended below half its
    /// guess or far above it. A constant-power load behind a resistance has an operating point
    /// above half the open-circuit voltage (the working one) and others below; with the sources
    /// off, a load can also be "satisfied" by a net at thousands of volts and a milliampere.
    pub fn plausible(&self, values: &BTreeMap<String, f64>) -> bool {
        self.circuit.guess.iter().all(|(net, &g)| {
            g <= V_FLOOR
                || values
                    .get(net)
                    .is_some_and(|&v| v.is_finite() && v >= 0.5 * g && v <= 2.0 * g + 1.0)
        })
    }
}
