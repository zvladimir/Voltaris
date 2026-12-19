//! Reversible edits of the project and how they apply.

use serde::{Deserialize, Serialize};

use crate::{
    connector_ports, is_reserved_name, is_valid_count, is_valid_name, parse_formula,
    validate_curves, validate_diode_points, Block, BlockKind, ChartWidget, Component, CustomModel,
    DiodePoint, EfficiencyCurve, Geometry, Group, LoadProfile, ModelError, PageWidget, ParamRange,
    PortDirection, Pos, Project, Range, Scenario, TableWidget, TextWidget, Uuid, Variable, Wire,
    CHART_MAX_SERIES, CHART_SIZE, FONT_SIZE, LIMIT_KEYS, MAX_CONNECTOR_PINS, MAX_GROUP_NAME,
    PAGE_SIZE, PAGE_TITLE_MAX_BYTES, TABLE_MAX_BLOCKS, TABLE_MAX_COLUMNS, TEXT_MAX_BYTES,
    TEXT_SIZE,
};

/// Longest block name, in characters.
pub const MAX_BLOCK_NAME: usize = 100;

/// Largest magnitude a parameter may have.
const MAX_PARAM: f64 = 1e12;

/// Whether `value` is allowed for the parameter `key` of a block of a known kind: finite and not
/// absurdly large, and inside the range the parameter's spec gives (see [`ParamRange`]).
fn param_value_ok(key: &str, value: f64) -> bool {
    if key == "count" && !is_valid_count(value) {
        return false;
    }
    value.abs() <= MAX_PARAM && ParamRange::of(key).allows(value)
}

