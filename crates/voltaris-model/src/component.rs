//! Library components: reusable block definitions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    is_valid_count, parse_formula, validate_curves, validate_diode_points, Block, BlockKind,
    CustomModel, DiodePoint, EfficiencyCurve, Geometry, ModelError, Port, Range, LIMIT_KEYS,
};

/// Reference to a library component, fixed to a version.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ComponentRef {
    pub id: String,
    pub version: u32,
}

/// A reusable block definition: ports and behaviour of `kind` with ready-made data.
/// No executable code: behaviour is parameters, curves and formulas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Component {
    pub id: String,
    pub version: u32,
    /// Display name by language code; `en` is required.
    pub name: BTreeMap<String, String>,
    pub category: String,
    pub kind: BlockKind,
    /// Overrides of the kind's default parameters.
    #[serde(default)]
    pub params: BTreeMap<String, f64>,
    #[serde(default)]
    pub formulas: BTreeMap<String, String>,
    #[serde(default)]
    pub limits: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub limit_formulas: BTreeMap<String, String>,
    #[serde(default)]
    pub ranges: BTreeMap<String, Range>,
    #[serde(default)]
    pub curves: Vec<EfficiencyCurve>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diode_points: Vec<DiodePoint>,
    /// Behaviour of a custom block.
    #[serde(default)]
    pub custom: Option<CustomModel>,
    /// Ports that replace the default ones of the kind (a custom block can be a source or a load).
    #[serde(default)]
    pub ports: Vec<Port>,
    /// Size of a cable or bus bar; the resistance follows from it.
    #[serde(default)]
    pub geometry: Option<Geometry>,
    #[serde(default)]
    pub datasheet: Option<String>,
    /// Note about the component by language code; an older file has one plain string, read as
    /// English.
    #[serde(default, deserialize_with = "one_or_many_note")]
    // The wire type is the map: the plain string is only an older file format, read on the way in.
    #[cfg_attr(
        feature = "specta",
        specta(type = Option<BTreeMap<String, String>>)
    )]
    pub note: Option<BTreeMap<String, String>>,
}

/// Reads a note written as one string (English) or as a map of language to text.
fn one_or_many_note<'de, D>(d: D) -> Result<Option<BTreeMap<String, String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(BTreeMap<String, String>),
    }
    Ok(match Option::<OneOrMany>::deserialize(d)? {
        None => None,
        Some(OneOrMany::One(text)) => Some(BTreeMap::from([("en".to_owned(), text)])),
        Some(OneOrMany::Many(map)) => Some(map),
    })
}

impl Component {
    pub fn reference(&self) -> ComponentRef {
        ComponentRef {
            id: self.id.clone(),
            version: self.version,
        }
    }

    /// Name in `lang`, falling back to English.
    pub fn display_name(&self, lang: &str) -> &str {
        self.name
            .get(lang)
            .or_else(|| self.name.get("en"))
            .map_or(self.id.as_str(), String::as_str)
    }

    /// A user component made from a block (its kind, parameters, formulas, limits, ranges,
    /// curves). It is the reverse of [`Component::instantiate`].
    pub fn from_block(
        block: &Block,
        id: String,
        names: BTreeMap<String, String>,
        category: String,
    ) -> Self {
        Self {
            id,
            version: 1,
            name: names,
            category,
            kind: block.kind,
            params: block.params.clone(),
            formulas: block.formulas.clone(),
            limits: block.limits.clone(),
            limit_formulas: block.limit_formulas.clone(),
            ranges: block.ranges.clone(),
            curves: block.curves.clone(),
            diode_points: block.diode_points.clone(),
            custom: block.custom.clone(),
            ports: if block.kind == BlockKind::Custom {
                block.ports.clone()
            } else {
                Vec::new()
            },
            geometry: block.geometry.clone(),
            datasheet: None,
            note: None,
        }
    }

