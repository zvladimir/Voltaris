//! Blocks, ports, wires and what describes a block (curves, limits, ranges).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ComponentRef, CustomModel, Geometry, ModelError, Uuid};

/// Port direction. Current flows out of `Out` ports and into `In` ports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum PortDirection {
    In,
    Out,
    Gnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum BlockKind {
    Source,
    Converter,
    Load,
    /// Series resistance between two points of a net.
    Cable,
    /// A series fuse: a small resistance with a current rating (its limits).
    Fuse,
    /// A current-sensing shunt: a small series resistance whose loss has a limit.
    Shunt,
    /// A connector: `pins` independent series contacts, each with its own in/out port pair,
    /// resistance and current rating.
    Connector,
    /// Ideal-diode-like OR-ing element: current flows only from `in` to `out`.
    Oring,
    /// Hot-swap controller: a series switch with undervoltage lockout, a soft start (turn-on
    /// time) and a current limit, which keeps the inrush into the downstream capacitance down.
    HotSwap,
    /// Behaviour written by the user: a formula for the current at every port, see
    /// [`CustomModel`].
    Custom,
    /// A point where wires meet: its `in` and `out` ports are one net. It lets any number of
    /// wires be joined into one (and a wire be attached to another wire).
    Junction,
}

/// Pins of a connector made from scratch.
pub const CONNECTOR_DEFAULT_PINS: usize = 2;
/// Most pins a connector may have (each pin is a port pair and a resistor).
pub const MAX_CONNECTOR_PINS: usize = 64;

/// The ports of a connector with `pins` pins: `in1`/`out1`, `in2`/`out2`, …
pub fn connector_ports(pins: usize) -> Vec<Port> {
    (1..=pins.clamp(1, MAX_CONNECTOR_PINS))
        .flat_map(|k| {
            [
                Port {
                    name: format!("in{k}"),
                    direction: PortDirection::In,
                },
                Port {
                    name: format!("out{k}"),
                    direction: PortDirection::Out,
                },
            ]
        })
        .collect()
}

impl BlockKind {
    /// Every kind.
    pub const ALL: [BlockKind; 11] = [
        Self::Source,
        Self::Converter,
        Self::Load,
        Self::Cable,
        Self::Fuse,
        Self::Shunt,
        Self::Connector,
        Self::Oring,
        Self::HotSwap,
        Self::Custom,
        Self::Junction,
    ];

    /// Ports a freshly created block of this kind gets.
    pub fn default_ports(self) -> Vec<Port> {
        let port = |name: &str, direction| Port {
            name: name.into(),
            direction,
        };
        match self {
            Self::Source => vec![port("out", PortDirection::Out)],
            Self::Converter | Self::Custom => vec![
                port("in", PortDirection::In),
                port("out", PortDirection::Out),
            ],
            Self::Load => vec![port("in", PortDirection::In)],
            Self::Connector => connector_ports(CONNECTOR_DEFAULT_PINS),
            Self::Cable
            | Self::Fuse
            | Self::Shunt
            | Self::Oring
            | Self::HotSwap
            | Self::Junction => vec![
                port("in", PortDirection::In),
                port("out", PortDirection::Out),
            ],
        }
    }

