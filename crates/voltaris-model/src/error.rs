//! Errors of the edit layer.

use crate::{PortRef, Uuid};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    UnknownBlock(Uuid),
    UnknownWire(Uuid),
    UnknownPort(PortRef),
    UnknownParam(String),
    DuplicateId(Uuid),
    /// Only `Out` → `In` connections are allowed.
    BadDirection,
    SelfLoop,
    DuplicateWire,
    InvalidValue,
    InvalidCurves,
    BadFormula(String),
    UnknownLimit(String),
    /// A range needs finite `min <= max`.
    BadRange,
    /// Variable names are identifiers, not reserved, and match the op's `name`.
    BadVariable(String),
    UnknownScenario(Uuid),
    BadComponent,
    /// A profile with non-finite values, unordered times or an impossible shape.
    BadProfile,
    UnknownProfile(Uuid),
    /// A chart with a size outside the limits or too many curves.
    BadChart,
    UnknownChart(Uuid),
    /// A table with a size outside the limits, too many rows or columns, or repeated columns.
    BadTable,
    UnknownTable(Uuid),
    /// A text field that is too long or has a size or font outside the limits.
    BadText,
    UnknownText(Uuid),
    BadPage,
    UnknownPage(Uuid),
    /// A group with an empty or too long name.
    BadGroup,
    /// A block name that is empty, has control characters, is too long or is used by another block.
    BadName,
    UnknownGroup(Uuid),
    /// The block is in a group already; ungroup it first.
    BlockInGroup(Uuid),
    /// The group has no blocks, so there is nothing to clone.
    EmptyGroup(Uuid),
    /// A geometry with an unusable number, or one set on a block that is not a cable.
    BadGeometry,
    /// The resistance of a cable with a geometry follows from the geometry.
    ResistanceFromGeometry,
    /// The model of a custom block is not acceptable.
    BadCustom(String),
    NothingToUndo,
    NothingToRedo,
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownBlock(id) => write!(f, "unknown block {id}"),
            Self::UnknownWire(id) => write!(f, "unknown wire {id}"),
            Self::UnknownPort(p) => write!(f, "unknown port {}.{}", p.block, p.port),
            Self::UnknownParam(k) => write!(f, "unknown parameter {k}"),
            Self::DuplicateId(id) => write!(f, "id {id} already exists"),
            Self::BadDirection => f.write_str("a wire must go from an OUT port to an IN port"),
            Self::SelfLoop => f.write_str("a block cannot be wired to itself"),
            Self::DuplicateWire => f.write_str("these ports are already connected"),
            Self::InvalidValue => f.write_str(
                "the value is not allowed: it must be a finite number, and not negative for power, resistance, capacitance and the like",
            ),
            Self::InvalidCurves => f.write_str(
                "efficiency curves need distinct Vin, increasing Iout and 0 < efficiency <= 1",
            ),
            Self::BadFormula(m) => write!(f, "invalid formula: {m}"),
            Self::UnknownLimit(k) => write!(f, "unknown limit {k}"),
            Self::BadRange => f.write_str("a range needs finite min <= max"),
            Self::BadVariable(n) => write!(f, "invalid variable name {n}"),
            Self::UnknownScenario(id) => write!(f, "unknown scenario {id}"),
            Self::BadCustom(m) => write!(f, "custom model: {m}"),
            Self::BadChart => f.write_str("the chart size or its number of curves is out of range"),
            Self::UnknownChart(id) => write!(f, "unknown chart {id}"),
            Self::BadTable => f.write_str("the table size, rows or columns are not acceptable"),
            Self::UnknownTable(id) => write!(f, "unknown table {id}"),
            Self::BadText => f.write_str("the text is too long or its size is out of range"),
            Self::UnknownText(id) => write!(f, "unknown text {id}"),
            Self::BadPage => f.write_str("the page title is too long or its size is out of range"),
            Self::UnknownPage(id) => write!(f, "unknown page {id}"),
            Self::BadProfile => f.write_str("the profile shape is invalid"),
            Self::UnknownProfile(id) => write!(f, "unknown profile {id}"),
            Self::BadComponent => f.write_str("component needs an id and an English name"),
            Self::BadGroup => f.write_str("the group name is empty, too long or used by another group"),
            Self::BadName => f.write_str(
                "the block name is empty, too long, has control characters or is used by another block",
            ),
            Self::UnknownGroup(id) => write!(f, "unknown group {id}"),
            Self::BlockInGroup(id) => write!(f, "block {id} is in a group already; ungroup it first"),
            Self::EmptyGroup(id) => write!(f, "group {id} has no blocks"),
            Self::BadGeometry => f.write_str("the cable size is not usable"),
            Self::ResistanceFromGeometry => {
                f.write_str("the resistance follows from the cable size; change the size instead")
            }
            Self::NothingToUndo => f.write_str("nothing to undo"),
            Self::NothingToRedo => f.write_str("nothing to redo"),
        }
    }
}

impl std::error::Error for ModelError {}