/// A reversible edit of the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Op {
    AddBlock {
        block: Block,
        pos: Pos,
    },
    /// Removes the block together with the wires attached to it.
    RemoveBlock {
        id: Uuid,
    },
    Rename {
        id: Uuid,
        name: String,
    },
    /// Puts a name back: the inverse of [`Op::Rename`]. It is not checked, because the name was
    /// accepted (or was already there, in a file) when it was set.
    RestoreName {
        id: Uuid,
        name: String,
    },
    SetParam {
        id: Uuid,
        key: String,
        value: f64,
    },
    /// Moves the vertical run of a wire (`None`: back to the default place).
    SetWireBend {
        id: Uuid,
        bend: Option<f64>,
    },
    /// Switches a block on or off.
    SetEnabled {
        id: Uuid,
        enabled: bool,
    },
    /// Sets the number of pins of a connector; its in/out port pairs follow.
    SetPins {
        id: Uuid,
        pins: u32,
    },
    /// Replaces the efficiency curves (sorted by `vin` on apply).
    SetCurves {
        id: Uuid,
        curves: Vec<EfficiencyCurve>,
    },
    /// Replaces the forward points of a diode (sorted by current on apply).
    SetDiodePoints {
        id: Uuid,
        points: Vec<DiodePoint>,
    },
    /// Sets (`Some`) or removes (`None`) the formula of a parameter.
    SetFormula {
        id: Uuid,
        key: String,
        formula: Option<String>,
    },
    SetLimit {
        id: Uuid,
        key: String,
        value: Option<f64>,
    },
    /// Sets a formula for a limit (`= rlim * 0.9`), or removes it.
    SetLimitFormula {
        id: Uuid,
        key: String,
        formula: Option<String>,
    },
    SetRange {
        id: Uuid,
        key: String,
        range: Option<Range>,
    },
    /// Adds, replaces (`Some`) or removes (`None`) a variable.
    SetVariable {
        name: String,
        var: Option<Variable>,
    },
    /// Adds, replaces (`Some`) or removes (`None`) a scenario.
    SetScenario {
        id: Uuid,
        scenario: Option<Scenario>,
    },
    /// Adds, replaces (`Some`) or removes (`None`) a load profile.
    SetProfile {
        id: Uuid,
        profile: Option<LoadProfile>,
    },
    /// Assigns a profile to a load (`None` removes it).
    SetBlockProfile {
        id: Uuid,
        profile: Option<Uuid>,
    },
    /// Adds, replaces (`Some`) or removes (`None`) a chart widget; `pos` places it on the canvas
    /// (required for a new one).
    SetChart {
        id: Uuid,
        chart: Option<ChartWidget>,
        pos: Option<Pos>,
    },
    /// Adds, replaces (`Some`) or removes (`None`) a table widget; `pos` places it on the canvas
    /// (required for a new one).
    SetTable {
        id: Uuid,
        table: Option<TableWidget>,
        pos: Option<Pos>,
    },
    /// Adds, replaces (`Some`) or removes (`None`) a text field; `pos` places it on the canvas
    /// (required for a new one).
    SetText {
        id: Uuid,
        text: Option<TextWidget>,
        pos: Option<Pos>,
    },
    /// Adds, replaces (`Some`) or removes (`None`) a page frame; `pos` places it on the canvas
    /// (required for a new one).
    SetPage {
        id: Uuid,
        page: Option<PageWidget>,
        pos: Option<Pos>,
    },
    /// Sets the behaviour of a custom block together with its parameters (name → value; formulas
    /// of parameters that no longer exist are dropped). Both are replaced as a whole.
    SetCustom {
        id: Uuid,
        custom: Option<CustomModel>,
        params: std::collections::BTreeMap<String, f64>,
    },
    /// Adds or replaces a user component of the project.
    SetComponent {
        component: Component,
    },
    RemoveComponent {
        id: String,
        version: u32,
    },
    MoveBlock {
        id: Uuid,
        pos: Pos,
    },
    /// Sets (`Some`) or clears (`None`) the geometry of a cable. With a geometry the resistance
    /// parameter is computed from it; clearing keeps the last computed resistance.
    SetGeometry {
        id: Uuid,
        geometry: Option<Geometry>,
    },
    /// Adds, replaces (`Some`) or removes (`None`) a group. This op never touches the blocks or the
    /// clones; blocks and wires are mirrored by [`Project::apply_synced`] only.
    SetGroup {
        id: Uuid,
        group: Option<Group>,
    },
    /// Puts a block into a group (or takes it out) and sets its twin id.
    SetBlockGroup {
        id: Uuid,
        group: Option<Uuid>,
        twin: Option<Uuid>,
    },
    Connect {
        wire: Wire,
    },
    Disconnect {
        id: Uuid,
    },
    /// Several ops applied (and undone) as one step.
    Batch {
        ops: Vec<Op>,
    },
}