    /// The parameters (SI units) of a block of this kind: key, value a new block gets, and what
    /// values are allowed. The one table that defaults and checks both read.
    pub fn param_specs(self) -> &'static [ParamSpec] {
        use ParamRange::{Any, Efficiency, NonNegative};
        const fn p(
            key: &'static str,
            default: f64,
            unit: &'static str,
            range: ParamRange,
        ) -> ParamSpec {
            ParamSpec {
                key,
                default,
                unit,
                range,
            }
        }
        match self {
            Self::Source => {
                const {
                    &[
                        p("voltage", 12.0, "V", Any),
                        p("resistance", 0.0, "Ω", NonNegative),
                    ]
                }
            }
            // `rout` is the droop that lets parallel converters share current;
            // `efficiency` is used when the block has no efficiency curves.
            // `cin` / `cout` are capacitances (F) that matter in transient analysis only.
            Self::Converter => {
                const {
                    &[
                        p("vout", 5.0, "V", Any),
                        p("efficiency", 0.9, "", Efficiency),
                        p("rout", 0.01, "Ω", NonNegative),
                        p("cin", 0.0, "F", NonNegative),
                        p("cout", 0.0, "F", NonNegative),
                    ]
                }
            }
            // Constant power, constant current and resistance add up; unused ones are zero.
            // `capacitance` (F) matters in transient analysis only.
            Self::Load => {
                const {
                    &[
                        p("power", 1.0, "W", NonNegative),
                        // How many identical loads are in parallel: currents and powers are
                        // per load, so the circuit scales them and the limits check one of them.
                        p("count", 1.0, "", NonNegative),
                        p("current", 0.0, "A", NonNegative),
                        p("resistance", 0.0, "Ω", NonNegative),
                        p("capacitance", 0.0, "F", NonNegative),
                        // Series resistance of the capacitor, in ohms.
                        p("esr", 0.0, "Ω", NonNegative),
                    ]
                }
            }
            // The parameters of a custom block are the user's own.
            Self::Custom | Self::Junction => const { &[] },
            // `inductance` (H) matters in transient analysis only.
            Self::Cable => {
                const {
                    &[
                        p("resistance", 0.01, "Ω", NonNegative),
                        p("inductance", 0.0, "H", NonNegative),
                    ]
                }
            }
            // A fuse and a shunt are series resistances too, with no inductance to set.
            Self::Fuse => const { &[p("resistance", 0.02, "Ω", NonNegative)] },
            Self::Shunt => const { &[p("resistance", 0.005, "Ω", NonNegative)] },
            // A connector is `pins` independent contacts: one resistance and one current
            // rating each, so the loss is the sum over the pins.
            Self::Connector => {
                const {
                    &[
                        p("pins", 2.0, "", NonNegative),
                        p("resistance", 0.01, "Ω", NonNegative),
                        p("i_max", 5.0, "A", NonNegative),
                    ]
                }
            }
            // `ron` is the on-resistance in series with the diode.
            // `vf` is the forward voltage at 1 A (the exponential diode law does the rest).
            Self::Oring => const { &[p("ron", 0.01, "Ω", NonNegative), p("vf", 0.7, "V", Any)] },
            // `ilimit` caps the current (A), `ramp` is the turn-on time (s, transient only) and
            // `uvlo` the input voltage below which the switch stays off.
            Self::HotSwap => {
                const {
                    &[
                        p("ron", 0.01, "Ω", NonNegative),
                        p("ilimit", 5.0, "A", NonNegative),
                        p("ramp", 0.002, "s", NonNegative),
                        p("uvlo", 4.0, "V", NonNegative),
                    ]
                }
            }
        }
    }

    /// The limits that make sense for this kind, in display order (a subset of [`LIMIT_KEYS`]).
    pub fn limit_keys(self) -> &'static [&'static str] {
        match self {
            Self::Source => &["i_out_max", "p_out_max"],
            Self::Converter => &[
                "i_in_max",
                "i_out_max",
                "p_in_max",
                "p_out_max",
                "p_loss_max",
                "v_in_min",
                "v_in_max",
            ],
            Self::Load => &["v_in_min", "v_in_max", "i_in_max"],
            Self::Cable | Self::Fuse | Self::Shunt => &["i_in_max", "p_loss_max", "v_in_max"],
            Self::Connector => &["i_in_max", "p_loss_max"],
            Self::Oring => &["i_in_max", "p_loss_max"],
            Self::HotSwap => &["i_in_max", "p_loss_max", "v_in_max"],
            Self::Junction => &[],
            Self::Custom => &[
                "i_in_max",
                "i_out_max",
                "p_in_max",
                "p_out_max",
                "p_loss_max",
                "v_in_min",
                "v_in_max",
            ],
        }
    }

    /// Parameters (SI units) a freshly created block of this kind gets.
    pub fn default_params(self) -> BTreeMap<String, f64> {
        self.param_specs()
            .iter()
            .map(|spec| (spec.key.to_owned(), spec.default))
            .collect()
    }
}

/// Which values a parameter takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamRange {
    Any,
    /// Power, resistance, capacitance, ...: a negative number means nothing.
    NonNegative,
    /// An efficiency, in (0, 1].
    Efficiency,
}

impl ParamRange {
    pub fn allows(self, value: f64) -> bool {
        match self {
            Self::Any => true,
            Self::NonNegative => value >= 0.0,
            Self::Efficiency => value > 0.0 && value <= 1.0,
        }
    }

