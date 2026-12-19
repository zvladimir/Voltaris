//! Named numbers for formulas and the rules for their names.

use serde::{Deserialize, Serialize};

use crate::is_function;

/// A named number usable in formulas (`vbat = 12 V`) and as a sweep axis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Variable {
    pub name: String,
    /// The last number, or the fallback while `formula` does not resolve.
    pub value: f64,
    /// Display unit (`V`, `A`, `W`, …); not checked yet.
    pub unit: String,
    /// A formula over other variables (`rlim * 10 / 1000.5`); it replaces `value`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
}

/// Names a formula may not use for a variable.
pub fn is_reserved_name(name: &str) -> bool {
    matches!(name, "Vin" | "Vout" | "Iout") || is_function(name)
}

/// A letter or `_`, then letters, digits or `_`.
pub fn is_valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}