impl Project {
    /// Applies `op` and returns the op that reverts it. On error the project is unchanged.
    pub fn apply(&mut self, op: Op) -> Result<Op, ModelError> {
        match op {
            Op::AddBlock { block, pos } => {
                let id = block.id;
                let Err(at) = self.blocks.binary_search_by_key(&id, |b| b.id) else {
                    return Err(ModelError::DuplicateId(id));
                };
                self.layout.insert(id, pos);
                self.blocks.insert(at, block);
                Ok(Op::RemoveBlock { id })
            }
            Op::RemoveBlock { id } => {
                let index = self.block_index(id)?;
                // Inverse: re-add the block first, then its wires.
                let block = self.blocks.remove(index);
                let pos = self.layout.remove(&id).unwrap_or(Pos { x: 0.0, y: 0.0 });
                let (attached, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.wires)
                    .into_iter()
                    .partition(|w| w.from.block == id || w.to.block == id);
                self.wires = kept;
                let mut undo = vec![Op::AddBlock { block, pos }];
                undo.extend(attached.into_iter().map(|wire| Op::Connect { wire }));
                Ok(Op::Batch { ops: undo })
            }
            Op::Rename { id, name } => {
                let name = name.trim().to_owned();
                let bad = name.is_empty()
                    || name.chars().count() > MAX_BLOCK_NAME
                    || name.chars().any(char::is_control)
                    || self.blocks.iter().any(|b| b.id != id && b.name == name);
                if bad {
                    return Err(ModelError::BadName);
                }
                let old = std::mem::replace(&mut self.block_mut(id)?.name, name);
                Ok(Op::RestoreName { id, name: old })
            }
            Op::RestoreName { id, name } => {
                let old = std::mem::replace(&mut self.block_mut(id)?.name, name);
                Ok(Op::RestoreName { id, name: old })
            }
            Op::SetParam { id, key, value } => {
                if !value.is_finite() {
                    return Err(ModelError::InvalidValue);
                }
                // The pins of a connector are its port pairs: one op owns both.
                if key == "pins" && self.block(id)?.kind == BlockKind::Connector {
                    if value.fract() != 0.0 || !(1.0..=MAX_CONNECTOR_PINS as f64).contains(&value) {
                        return Err(ModelError::InvalidValue);
                    }
                    return self.apply(Op::SetPins {
                        id,
                        pins: value as u32,
                    });
                }
                // A custom block names its parameters itself; the others have known ones.
                if self.block(id)?.kind != BlockKind::Custom && !param_value_ok(&key, value) {
                    return Err(ModelError::InvalidValue);
                }
                if key == "resistance" && self.block(id)?.geometry.is_some() {
                    return Err(ModelError::ResistanceFromGeometry);
                }
                let slot = self
                    .block_mut(id)?
                    .params
                    .get_mut(&key)
                    .ok_or_else(|| ModelError::UnknownParam(key.clone()))?;
                let old = std::mem::replace(slot, value);
                Ok(Op::SetParam {
                    id,
                    key,
                    value: old,
                })
            }
            Op::SetWireBend { id, bend } => {
                if bend.is_some_and(|x| !x.is_finite()) {
                    return Err(ModelError::InvalidValue);
                }
                let index = self.wire_index(id)?;
                let old = std::mem::replace(&mut self.wires[index].bend, bend);
                Ok(Op::SetWireBend { id, bend: old })
            }
            Op::SetEnabled { id, enabled } => {
                let old = std::mem::replace(&mut self.block_mut(id)?.enabled, enabled);
                Ok(Op::SetEnabled { id, enabled: old })
            }
            Op::SetPins { id, pins } => {
                let pins = pins as usize;
                if !(1..=MAX_CONNECTOR_PINS).contains(&pins)
                    || self.block(id)?.kind != BlockKind::Connector
                {
                    return Err(ModelError::InvalidValue);
                }
                let old_pins = self.block(id)?.connector_pins();
                let names: std::collections::BTreeSet<String> =
                    connector_ports(pins).into_iter().map(|p| p.name).collect();
                // Wires on a pin that is gone go with it; the inverse puts them back.
                let (removed, kept): (Vec<_>, Vec<_>) =
                    std::mem::take(&mut self.wires).into_iter().partition(|w| {
                        (w.from.block == id && !names.contains(&w.from.port))
                            || (w.to.block == id && !names.contains(&w.to.port))
                    });
                self.wires = kept;
                let block = self.block_mut(id)?;
                block.ports = connector_ports(pins);
                block.params.insert("pins".into(), pins as f64);
                let mut undo = vec![Op::SetPins {
                    id,
                    pins: old_pins as u32,
                }];
                undo.extend(removed.into_iter().map(|wire| Op::Connect { wire }));
                Ok(if undo.len() == 1 {
                    undo.pop().expect("one op")
                } else {
                    Op::Batch { ops: undo }
                })
            }
            Op::SetCurves { id, mut curves } => {
                validate_curves(&curves)?;
                curves.sort_by(|a, b| a.vin.total_cmp(&b.vin));
                let old = std::mem::replace(&mut self.block_mut(id)?.curves, curves);
                Ok(Op::SetCurves { id, curves: old })
            }
            Op::SetDiodePoints { id, mut points } => {
                if self.block(id)?.kind != BlockKind::Oring {
                    return Err(ModelError::InvalidValue);
                }
                validate_diode_points(&points)?;
                points.sort_by(|a, b| a.current.total_cmp(&b.current));
                let old = std::mem::replace(&mut self.block_mut(id)?.diode_points, points);
                Ok(Op::SetDiodePoints { id, points: old })
            }
            Op::SetFormula { id, key, formula } => {
                if formula.is_some() && key == "resistance" && self.block(id)?.geometry.is_some() {
                    return Err(ModelError::ResistanceFromGeometry);
                }
                if let Some(text) = &formula {
                    parse_formula(text).map_err(|e| ModelError::BadFormula(e.to_string()))?;
                }
                let block = self.block_mut(id)?;
                if !block.params.contains_key(&key) {
                    return Err(ModelError::UnknownParam(key));
                }
                let old = match formula {
                    Some(text) => block.formulas.insert(key.clone(), text),
                    None => block.formulas.remove(&key),
                };
                Ok(Op::SetFormula {
                    id,
                    key,
                    formula: old,
                })
            }
            Op::SetLimit { id, key, value } => {
                if !LIMIT_KEYS.contains(&key.as_str()) {
                    return Err(ModelError::UnknownLimit(key));
                }
                if value.is_some_and(|v| !v.is_finite()) {
                    return Err(ModelError::InvalidValue);
                }
                // Current and power limits are magnitudes.
                if (key.starts_with("i_") || key.starts_with("p_"))
                    && value.is_some_and(|v| v < 0.0)
                {
                    return Err(ModelError::InvalidValue);
                }
                let block = self.block_mut(id)?;
                // A number owns the key: an old formula goes with it, and undo restores both.
                let old_formula = block.limit_formulas.remove(&key);
                let old = match value {
                    Some(v) => block.limits.insert(key.clone(), v),
                    None => block.limits.remove(&key),
                };
                let mut undo = vec![Op::SetLimit {
                    id,
                    key: key.clone(),
                    value: old,
                }];
                if let Some(formula) = old_formula {
                    undo.push(Op::SetLimitFormula {
                        id,
                        key,
                        formula: Some(formula),
                    });
                }
                Ok(if undo.len() == 1 {
                    undo.pop().expect("one op")
                } else {
                    Op::Batch { ops: undo }
                })
            }
            Op::SetLimitFormula { id, key, formula } => {
                if !LIMIT_KEYS.contains(&key.as_str()) {
                    return Err(ModelError::UnknownLimit(key));
                }
                if let Some(text) = &formula {
                    parse_formula(text).map_err(|e| ModelError::BadFormula(e.to_string()))?;
                }
                let block = self.block_mut(id)?;
                let old = match formula {
                    Some(text) => block.limit_formulas.insert(key.clone(), text),
                    None => block.limit_formulas.remove(&key),
                };
                Ok(Op::SetLimitFormula {
                    id,
                    key,
                    formula: old,
                })
            }
            Op::SetRange { id, key, range } => {
                if range
                    .is_some_and(|r| !(r.min.is_finite() && r.max.is_finite() && r.min <= r.max))
                {
                    return Err(ModelError::BadRange);
                }
                let block = self.block_mut(id)?;
                if !block.params.contains_key(&key) {
                    return Err(ModelError::UnknownParam(key));
                }
                let old = match range {
                    Some(r) => block.ranges.insert(key.clone(), r),
                    None => block.ranges.remove(&key),
                };
                Ok(Op::SetRange {
                    id,
                    key,
                    range: old,
                })
            }
            Op::SetVariable { name, var } => {
                if let Some(v) = &var {
                    if v.name != name || !is_valid_name(&name) || is_reserved_name(&name) {
                        return Err(ModelError::BadVariable(name));
                    }
                    if !v.value.is_finite() {
                        return Err(ModelError::InvalidValue);
                    }
                    if let Some(text) = &v.formula {
                        parse_formula(text).map_err(|e| ModelError::BadFormula(e.to_string()))?;
                    }
                }
                let old = put_sorted(&mut self.variables, name.clone(), var, |v| v.name.clone());
                Ok(Op::SetVariable { name, var: old })
            }
            Op::SetScenario { id, scenario } => {
                if scenario.as_ref().is_some_and(|s| s.id != id) {
                    return Err(ModelError::UnknownScenario(id));
                }
                let removing = scenario.is_none();
                let old = put_sorted(&mut self.scenarios, id, scenario, |s| s.id);
                if removing && old.is_none() {
                    return Err(ModelError::UnknownScenario(id));
                }
                Ok(Op::SetScenario { id, scenario: old })
            }
            Op::SetProfile { id, profile } => {
                if let Some(p) = &profile {
                    if p.id != id {
                        return Err(ModelError::UnknownProfile(id));
                    }
                    p.validate()?;
                }
                let removing = profile.is_none();
                let old = put_sorted(&mut self.profiles, id, profile, |p| p.id);
                if removing && old.is_none() {
                    return Err(ModelError::UnknownProfile(id));
                }
                Ok(Op::SetProfile { id, profile: old })
            }
            Op::SetBlockProfile { id, profile } => {
                if let Some(pid) = profile {
                    if !self.profiles.iter().any(|p| p.id == pid) {
                        return Err(ModelError::UnknownProfile(pid));
                    }
                }
                let old = std::mem::replace(&mut self.block_mut(id)?.profile, profile);
                Ok(Op::SetBlockProfile { id, profile: old })
            }
            Op::SetChart { id, chart, pos } => {
                if let Some(c) = &chart {
                    let size = CHART_SIZE.0..=CHART_SIZE.1;
                    if c.id != id
                        || !size.contains(&c.width)
                        || !size.contains(&c.height)
                        || c.series.len() > CHART_MAX_SERIES
                        || c.series
                            .iter()
                            .any(|s| s.quantity.unit() != c.unit.symbol())
                        // A new chart needs a place, so that undo can take the place away again.
                        || (pos.is_none() && !self.charts.iter().any(|o| o.id == id))
                    {
                        return Err(ModelError::BadChart);
                    }
                }
                let (old, pos) = self.set_placed(
                    id,
                    chart,
                    pos,
                    |p| &mut p.charts,
                    |c| c.id,
                    ModelError::UnknownChart(id),
                )?;
                Ok(Op::SetChart {
                    id,
                    chart: old,
                    pos,
                })
            }
            Op::SetTable { id, table, pos } => {
                if let Some(t) = &table {
                    let size = CHART_SIZE.0..=CHART_SIZE.1;
                    let distinct = t
                        .columns
                        .iter()
                        .enumerate()
                        .all(|(i, c)| !t.columns[..i].contains(c));
                    if t.id != id
                        || !size.contains(&t.width)
                        || !size.contains(&t.height)
                        || t.blocks.len() > TABLE_MAX_BLOCKS
                        || t.columns.len() > TABLE_MAX_COLUMNS
                        || !distinct
                        || (pos.is_none() && !self.tables.iter().any(|o| o.id == id))
                    {
                        return Err(ModelError::BadTable);
                    }
                }
                let (old, pos) = self.set_placed(
                    id,
                    table,
                    pos,
                    |p| &mut p.tables,
                    |t| t.id,
                    ModelError::UnknownTable(id),
                )?;
                Ok(Op::SetTable {
                    id,
                    table: old,
                    pos,
                })
            }
            Op::SetText { id, text, pos } => {
                if let Some(t) = &text {
                    let size = TEXT_SIZE.0..=TEXT_SIZE.1;
                    if t.id != id
                        || !size.contains(&t.width)
                        || !size.contains(&t.height)
                        || !(FONT_SIZE.0..=FONT_SIZE.1).contains(&t.font_size)
                        || t.text.len() > TEXT_MAX_BYTES
                        || (pos.is_none() && !self.texts.iter().any(|o| o.id == id))
                    {
                        return Err(ModelError::BadText);
                    }
                }
                let (old, pos) = self.set_placed(
                    id,
                    text,
                    pos,
                    |p| &mut p.texts,
                    |t| t.id,
                    ModelError::UnknownText(id),
                )?;
                Ok(Op::SetText { id, text: old, pos })
            }
            Op::SetPage { id, page, pos } => {
                if let Some(g) = &page {
                    let size = PAGE_SIZE.0..=PAGE_SIZE.1;
                    if g.id != id
                        || !size.contains(&g.width)
                        || !size.contains(&g.height)
                        || g.title.len() > PAGE_TITLE_MAX_BYTES
                        || (pos.is_none() && !self.pages.iter().any(|o| o.id == id))
                    {
                        return Err(ModelError::BadPage);
                    }
                }
                let (old, pos) = self.set_placed(
                    id,
                    page,
                    pos,
                    |p| &mut p.pages,
                    |g| g.id,
                    ModelError::UnknownPage(id),
                )?;
                Ok(Op::SetPage { id, page: old, pos })
            }
            Op::SetCustom { id, custom, params } => {
                let block = self.block_mut(id)?;
                if block.kind != BlockKind::Custom {
                    return Err(ModelError::BadCustom(
                        "only a custom block has a model".into(),
                    ));
                }
                if params.values().any(|x| !x.is_finite())
                    || params.keys().any(|k| !is_valid_name(k))
                {
                    return Err(ModelError::InvalidValue);
                }
                if let Some(c) = &custom {
                    c.validate(&block.ports, &params)
                        .map_err(|e| ModelError::BadCustom(e.to_string()))?;
                }
                let old_custom = std::mem::replace(&mut block.custom, custom);
                let old_params = std::mem::replace(&mut block.params, params);
                // A formula of a parameter that is gone goes with it; undo restores the whole
                // block data, so it is put back there.
                block.formulas.retain(|k, _| block.params.contains_key(k));
                Ok(Op::SetCustom {
                    id,
                    custom: old_custom,
                    params: old_params,
                })
            }
            Op::SetComponent { component } => {
                component.validate()?;
                let key = (component.id.clone(), component.version);
                let old = put_sorted(&mut self.components, key.clone(), Some(component), |c| {
                    (c.id.clone(), c.version)
                });
                Ok(match old {
                    Some(component) => Op::SetComponent { component },
                    None => Op::RemoveComponent {
                        id: key.0,
                        version: key.1,
                    },
                })
            }
            Op::RemoveComponent { id, version } => {
                let i = self
                    .components
                    .iter()
                    .position(|c| c.id == id && c.version == version)
                    .ok_or(ModelError::BadComponent)?;
                Ok(Op::SetComponent {
                    component: self.components.remove(i),
                })
            }
            Op::MoveBlock { id, pos } => {
                // Blocks, charts, tables, text fields and pages all live on the canvas.
                if !self.charts.iter().any(|c| c.id == id)
                    && !self.tables.iter().any(|t| t.id == id)
                    && !self.texts.iter().any(|t| t.id == id)
                    && !self.pages.iter().any(|g| g.id == id)
                {
                    self.block(id)?;
                }
                let old = self.layout.insert(id, pos).unwrap_or(pos);
                Ok(Op::MoveBlock { id, pos: old })
            }
            Op::SetGeometry { id, geometry } => {
                if let Some(g) = &geometry {
                    let block = self.block(id)?;
                    if !g.is_valid() || block.kind != BlockKind::Cable {
                        return Err(ModelError::BadGeometry);
                    }
                    if block.formulas.contains_key("resistance") {
                        return Err(ModelError::ResistanceFromGeometry);
                    }
                }
                let block = self.block_mut(id)?;
                let old_resistance = block.params.get("resistance").copied();
                let old = std::mem::replace(&mut block.geometry, geometry);
                if let Some(g) = &block.geometry {
                    block.params.insert("resistance".into(), g.resistance());
                    return Ok(match old {
                        Some(old) => Op::SetGeometry {
                            id,
                            geometry: Some(old),
                        },
                        // Undoing the first geometry puts the typed resistance back.
                        None => Op::Batch {
                            ops: vec![
                                Op::SetGeometry { id, geometry: None },
                                Op::SetParam {
                                    id,
                                    key: "resistance".into(),
                                    value: old_resistance.unwrap_or(0.0),
                                },
                            ],
                        },
                    });
                }
                Ok(Op::SetGeometry { id, geometry: old })
            }
            Op::SetGroup { id, group } => {
                if let Some(g) = &group {
                    if g.id != id
                        || g.name.trim().is_empty()
                        || g.name.len() > MAX_GROUP_NAME
                        || self.groups.iter().any(|o| o.id != id && o.name == g.name)
                    {
                        return Err(ModelError::BadGroup);
                    }
                }
                let removing = group.is_none();
                let old = put_sorted(&mut self.groups, id, group, |g| g.id);
                if removing && old.is_none() {
                    return Err(ModelError::UnknownGroup(id));
                }
                Ok(Op::SetGroup { id, group: old })
            }
            Op::SetBlockGroup { id, group, twin } => {
                if let Some(g) = group {
                    if !self.groups.iter().any(|o| o.id == g) {
                        return Err(ModelError::UnknownGroup(g));
                    }
                }
                let block = self.block_mut(id)?;
                let old_group = std::mem::replace(&mut block.group, group);
                let old_twin = std::mem::replace(&mut block.twin, twin);
                Ok(Op::SetBlockGroup {
                    id,
                    group: old_group,
                    twin: old_twin,
                })
            }
            Op::Connect { wire } => {
                if self.wire_index(wire.id).is_ok() {
                    return Err(ModelError::DuplicateId(wire.id));
                }
                if wire.from.block == wire.to.block {
                    return Err(ModelError::SelfLoop);
                }
                if self.port_direction(&wire.from)? != PortDirection::Out
                    || self.port_direction(&wire.to)? != PortDirection::In
                {
                    return Err(ModelError::BadDirection);
                }
                if self
                    .wires
                    .iter()
                    .any(|w| w.from == wire.from && w.to == wire.to)
                {
                    return Err(ModelError::DuplicateWire);
                }
                let id = wire.id;
                let at = self.wires.partition_point(|w| w.id < id);
                self.wires.insert(at, wire);
                Ok(Op::Disconnect { id })
            }
            Op::Disconnect { id } => {
                let index = self.wire_index(id)?;
                Ok(Op::Connect {
                    wire: self.wires.remove(index),
                })
            }
            Op::Batch { ops } => Ok(Op::Batch {
                ops: self.apply_all(ops, Self::apply)?,
            }),
        }
    }

