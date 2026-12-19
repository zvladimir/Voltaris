//! Geometry of a cable or bus bar: its resistance follows from the cross-section, the length, the
//! material and the temperature (`R = ρ(T) · L / A`), so it does not have to be typed in.

use serde::{Deserialize, Serialize};

/// How the cross-section is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum CrossSection {
    /// A round wire: `diameter`.
    Round,
    /// A flat bar or a rectangular conductor: `width` × `thickness`.
    Rect,
    /// The area is given directly.
    Area,
}

/// Conductor material. `Custom` uses the `resistivity` and `temp_coeff` of the [`Geometry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Material {
    Copper,
    Aluminium,
    Silver,
    Gold,
    Brass,
    Steel,
    Nickel,
    Tin,
    Custom,
}

impl Material {
    /// Typical resistivity at 20 °C (Ω·m) and temperature coefficient (1/K). `None` for `Custom`.
    pub fn properties(self) -> Option<(f64, f64)> {
        Some(match self {
            Self::Copper => (1.724e-8, 0.00393),
            Self::Aluminium => (2.82e-8, 0.0039),
            Self::Silver => (1.59e-8, 0.0038),
            Self::Gold => (2.44e-8, 0.0034),
            Self::Brass => (6.4e-8, 0.0015),
            Self::Steel => (1.43e-7, 0.0045),
            Self::Nickel => (6.99e-8, 0.006),
            Self::Tin => (1.09e-7, 0.0045),
            Self::Custom => return None,
        })
    }
}

/// All sizes in SI units: metres, square metres, Ω·m, degrees Celsius.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Geometry {
    pub shape: CrossSection,
    /// Used by `Round`.
    pub diameter: f64,
    /// Used by `Rect`.
    pub width: f64,
    pub thickness: f64,
    /// Used by `Area`.
    pub area: f64,
    pub length: f64,
    pub material: Material,
    /// Resistivity at 20 °C of a `Custom` material.
    pub resistivity: f64,
    /// Temperature coefficient of a `Custom` material.
    pub temp_coeff: f64,
    /// Conductor temperature.
    pub temperature: f64,
}

/// Largest size accepted, in metres (and metres of length), against typing slips.
const MAX_SIZE: f64 = 1.0e5;

impl Default for Geometry {
    /// 1 m of round copper wire, 1.6 mm in diameter, at 20 °C.
    fn default() -> Self {
        Self {
            shape: CrossSection::Round,
            diameter: 1.6e-3,
            width: 20e-3,
            thickness: 3e-3,
            area: 2.0e-6,
            length: 1.0,
            material: Material::Copper,
            resistivity: 1.724e-8,
            temp_coeff: 0.00393,
            temperature: 20.0,
        }
    }
}

impl Geometry {
    /// Cross-section area, m².
    pub fn cross_section(&self) -> f64 {
        match self.shape {
            CrossSection::Round => std::f64::consts::PI * (self.diameter / 2.0).powi(2),
            CrossSection::Rect => self.width * self.thickness,
            CrossSection::Area => self.area,
        }
    }

    /// Resistivity at the conductor temperature, Ω·m.
    pub fn resistivity_at_temperature(&self) -> f64 {
        let (rho, alpha) = self
            .material
            .properties()
            .unwrap_or((self.resistivity, self.temp_coeff));
        rho * (1.0 + alpha * (self.temperature - 20.0))
    }

    /// Resistance of the conductor, Ω.
    pub fn resistance(&self) -> f64 {
        self.resistivity_at_temperature() * self.length / self.cross_section()
    }

    /// Whether every number is usable: the sizes that the shape needs are positive and sane, the
    /// resistivity is positive at the conductor temperature.
    pub fn is_valid(&self) -> bool {
        let size = |v: f64| v.is_finite() && v > 0.0 && v <= MAX_SIZE;
        let section = match self.shape {
            CrossSection::Round => size(self.diameter),
            CrossSection::Rect => size(self.width) && size(self.thickness),
            CrossSection::Area => size(self.area),
        };
        let custom = self.material != Material::Custom
            || (size(self.resistivity)
                && self.temp_coeff.is_finite()
                && self.temp_coeff.abs() < 0.1);
        section
            && custom
            && size(self.length)
            && self.temperature.is_finite()
            && (-100.0..=1000.0).contains(&self.temperature)
            && self.resistivity_at_temperature() > 0.0
            && self.resistance().is_finite()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * b.abs().max(1e-12)
    }

    #[test]
    fn round_copper_wire() {
        // 1 m of 1.6 mm copper wire: about 8.6 mΩ.
        let g = Geometry::default();
        assert!(g.is_valid());
        assert!(close(
            g.cross_section(),
            std::f64::consts::PI * 0.8e-3 * 0.8e-3
        ));
        let r = g.resistance();
        assert!((r - 8.576e-3).abs() < 5e-6, "{r}");
    }

    #[test]
    fn rectangular_bus_bar_and_direct_area() {
        // 0.5 m of 20 × 3 mm copper bar.
        let bar = Geometry {
            shape: CrossSection::Rect,
            length: 0.5,
            ..Geometry::default()
        };
        assert!(close(bar.resistance(), 1.724e-8 * 0.5 / 60e-6));
        // The same section given as an area gives the same resistance.
        let same = Geometry {
            shape: CrossSection::Area,
            area: 60e-6,
            length: 0.5,
            ..Geometry::default()
        };
        assert!(close(bar.resistance(), same.resistance()));
    }

    #[test]
    fn material_and_temperature_change_the_resistance() {
        let cu = Geometry::default();
        let al = Geometry {
            material: Material::Aluminium,
            ..cu.clone()
        };
        assert!(al.resistance() > cu.resistance());
        let hot = Geometry {
            temperature: 100.0,
            ..cu.clone()
        };
        assert!(close(
            hot.resistance(),
            cu.resistance() * (1.0 + 0.00393 * 80.0)
        ));
        // A custom material takes its own numbers.
        let custom = Geometry {
            material: Material::Custom,
            resistivity: 1.0e-7,
            temp_coeff: 0.0,
            ..cu.clone()
        };
        assert!(close(
            custom.resistance(),
            cu.resistance() * 1.0e-7 / 1.724e-8
        ));
    }

    #[test]
    fn unusable_geometry_is_refused() {
        let ok = Geometry::default();
        let mut bad = vec![];
        for edit in [
            |g: &mut Geometry| g.diameter = 0.0,
            |g: &mut Geometry| g.length = -1.0,
            |g: &mut Geometry| g.length = f64::NAN,
            |g: &mut Geometry| g.temperature = 5000.0,
            |g: &mut Geometry| g.diameter = 1.0e9,
            |g: &mut Geometry| {
                g.material = Material::Custom;
                g.resistivity = 0.0;
            },
            |g: &mut Geometry| {
                g.material = Material::Custom;
                g.temp_coeff = 1.0;
            },
        ] {
            let mut g = ok.clone();
            edit(&mut g);
            bad.push(g);
        }
        assert!(bad.iter().all(|g| !g.is_valid()));
        // Sizes of a shape that is not selected do not matter.
        let unused = Geometry {
            width: 0.0,
            area: f64::NAN,
            ..ok
        };
        assert!(unused.is_valid());
    }
}
