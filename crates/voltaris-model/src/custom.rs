//! The model of a custom block: what the user writes instead of a built-in behaviour.
//!
//! A custom block has ports and parameters like any block. Its behaviour is one formula per
//! port: the current that flows from the net into the block at that port, as a function of the
//! voltages at the ports (`V_in`, `V_out`, …), the parameters of the block, named intermediate
//! values ([`Definition`]) and data tables ([`Table`]). Everything is static: there are no
//! internal states, so the same model gives the same answer for the same voltages.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{is_reserved_name, is_valid_name, names, parse_formula_with, Port, PortDirection};

/// Most points a table may hold in total.
pub const MAX_TABLE_POINTS: usize = 10_000;

/// A named intermediate value, usable in the definitions after it and in the port formulas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Definition {
    pub name: String,
    pub formula: String,
}

/// Data of a measured curve (`ys` empty) or surface, interpolated linearly. Outside the data the
/// edge values hold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Table {
    /// First argument, strictly increasing.
    pub xs: Vec<f64>,
    /// Second argument, strictly increasing; empty for a table of one argument.
    #[serde(default)]
    pub ys: Vec<f64>,
    /// One value per point; for two arguments `values[iy * xs.len() + ix]`.
    pub values: Vec<f64>,
}

impl Table {
    /// Number of arguments the table function takes.
    pub fn arity(&self) -> usize {
        if self.ys.is_empty() {
            1
        } else {
            2
        }
    }

    fn check(&self) -> bool {
        let increasing =
            |v: &[f64]| v.iter().all(|x| x.is_finite()) && v.windows(2).all(|w| w[0] < w[1]);
        let expected = self.xs.len() * self.ys.len().max(1);
        !self.xs.is_empty()
            && expected <= MAX_TABLE_POINTS
            && increasing(&self.xs)
            && increasing(&self.ys)
            && self.values.len() == expected
            && self.values.iter().all(|x| x.is_finite())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CustomModel {
    #[serde(default)]
    pub defs: Vec<Definition>,
    /// Port → formula of the current from the net into the block (positive: the block takes
    /// current). A port without a formula takes none.
    #[serde(default)]
    pub currents: BTreeMap<String, String>,
    /// Data tables by name; a table is a function of that name in the formulas.
    #[serde(default)]
    pub tables: BTreeMap<String, Table>,
}

// `Table` holds floats, so `Eq` cannot be derived for the model; two models are equal when the
// numbers are bitwise the same, which is what undo needs.
impl Eq for Table {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomError {
    /// A formula for something that is not a port of the block.
    UnknownPort(String),
    /// A table or definition name that cannot be used.
    BadName(String),
    /// A table with unordered, missing or too many data.
    BadTable(String),
    /// A formula that cannot be read (where, message).
    Formula(String, String),
    /// A formula uses a name that is not a port voltage, a parameter, an earlier definition.
    UnknownName(String, String),
    /// A table function called with the wrong number of arguments or a reference to a block.
    BadCall(String),
}

impl fmt::Display for CustomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownPort(p) => write!(f, "{p} is not a port of the block"),
            Self::BadName(n) => write!(f, "the name {n} cannot be used"),
            Self::BadTable(n) => write!(f, "table {n} has unordered or missing data"),
            Self::Formula(w, m) => write!(f, "{w}: {m}"),
            Self::UnknownName(w, n) => write!(f, "{w}: unknown name {n}"),
            Self::BadCall(w) => write!(f, "{w}: references to other blocks are not allowed"),
        }
    }
}

impl std::error::Error for CustomError {}

/// The name of the variable that holds the voltage at a port.
pub fn port_voltage_name(port: &str) -> String {
    format!("V_{port}")
}

impl CustomModel {
    /// The tables as (name, arguments) for the formula parser.
    pub fn functions(&self) -> Vec<(&str, usize)> {
        self.tables
            .iter()
            .map(|(n, t)| (n.as_str(), t.arity()))
            .collect()
    }

    /// Checks the model against the ports and parameters of its block.
    pub fn validate(
        &self,
        ports: &[Port],
        params: &BTreeMap<String, f64>,
    ) -> Result<(), CustomError> {
        let voltages: Vec<String> = ports.iter().map(|p| port_voltage_name(&p.name)).collect();
        let taken = |n: &str| {
            params.contains_key(n) || voltages.iter().any(|v| v == n) || is_reserved_name(n)
        };
        for (name, table) in &self.tables {
            if !is_valid_name(name) || taken(name) || self.defs.iter().any(|d| &d.name == name) {
                return Err(CustomError::BadName(name.clone()));
            }
            if !table.check() {
                return Err(CustomError::BadTable(name.clone()));
            }
        }
        for (i, d) in self.defs.iter().enumerate() {
            if !is_valid_name(&d.name)
                || taken(&d.name)
                || self.defs[..i].iter().any(|o| o.name == d.name)
            {
                return Err(CustomError::BadName(d.name.clone()));
            }
        }
        let functions = self.functions();
        let check = |what: String, text: &str, known: &[&str]| -> Result<(), CustomError> {
            let e = parse_formula_with(text, &functions)
                .map_err(|e| CustomError::Formula(what.clone(), e.to_string()))?;
            let (mut vars, mut refs) = (Vec::new(), Vec::new());
            names(&e, &mut vars, &mut refs);
            if !refs.is_empty() {
                return Err(CustomError::BadCall(what));
            }
            for v in vars {
                let known =
                    known.contains(&v.as_str()) || params.contains_key(&v) || voltages.contains(&v);
                if !known {
                    return Err(CustomError::UnknownName(what, v));
                }
            }
            Ok(())
        };
        for (i, d) in self.defs.iter().enumerate() {
            let earlier: Vec<&str> = self.defs[..i].iter().map(|o| o.name.as_str()).collect();
            check(d.name.clone(), &d.formula, &earlier)?;
        }
        let all: Vec<&str> = self.defs.iter().map(|d| d.name.as_str()).collect();
        for (port, text) in &self.currents {
            if !ports.iter().any(|p| &p.name == port) {
                return Err(CustomError::UnknownPort(port.clone()));
            }
            check(format!("current at {port}"), text, &all)?;
        }
        Ok(())
    }

    /// Whether the block has an input port and an output port; with neither it is a source,
    /// with no output a load.
    pub fn roles(ports: &[Port]) -> (bool, bool) {
        let has = |d| ports.iter().any(|p| p.direction == d);
        (has(PortDirection::In), has(PortDirection::Out))
    }
}