    /// Adds, replaces (`Some`) or removes (`None`) an item drawn on the canvas (chart, table, text
    /// field) in its list sorted by id, and places it at `pos` when given. Returns the old item
    /// and the place that undoing restores.
    fn set_placed<T>(
        &mut self,
        id: Uuid,
        item: Option<T>,
        pos: Option<Pos>,
        list: fn(&mut Self) -> &mut Vec<T>,
        id_of: fn(&T) -> Uuid,
        unknown: ModelError,
    ) -> Result<(Option<T>, Option<Pos>), ModelError> {
        let old_pos = self.layout.get(&id).copied();
        let adding = item.is_some();
        let old = put_sorted(list(self), id, item, id_of);
        let inverse_pos = match adding {
            true => {
                if let Some(p) = pos {
                    self.layout.insert(id, p);
                }
                // Undoing a change that moved the item puts it back where it was.
                pos.and(old_pos)
            }
            false => {
                if old.is_none() {
                    return Err(unknown);
                }
                self.layout.remove(&id);
                old_pos
            }
        };
        Ok((old, inverse_pos))
    }
}

/// Puts `item` into `list`, kept sorted by `key_of`, in place of the entry with `key` (`None`
/// removes it). Returns the entry that was there. The one way a sorted list of the project is
/// changed, so that the order never depends on the history of edits.
pub(crate) fn put_sorted<T, K: Ord>(
    list: &mut Vec<T>,
    key: K,
    item: Option<T>,
    key_of: impl Fn(&T) -> K,
) -> Option<T> {
    let found = list.iter().position(|o| key_of(o) == key);
    let old = found.map(|i| list.remove(i));
    if let Some(item) = item {
        let at = list.partition_point(|o| key_of(o) < key);
        list.insert(at, item);
    }
    old
}
