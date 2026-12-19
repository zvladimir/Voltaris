//! What an edit changed, and the changes as data for the frontend.
//!
//! An [`Op`] names what it touches ([`Op::touched`]): blocks, wires and canvas places by id, the
//! small lists (variables, scenarios, widgets, …) as a whole. An applied op and its inverse touch
//! exactly what the edit changed, mirrored clones included, so the union of the two is complete.
//! [`Project::patch`] turns that into a [`ProjectPatch`]: the current state of every touched item,
//! or its removal. Applied to the project before the edit, the patch gives the project after it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    Block, ChartWidget, Component, Group, LoadProfile, Op, PageWidget, Pos, Project, Scenario,
    TableWidget, TextWidget, Uuid, Variable, Wire,
};

/// What edits changed in a project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touched {
    pub blocks: BTreeSet<Uuid>,
    pub wires: BTreeSet<Uuid>,
    /// Places on the canvas (blocks and widgets).
    pub layout: BTreeSet<Uuid>,
    pub variables: bool,
    pub scenarios: bool,
    pub components: bool,
    pub profiles: bool,
    pub charts: bool,
    pub tables: bool,
    pub texts: bool,
    pub pages: bool,
    pub groups: bool,
}

impl Touched {
    /// Everything `other` touched as well.
    pub fn merge(&mut self, other: Touched) {
        self.blocks.extend(other.blocks);
        self.wires.extend(other.wires);
        self.layout.extend(other.layout);
        self.variables |= other.variables;
        self.scenarios |= other.scenarios;
        self.components |= other.components;
        self.profiles |= other.profiles;
        self.charts |= other.charts;
        self.tables |= other.tables;
        self.texts |= other.texts;
        self.pages |= other.pages;
        self.groups |= other.groups;
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl Op {
    /// Whether the op changes only how things look (places, widgets, groups), never the
    /// calculation: such an edit keeps the result fresh. Listed variant by variant, without a
    /// catch-all arm, so that a new op cannot compile until it is decided here.
    pub fn is_layout_only(&self) -> bool {
        match self {
            Op::MoveBlock { .. }
            | Op::SetChart { .. }
            | Op::SetTable { .. }
            | Op::SetText { .. }
            | Op::SetPage { .. }
            | Op::SetGroup { .. }
            | Op::SetBlockGroup { .. } => true,
            Op::Batch { ops } => ops.iter().all(Op::is_layout_only),
            Op::AddBlock { .. }
            | Op::RemoveBlock { .. }
            | Op::Rename { .. }
            | Op::RestoreName { .. }
            | Op::SetParam { .. }
            | Op::SetWireBend { .. }
            | Op::SetEnabled { .. }
            | Op::SetPins { .. }
            | Op::SetCurves { .. }
            | Op::SetDiodePoints { .. }
            | Op::SetFormula { .. }
            | Op::SetLimit { .. }
            | Op::SetLimitFormula { .. }
            | Op::SetRange { .. }
            | Op::SetVariable { .. }
            | Op::SetScenario { .. }
            | Op::SetProfile { .. }
            | Op::SetBlockProfile { .. }
            | Op::SetCustom { .. }
            | Op::SetComponent { .. }
            | Op::RemoveComponent { .. }
            | Op::SetGeometry { .. }
            | Op::Connect { .. }
            | Op::Disconnect { .. } => false,
        }
    }

    /// Adds what this op changes when applied to `t`. A `RemoveBlock` also removes the wires of
    /// the block, which only its inverse names: take both ops of an edit (see the module docs).
    pub fn touched(&self, t: &mut Touched) {
        match self {
            Op::AddBlock { block, .. } => {
                t.blocks.insert(block.id);
                t.layout.insert(block.id);
            }
            Op::RemoveBlock { id } => {
                t.blocks.insert(*id);
                t.layout.insert(*id);
            }
            Op::Rename { id, .. }
            | Op::RestoreName { id, .. }
            | Op::SetParam { id, .. }
            | Op::SetEnabled { id, .. }
            | Op::SetPins { id, .. }
            | Op::SetCurves { id, .. }
            | Op::SetDiodePoints { id, .. }
            | Op::SetFormula { id, .. }
            | Op::SetLimit { id, .. }
            | Op::SetLimitFormula { id, .. }
            | Op::SetRange { id, .. }
            | Op::SetBlockProfile { id, .. }
            | Op::SetCustom { id, .. }
            | Op::SetGeometry { id, .. }
            | Op::SetBlockGroup { id, .. } => {
                t.blocks.insert(*id);
            }
            Op::MoveBlock { id, .. } => {
                t.layout.insert(*id);
            }
            Op::SetVariable { .. } => t.variables = true,
            Op::SetScenario { .. } => t.scenarios = true,
            Op::SetProfile { .. } => t.profiles = true,
            Op::SetComponent { .. } | Op::RemoveComponent { .. } => t.components = true,
            Op::SetChart { id, .. } => {
                t.charts = true;
                t.layout.insert(*id);
            }
            Op::SetTable { id, .. } => {
                t.tables = true;
                t.layout.insert(*id);
            }
            Op::SetText { id, .. } => {
                t.texts = true;
                t.layout.insert(*id);
            }
            Op::SetPage { id, .. } => {
                t.pages = true;
                t.layout.insert(*id);
            }
            Op::SetGroup { .. } => t.groups = true,
            Op::Connect { wire } => {
                t.wires.insert(wire.id);
            }
            Op::Disconnect { id } | Op::SetWireBend { id, .. } => {
                t.wires.insert(*id);
            }
            Op::Batch { ops } => ops.iter().for_each(|op| op.touched(t)),
        }
    }
}

/// Changes of a project: the touched items as they are now, and the ones that are gone. Lists
/// are kept sorted by id (as in [`Project`]); a small list that changed comes whole.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ProjectPatch {
    /// Added or changed blocks.
    pub blocks: Vec<Block>,
    pub removed_blocks: Vec<Uuid>,
    pub wires: Vec<Wire>,
    pub removed_wires: Vec<Uuid>,
    /// New or moved places on the canvas.
    pub layout: Vec<(Uuid, Pos)>,
    pub removed_layout: Vec<Uuid>,
    pub variables: Option<Vec<Variable>>,
    pub scenarios: Option<Vec<Scenario>>,
    pub components: Option<Vec<Component>>,
    pub profiles: Option<Vec<LoadProfile>>,
    pub charts: Option<Vec<ChartWidget>>,
    pub tables: Option<Vec<TableWidget>>,
    pub texts: Option<Vec<TextWidget>>,
    pub pages: Option<Vec<PageWidget>>,
    pub groups: Option<Vec<Group>>,
}

impl ProjectPatch {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Applies the changes to the project they were made from.
    pub fn apply_to(&self, p: &mut Project) {
        upsert(&mut p.blocks, &self.blocks, &self.removed_blocks, |b| b.id);
        upsert(&mut p.wires, &self.wires, &self.removed_wires, |w| w.id);
        for id in &self.removed_layout {
            p.layout.remove(id);
        }
        p.layout.extend(self.layout.iter().copied());
        replace(&mut p.variables, &self.variables);
        replace(&mut p.scenarios, &self.scenarios);
        replace(&mut p.components, &self.components);
        replace(&mut p.profiles, &self.profiles);
        replace(&mut p.charts, &self.charts);
        replace(&mut p.tables, &self.tables);
        replace(&mut p.texts, &self.texts);
        replace(&mut p.pages, &self.pages);
        replace(&mut p.groups, &self.groups);
    }
}

/// Replaces a whole list when the patch has it.
fn replace<T: Clone>(dst: &mut Vec<T>, src: &Option<Vec<T>>) {
    if let Some(src) = src {
        dst.clone_from(src);
    }
}

/// A whole list when it changed.
fn whole<T: Clone>(changed: bool, list: &[T]) -> Option<Vec<T>> {
    changed.then(|| list.to_vec())
}

/// Removes `removed` and puts `items` in place (replacing or inserting), keeping `list` sorted.
fn upsert<T: Clone>(list: &mut Vec<T>, items: &[T], removed: &[Uuid], id: fn(&T) -> Uuid) {
    list.retain(|x| !removed.contains(&id(x)));
    for item in items {
        match list.binary_search_by_key(&id(item), id) {
            Ok(i) => list[i] = item.clone(),
            Err(i) => list.insert(i, item.clone()),
        }
    }
}

impl Project {
    /// The changes `touched` names, as they stand in this (edited) project.
    pub fn patch(&self, touched: &Touched) -> ProjectPatch {
        let mut patch = ProjectPatch::default();
        for id in &touched.blocks {
            match self.block(*id) {
                Ok(b) => patch.blocks.push(b.clone()),
                Err(_) => patch.removed_blocks.push(*id),
            }
        }
        for id in &touched.wires {
            match self.wires.binary_search_by_key(id, |w| w.id) {
                Ok(i) => patch.wires.push(self.wires[i].clone()),
                Err(_) => patch.removed_wires.push(*id),
            }
        }
        for id in &touched.layout {
            match self.layout.get(id) {
                Some(pos) => patch.layout.push((*id, *pos)),
                None => patch.removed_layout.push(*id),
            }
        }
        patch.variables = whole(touched.variables, &self.variables);
        patch.scenarios = whole(touched.scenarios, &self.scenarios);
        patch.components = whole(touched.components, &self.components);
        patch.profiles = whole(touched.profiles, &self.profiles);
        patch.charts = whole(touched.charts, &self.charts);
        patch.tables = whole(touched.tables, &self.tables);
        patch.texts = whole(touched.texts, &self.texts);
        patch.pages = whole(touched.pages, &self.pages);
        patch.groups = whole(touched.groups, &self.groups);
        patch
    }
}
