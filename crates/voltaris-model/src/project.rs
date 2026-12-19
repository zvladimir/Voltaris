//! The project and lookups in its lists.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    Block, ChartWidget, Component, Group, LoadProfile, ModelError, Op, PageWidget, PortDirection,
    PortRef, Pos, Scenario, TableWidget, TextWidget, Uuid, Variable, Wire,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Project {
    pub name: String,
    /// Both lists are kept sorted by id so that the order does not depend on edit history.
    pub blocks: Vec<Block>,
    pub wires: Vec<Wire>,
    pub layout: BTreeMap<Uuid, Pos>,
    /// Named numbers for formulas, sorted by name.
    #[serde(default)]
    pub variables: Vec<Variable>,
    /// Sorted by id.
    #[serde(default)]
    pub scenarios: Vec<Scenario>,
    /// User components used by this project, so that it is self-contained. Sorted by (id, version).
    #[serde(default)]
    pub components: Vec<Component>,
    /// Load profiles, sorted by id.
    #[serde(default)]
    pub profiles: Vec<LoadProfile>,
    /// Chart widgets on the schematic, sorted by id.
    #[serde(default)]
    pub charts: Vec<ChartWidget>,
    /// Table widgets on the schematic, sorted by id.
    #[serde(default)]
    pub tables: Vec<TableWidget>,
    /// Text fields on the schematic, sorted by id.
    #[serde(default)]
    pub texts: Vec<TextWidget>,
    /// Page frames of a report on the schematic, sorted by id.
    #[serde(default)]
    pub pages: Vec<PageWidget>,
    /// Groups of blocks and their clones, sorted by id.
    #[serde(default)]
    pub groups: Vec<Group>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: "Untitled".into(),
            blocks: Vec::new(),
            wires: Vec::new(),
            layout: BTreeMap::new(),
            variables: Vec::new(),
            scenarios: Vec::new(),
            components: Vec::new(),
            profiles: Vec::new(),
            charts: Vec::new(),
            tables: Vec::new(),
            texts: Vec::new(),
            pages: Vec::new(),
            groups: Vec::new(),
        }
    }
}

/// FNV-1a over everything written to it.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn hex(&self) -> String {
        format!("{:016x}", self.0)
    }
}

impl std::io::Write for Fnv {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        for byte in buf {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// FNV-1a of `data` as 16 hex digits.
pub fn fnv1a_hex(data: &[u8]) -> String {
    let mut hash = Fnv::new();
    std::io::Write::write_all(&mut hash, data).expect("hashing does not fail");
    hash.hex()
}

impl Project {
    /// Hash of what a calculation depends on: blocks with parameters, formulas, curves and limits,
    /// wires, variables and load profiles (a timeline run follows their shapes). Not positions,
    /// the name, scenarios (a scenario is applied before the hash is taken), components, widgets
    /// or groups. A result whose hash differs from the current one is stale.
    ///
    /// FNV-1a over the JSON of those parts, streamed into the hash: stable across Rust versions,
    /// unlike `DefaultHasher`, and without building the text. A new field of [`Project`] has to be
    /// listed here, as part of the hash or as left out: the destructuring below does not compile
    /// until it is.
    pub fn calc_fingerprint(&self) -> String {
        let Self {
            blocks,
            wires,
            variables,
            profiles,
            name: _,
            layout: _,
            scenarios: _,
            components: _,
            charts: _,
            tables: _,
            texts: _,
            pages: _,
            groups: _,
        } = self;
        let mut hash = Fnv::new();
        serde_json::to_writer(&mut hash, &(blocks, wires, variables, profiles))
            .expect("the model serializes");
        hash.hex()
    }

    /// Index of block `id` in the list sorted by id.
    pub(crate) fn block_index(&self, id: Uuid) -> Result<usize, ModelError> {
        self.blocks
            .binary_search_by_key(&id, |b| b.id)
            .map_err(|_| ModelError::UnknownBlock(id))
    }

    pub fn block(&self, id: Uuid) -> Result<&Block, ModelError> {
        self.block_index(id).map(|i| &self.blocks[i])
    }

    pub(crate) fn block_mut(&mut self, id: Uuid) -> Result<&mut Block, ModelError> {
        self.block_index(id).map(|i| &mut self.blocks[i])
    }

    pub(crate) fn wire_index(&self, id: Uuid) -> Result<usize, ModelError> {
        self.wires
            .binary_search_by_key(&id, |w| w.id)
            .map_err(|_| ModelError::UnknownWire(id))
    }

    /// Puts every list in the order the edits keep (by id, variables by name), so that lookups by
    /// binary search work on projects read from files written by hand or by older versions.
    pub fn normalize(&mut self) {
        self.blocks.sort_by_key(|b| b.id);
        self.wires.sort_by_key(|w| w.id);
        self.variables.sort_by(|a, b| a.name.cmp(&b.name));
        self.scenarios.sort_by_key(|s| s.id);
        self.components
            .sort_by(|a, b| (a.id.as_str(), a.version).cmp(&(b.id.as_str(), b.version)));
        self.profiles.sort_by_key(|p| p.id);
        self.charts.sort_by_key(|c| c.id);
        self.tables.sort_by_key(|t| t.id);
        self.texts.sort_by_key(|t| t.id);
        self.pages.sort_by_key(|g| g.id);
        self.groups.sort_by_key(|g| g.id);
    }

    /// Applies `ops` in order. On error the ones already applied are reverted through their
    /// inverses (no copy of the project is needed), and the project is as before.
    pub(crate) fn apply_all(
        &mut self,
        ops: Vec<Op>,
        mut apply: impl FnMut(&mut Self, Op) -> Result<Op, ModelError>,
    ) -> Result<Vec<Op>, ModelError> {
        let mut undo = Vec::with_capacity(ops.len());
        for op in ops {
            match apply(self, op) {
                Ok(inverse) => undo.push(inverse),
                Err(e) => {
                    self.revert(undo);
                    return Err(e);
                }
            }
        }
        undo.reverse();
        Ok(undo)
    }

    /// Applies inverses collected in application order, last first.
    pub(crate) fn revert(&mut self, applied: Vec<Op>) {
        for inverse in applied.into_iter().rev() {
            self.apply(inverse)
                .expect("an inverse applies to the state it was made for");
        }
    }

    pub(crate) fn port_direction(&self, r: &PortRef) -> Result<PortDirection, ModelError> {
        self.block(r.block)?
            .port(&r.port)
            .map(|p| p.direction)
            .ok_or_else(|| ModelError::UnknownPort(r.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ProfileQuantity, ProfileShape};

    #[test]
    fn the_fingerprint_follows_the_shape_of_a_load_profile() {
        let id = Uuid::from_u128(1);
        let profile = |value| LoadProfile {
            id,
            name: "p".into(),
            quantity: ProfileQuantity::Power,
            shape: ProfileShape::Constant { value },
        };
        let mut project = Project::default();
        project
            .apply(Op::SetProfile {
                id,
                profile: Some(profile(10.0)),
            })
            .unwrap();
        let before = project.calc_fingerprint();
        project
            .apply(Op::SetProfile {
                id,
                profile: Some(profile(20.0)),
            })
            .unwrap();
        assert_ne!(
            project.calc_fingerprint(),
            before,
            "a timeline run depends on profiles"
        );
    }
}