    /// Checks the component against the rules of its kind: the rules `Op::SetComponent` holds a
    /// project to, and the ones the built-in library keeps.
    pub fn validate(&self) -> Result<(), ModelError> {
        if self.id.trim().is_empty() || !self.name.get("en").is_some_and(|n| !n.trim().is_empty()) {
            return Err(ModelError::BadComponent);
        }
        let known = if self.kind == BlockKind::Custom {
            self.params.clone()
        } else {
            self.kind.default_params()
        };
        for key in self
            .params
            .keys()
            .chain(self.formulas.keys())
            .chain(self.ranges.keys())
        {
            if !known.contains_key(key) {
                return Err(ModelError::UnknownParam(key.clone()));
            }
        }
        for (key, text) in self.formulas.iter().chain(&self.limit_formulas) {
            parse_formula(text).map_err(|e| ModelError::BadFormula(format!("{key}: {e}")))?;
        }
        if self
            .params
            .get("count")
            .is_some_and(|c| !is_valid_count(*c))
        {
            return Err(ModelError::InvalidValue);
        }
        if let Some(key) = self
            .limits
            .keys()
            .chain(self.limit_formulas.keys())
            .find(|k| !LIMIT_KEYS.contains(&k.as_str()))
        {
            return Err(ModelError::UnknownLimit((*key).clone()));
        }
        for (key, r) in &self.ranges {
            let nominal = self
                .params
                .get(key)
                .or_else(|| known.get(key))
                .copied()
                .unwrap_or(0.0);
            let ok = r.min.is_finite()
                && r.max.is_finite()
                && r.min <= r.max
                && (r.min..=r.max).contains(&nominal);
            if !ok {
                return Err(ModelError::BadRange);
            }
        }
        if !self.curves.is_empty() {
            // Curves only make sense for converters.
            if self.kind != BlockKind::Converter {
                return Err(ModelError::InvalidCurves);
            }
            validate_curves(&self.curves)?;
        }
        if !self.diode_points.is_empty() {
            // Forward points only make sense for a diode.
            if self.kind != BlockKind::Oring {
                return Err(ModelError::InvalidValue);
            }
            validate_diode_points(&self.diode_points)?;
        }
        if let Some(g) = &self.geometry {
            // A geometry belongs to cables and must have usable numbers.
            if self.kind != BlockKind::Cable || !g.is_valid() {
                return Err(ModelError::BadGeometry);
            }
        }
        if let Some(m) = &self.custom {
            if self.kind != BlockKind::Custom {
                return Err(ModelError::BadCustom(
                    "only a custom block has a model".into(),
                ));
            }
            let ports = if self.ports.is_empty() {
                self.kind.default_ports()
            } else {
                self.ports.clone()
            };
            m.validate(&ports, &self.params)
                .map_err(|e| ModelError::BadCustom(e.to_string()))?;
        }
        Ok(())
    }

    /// A new block with this component's data.
    pub fn instantiate(&self, name: impl Into<String>) -> Block {
        let mut block = Block::new(self.kind, name);
        block.params.extend(self.params.clone());
        block.formulas = self.formulas.clone();
        block.limits = self.limits.clone();
        block.limit_formulas = self.limit_formulas.clone();
        block.ranges = self.ranges.clone();
        block.curves = self.curves.clone();
        block.diode_points = self.diode_points.clone();
        block.custom = self.custom.clone();
        if !self.ports.is_empty() {
            block.ports = self.ports.clone();
        }
        if let Some(g) = &self.geometry {
            block.params.insert("resistance".into(), g.resistance());
            block.geometry = Some(g.clone());
        }
        block.component = Some(self.reference());
        block
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn component(note: &str) -> Component {
        serde_json::from_str(&format!(
            r#"{{"id":"x","version":1,"name":{{"en":"X"}},"category":"Custom","kind":"Cable","note":{note}}}"#
        ))
        .unwrap()
    }

    #[test]
    fn a_note_is_read_from_an_old_string_or_from_a_language_map() {
        let old = component(r#""old""#);
        assert_eq!(old.note.unwrap()["en"], "old");
        let new = component(r#"{"en":"new","ru":"новый"}"#);
        assert_eq!(new.note.unwrap()["ru"], "новый");
    }
}