    /// The range of the parameter `key`, whichever kind has it (a key means the same everywhere).
    pub fn of(key: &str) -> Self {
        BlockKind::ALL
            .iter()
            .flat_map(|kind| kind.param_specs())
            .find(|spec| spec.key == key)
            .map_or(Self::Any, |spec| spec.range)
    }
}

/// One parameter of a block kind.
#[derive(Debug, Clone, Copy)]
pub struct ParamSpec {
    pub key: &'static str,
    /// The value a new block gets.
    pub default: f64,
    /// The unit of the SI value (empty: a plain number).
    pub unit: &'static str,
    pub range: ParamRange,
}

/// The unit of a limit: `i_*` is a current, `p_*` a power, `v_*` a voltage.
pub fn limit_unit(key: &str) -> &'static str {
    match key.chars().next() {
        Some('i') => "A",
        Some('p') => "W",
        Some('v') => "V",
        _ => "",
    }
}

/// What the window needs to know about the parameters and limits of the block kinds: the
/// vocabulary lives in the model, the window reads it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Vocabulary {
    pub kinds: Vec<KindVocabulary>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct KindVocabulary {
    pub kind: BlockKind,
    pub params: Vec<ParamInfo>,
    pub limits: Vec<LimitInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ParamInfo {
    pub key: String,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LimitInfo {
    pub key: String,
    pub unit: String,
}

/// The parameters (with units) and limits of every block kind.
pub fn vocabulary() -> Vocabulary {
    Vocabulary {
        kinds: BlockKind::ALL
            .iter()
            .map(|&kind| KindVocabulary {
                kind,
                params: kind
                    .param_specs()
                    .iter()
                    .map(|s| ParamInfo {
                        key: s.key.to_owned(),
                        unit: s.unit.to_owned(),
                    })
                    .collect(),
                limits: kind
                    .limit_keys()
                    .iter()
                    .map(|k| LimitInfo {
                        key: (*k).to_owned(),
                        unit: limit_unit(k).to_owned(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Port {
    /// Unique within its block.
    pub name: String,
    pub direction: PortDirection,
}

/// One point of an efficiency curve.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EfficiencyPoint {
    /// Output current, A.
    pub iout: f64,
    /// 0 < eta <= 1.
    pub eta: f64,
}

/// Efficiency of a converter versus output current at one input voltage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EfficiencyCurve {
    /// Input voltage, V.
    pub vin: f64,
    pub points: Vec<EfficiencyPoint>,
}

/// One measured point of a diode's forward curve: the voltage at a current.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DiodePoint {
    /// Forward current, A; positive.
    pub current: f64,
    /// Forward voltage at that current, V.
    pub voltage: f64,
}

/// Whether a load count is usable: a whole number of at least one.
pub fn is_valid_count(value: f64) -> bool {
    value.is_finite() && value >= 1.0 && value.fract() == 0.0
}

/// Checks that diode points are usable: finite, and with distinct positive currents.
pub fn validate_diode_points(points: &[DiodePoint]) -> Result<(), ModelError> {
    let mut seen = std::collections::BTreeSet::new();
    let ok = points.iter().all(|p| {
        p.current.is_finite()
            && p.current > 0.0
            && p.voltage.is_finite()
            && seen.insert(p.current.to_bits())
    });
    if ok {
        Ok(())
    } else {
        Err(ModelError::InvalidValue)
    }
}

/// The saturation current and emission coefficient of a diode from its measured points, fit
/// by least squares of `V` against `ln I` (the Shockley law `V = n Vt ln(I / Is)`). `None` when
/// the points cannot define a curve; the caller then falls back to `vf` and `ron`.
pub fn diode_fit(points: &[DiodePoint], vt: f64) -> Option<(f64, f64)> {
    if !(vt.is_finite() && vt > 0.0) {
        return None;
    }
    let mut pts: Vec<(f64, f64)> = points
        .iter()
        .filter(|p| p.current.is_finite() && p.current > 0.0 && p.voltage.is_finite())
        .map(|p| (p.current.ln(), p.voltage))
        .collect();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    match pts.as_slice() {
        [] => None,
        [(x, y)] => {
            let is = x.exp() * (-y / vt).exp();
            (is.is_finite() && is > 0.0).then_some((is, 1.0))
        }
        _ => {
            let n = pts.len() as f64;
            let (mx, my) = pts
                .iter()
                .fold((0.0, 0.0), |(sx, sy), (x, y)| (sx + x, sy + y));
            let (mx, my) = (mx / n, my / n);
            let (var, cov) = pts.iter().fold((0.0, 0.0), |(vv, cv), (x, y)| {
                (vv + (x - mx) * (x - mx), cv + (x - mx) * (y - my))
            });
            if var <= 0.0 {
                return None;
            }
            let slope = cov / var;
            let intercept = my - slope * mx;
            let eta = slope / vt;
            let is = (-intercept / slope).exp();
            (slope > 0.0 && eta.is_finite() && eta > 0.0 && is.is_finite() && is > 0.0)
                .then_some((is, eta))
        }
    }
}

/// Checks the rules from Data-Model.md: Vin values distinct, Iout strictly increasing, 0 < eta <= 1.
pub fn validate_curves(curves: &[EfficiencyCurve]) -> Result<(), ModelError> {
    for (i, c) in curves.iter().enumerate() {
        let ok = c.vin.is_finite()
            && c.vin > 0.0
            && !c.points.is_empty()
            && c.points
                .iter()
                .all(|p| p.iout.is_finite() && p.iout >= 0.0 && p.eta > 0.0 && p.eta <= 1.0)
            && c.points.windows(2).all(|w| w[0].iout < w[1].iout)
            && curves[..i].iter().all(|o| o.vin != c.vin);
        if !ok {
            return Err(ModelError::InvalidCurves);
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Block {
    pub id: Uuid,
    pub kind: BlockKind,
    pub name: String,
    pub ports: Vec<Port>,
    /// Values in SI units (V, A, W, Ohm), keyed by parameter name.
    pub params: BTreeMap<String, f64>,
    /// Converter efficiency curves, sorted by `vin`. Empty: the `efficiency` parameter is used.
    #[serde(default)]
    pub curves: Vec<EfficiencyCurve>,
    /// Forward points of a diode (current, voltage), sorted by current. Empty: `vf` and `ron`
    /// describe it instead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diode_points: Vec<DiodePoint>,
    /// Parameter → formula. A formula replaces the numeric value of that parameter; see [`resolve`].
    #[serde(default)]
    pub formulas: BTreeMap<String, String>,
    /// Operating limits checked by the analysis, keyed by [`LIMIT_KEYS`].
    #[serde(default)]
    pub limits: BTreeMap<String, f64>,
    /// Limit → formula. A formula replaces the numeric value of that limit; see [`resolve`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub limit_formulas: BTreeMap<String, String>,
    /// Expected spread of a parameter, used by scenarios (min / nominal / max).
    #[serde(default)]
    pub ranges: BTreeMap<String, Range>,
    /// Library component this block was made from.
    #[serde(default)]
    pub component: Option<ComponentRef>,
    /// Load profile that drives the load in time; ignored by blocks other than loads.
    #[serde(default)]
    pub profile: Option<Uuid>,
    /// The behaviour of a custom block.
    #[serde(default)]
    pub custom: Option<CustomModel>,
    /// Size of a cable or bus bar. While set, `params["resistance"]` is computed from it and cannot
    /// be edited directly.
    #[serde(default)]
    pub geometry: Option<Geometry>,
    /// Group the block belongs to (see [`Group`]).
    #[serde(default)]
    pub group: Option<Uuid>,
    /// Identifies the same block across the clones of a group; edits are mirrored to blocks with
    /// the same twin id.
    #[serde(default)]
    pub twin: Option<Uuid>,
    /// Is the block on? A switched-off block takes no part in the circuit: its ports are open and
    /// it neither supplies nor draws anything.
    #[serde(default = "on")]
    pub enabled: bool,
}

fn on() -> bool {
    true
}

impl Block {
    pub fn new(kind: BlockKind, name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind,
            name: name.into(),
            ports: kind.default_ports(),
            params: kind.default_params(),
            curves: Vec::new(),
            diode_points: Vec::new(),
            formulas: BTreeMap::new(),
            limits: BTreeMap::new(),
            limit_formulas: BTreeMap::new(),
            ranges: BTreeMap::new(),
            component: None,
            profile: None,
            custom: None,
            geometry: None,
            group: None,
            twin: None,
            enabled: true,
        }
    }

    /// A junction is only a point on a net: it cannot be switched off.
    pub fn is_enabled(&self) -> bool {
        self.enabled || self.kind == BlockKind::Junction
    }

    /// Whether the block puts energy into the scheme without taking any: a source, or a custom
    /// block with no input port. The one rule for "where the energy comes from" (checks and
    /// analysis both ask it); whether the block is switched on is a separate question.
    pub fn gives_energy(&self) -> bool {
        self.kind == BlockKind::Source
            || (self.kind == BlockKind::Custom
                && !self.ports.iter().any(|p| p.direction == PortDirection::In))
    }

    /// A parameter's value; a parameter the block does not have reads as 0.
    pub fn param(&self, key: &str) -> f64 {
        self.params.get(key).copied().unwrap_or(0.0)
    }

    /// The current limit (`ilimit`, A) of a hot swap; `None` when it is 0 or missing: no limit.
    /// The one reading, for the circuit and for the over-current warning.
    pub fn current_limit(&self) -> Option<f64> {
        Some(self.param("ilimit")).filter(|limit| *limit > 0.0)
    }

    /// The number of identical loads in parallel (1 when the parameter is absent or zero).
    pub fn parallel_count(&self) -> f64 {
        self.param("count").max(1.0)
    }

    /// The diode curve (`Is`, `n`) from its points, if it has enough of them.
    pub fn diode_fit(&self, vt: f64) -> Option<(f64, f64)> {
        diode_fit(&self.diode_points, vt)
    }

    /// Pins of a connector, from its `pins` parameter and within the allowed range.
    pub fn connector_pins(&self) -> usize {
        self.param("pins")
            .round()
            .clamp(1.0, MAX_CONNECTOR_PINS as f64) as usize
    }

    pub fn port(&self, name: &str) -> Option<&Port> {
        self.ports.iter().find(|p| p.name == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PortRef {
    pub block: Uuid,
    pub port: String,
}

/// Connection from an `Out` port to an `In` port.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Wire {
    pub id: Uuid,
    pub from: PortRef,
    pub to: PortRef,
    /// Where the vertical run of the drawn wire is (canvas x), set by dragging it; `None`: the
    /// default place next to the output (or the input, for wires that merge). Drawing only.
    #[serde(default)]
    pub bend: Option<f64>,
}

/// Canvas position. Kept apart from the logic so that moving blocks does not touch it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Pos {
    pub x: f64,
    pub y: f64,
}

/// Limit keys and what they bound (see `voltaris-analysis`): `i`/`p`/`v` for current, power and
/// voltage, `in`/`out` for the port side, `max`/`min` for the direction of the bound.
pub const LIMIT_KEYS: &[&str] = &[
    "i_in_max",
    "i_out_max",
    "p_in_max",
    "p_out_max",
    "p_loss_max",
    "v_in_min",
    "v_in_max",
    "v_out_min",
    "v_out_max",
];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Range {
    pub min: f64,
    pub max: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spec_table_gives_defaults_and_ranges_that_hold_together() {
        for kind in BlockKind::ALL {
            let defaults = kind.default_params();
            assert_eq!(
                defaults.len(),
                kind.param_specs().len(),
                "{kind:?}: a key twice"
            );
            for spec in kind.param_specs() {
                assert!(spec.range.allows(spec.default), "{kind:?}.{}", spec.key);
                // A key means the same range in every kind that has it.
                assert_eq!(
                    ParamRange::of(spec.key),
                    spec.range,
                    "{kind:?}.{}",
                    spec.key
                );
            }
        }
        assert!(!ParamRange::of("power").allows(-1.0));
        assert_eq!(BlockKind::Load.param_specs()[0].unit, "W");
        assert!(!ParamRange::of("efficiency").allows(1.5));
        assert!(ParamRange::of("voltage").allows(-5.0));
    }

    #[test]
    fn every_kind_offers_known_limits_with_a_unit_and_every_parameter_has_a_consistent_unit() {
        for kind in BlockKind::ALL {
            for key in kind.limit_keys() {
                assert!(LIMIT_KEYS.contains(key), "{kind:?}: unknown limit {key}");
                assert!(!limit_unit(key).is_empty(), "{key} has no unit");
            }
            for spec in kind.param_specs() {
                // A key has the same unit in every kind that has it.
                for other in BlockKind::ALL {
                    for o in other.param_specs().iter().filter(|o| o.key == spec.key) {
                        assert_eq!(o.unit, spec.unit, "{}", spec.key);
                    }
                }
            }
        }
        assert_eq!(vocabulary().kinds.len(), BlockKind::ALL.len());
    }
}
