//! Project model: blocks, ports, wires.
//!
//! The model changes only through [`Op`]s; every applied op returns its inverse, which
//! [`Document`] keeps for undo/redo.

mod block;
mod component;
mod custom;
mod document;
mod error;
mod formula;
mod geometry;
mod group;
mod group_ops;
mod junction;
mod op;
mod patch;
mod profile;
mod project;
mod resolve;
mod scenario;
mod timeline;
mod variable;
mod widget;

pub use block::*;
pub use component::*;
pub use custom::{
    port_voltage_name, CustomError, CustomModel, Definition, Table, MAX_TABLE_POINTS,
};
pub use document::*;
pub use error::*;
pub use formula::{
    eval, is_function, names, parse as parse_formula, parse_with as parse_formula_with,
    rename_refs, rename_vars, substitute, to_spice, BinOp, Env, EvalError, Expr, ParseError,
};
pub use geometry::{CrossSection, Geometry, Material};
pub use group::{twin_name, Group, MAX_GROUP_NAME};
pub use group_ops::{
    clone_group, group_blocks, next_clone_name, next_group_name, rename_group, ungroup, CloneOps,
    CLONE_GAP,
};
pub use junction::{split_wire, DragSide, DraggedPort};
pub use op::*;
pub use patch::{ProjectPatch, Touched};
pub use profile::{
    Interpolation, LoadProfile, ProfilePoint, ProfileQuantity, ProfileShape, ProfileState,
    StateStep, Waveform, MAX_WAVEFORM_POINTS,
};
pub use project::*;
pub use resolve::{resolve, resolve_values, FormulaCode, FormulaDiag, Resolved, ResolvedValues};
pub use scenario::*;
pub use timeline::*;
pub use uuid::Uuid;
pub use variable::*;
pub use widget::*;

#[cfg(test)]
mod tests;
