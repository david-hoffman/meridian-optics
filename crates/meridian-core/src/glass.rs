//! Offline Sellmeier data for geometric tracing in air (n = 1).
//! The caller supplies wavelengths in metres at the fixed catalog conditions.
//! See docs/glass.md for the CC0 sources, assumptions and precision checks.
//!
//! A 30° ray refracted by a plane obeys n sin θ = 1/2 in the glass.
//!
//! ```
//! use meridian_core::{Outcome, Ray, Surface, System, glass};
//! let selected = glass::lookup("N-BK7").unwrap();
//! let n = selected.index(glass::D_M).unwrap();
//! let system = System::new(vec![Surface {
//!     vertex_z: 0.0, radius: None, semi_diameter: 0.010, n_after: n,
//! }]).unwrap();
//! let ray = Ray {
//!     id: 0, position: [0.0, 0.0, -0.001],
//!     direction: [0.5, 0.0, 0.75_f64.sqrt()],
//! };
//! let Outcome::Transmitted { direction, .. } = system.trace(&[ray])[0].outcome
//! else { panic!("expected transmission") };
//! assert!((direction[0] * 1.5168000345005885 - 0.5).abs() < 1e-12);
//! ```

use std::fmt;

/// Git commit in polyanskiy/refractiveindex.info-database.
pub const SOURCE_REVISION: &str = "e6d15e364f70de1cad8a96a20f75689f2fba8b21";
pub const REFERENCE_TEMPERATURE_K: f64 = 293.0;

/// Standard F, d and C spectral lines in metres.
pub const F_M: f64 = 486.1327e-9;
pub const D_M: f64 = 587.5618e-9;
pub const C_M: f64 = 656.2725e-9;

/// One reviewed formula 2 record. Read the full source identity before reuse.
#[derive(Debug)]
pub struct Glass {
    pub name: &'static str,
    /// Lowercase SHA-256 of the complete upstream YAML file.
    pub source_sha256: &'static str,
    /// Inclusive minimum and maximum wavelengths, in metres.
    pub wavelength_range_m: [f64; 2],
    // Three pairs of dimensionless B and C in square micrometres.
    terms: [[f64; 2]; 3],
}

pub static N_BK7: Glass = Glass {
    name: "N-BK7",
    source_sha256: "87da400af68251beaeb605a85fb949483fa082c609a5b1d78b4823cb9f4f65b8",
    wavelength_range_m: [300e-9, 2500e-9],
    terms: [
        [1.03961212, 0.00600069867],
        [0.231792344, 0.0200179144],
        [1.01046945, 103.560653],
    ],
};

pub static N_F2: Glass = Glass {
    name: "N-F2",
    source_sha256: "85c50ba2f37383a07a3e7dd85cea8c25ef9c7e090500e73ac8398315fe6ddd0a",
    wavelength_range_m: [365e-9, 2500e-9],
    terms: [
        [1.39757037, 0.00995906143],
        [0.159201403, 0.0546931752],
        [1.2686543, 119.248346],
    ],
};

mod schott;
pub use schott::CATALOG;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlassError {
    UnknownName,
    SourceMismatch,
    InvalidWavelength,
    OutOfRange {
        name: &'static str,
        min_m: f64,
        max_m: f64,
    },
    Numerical,
}

impl fmt::Display for GlassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownName => f.write_str("unknown glass name"),
            Self::SourceMismatch => f.write_str("glass source SHA-256 does not match"),
            Self::InvalidWavelength => f.write_str("expected positive finite wavelength in metres"),
            Self::OutOfRange { name, min_m, max_m } => {
                write!(f, "{name} requires wavelengths from {min_m} to {max_m} m")
            }
            Self::Numerical => f.write_str("invalid Sellmeier evaluation"),
        }
    }
}

impl std::error::Error for GlassError {}

/// Look up a new selection by exact catalog name.
pub fn lookup(name: &str) -> Option<&'static Glass> {
    CATALOG.iter().copied().find(|glass| glass.name == name)
}

/// Resolve a saved selection without silently substituting another record.
pub fn resolve(name: &str, sha256: &str) -> Result<&'static Glass, GlassError> {
    let glass = lookup(name).ok_or(GlassError::UnknownName)?;
    if glass.source_sha256 != sha256 {
        return Err(GlassError::SourceMismatch);
    }
    Ok(glass)
}

impl Glass {
    /// Real index relative to air at 293 K. Extrapolation is rejected.
    pub fn index(&self, wavelength_m: f64) -> Result<f64, GlassError> {
        if !wavelength_m.is_finite() || wavelength_m <= 0.0 {
            return Err(GlassError::InvalidWavelength);
        }
        let [min_m, max_m] = self.wavelength_range_m;
        if !(min_m..=max_m).contains(&wavelength_m) {
            return Err(GlassError::OutOfRange {
                name: self.name,
                min_m,
                max_m,
            });
        }
        // Formula 2 with zero offset. C already has units µm².
        let lambda_sq = (wavelength_m * 1e6).powi(2);
        let mut n_sq = 1.0;
        for [b, c] in self.terms {
            if lambda_sq == c {
                return Err(GlassError::Numerical);
            }
            n_sq += b * lambda_sq / (lambda_sq - c);
        }
        if !n_sq.is_finite() || n_sq <= 0.0 {
            return Err(GlassError::Numerical);
        }
        Ok(n_sq.sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(value: f64, expected: f64, tolerance: f64) {
        assert!(
            (value - expected).abs() <= tolerance,
            "{value} != {expected}"
        );
    }

    #[test]
    fn catalog_matches_reviewed_extract() {
        let mut rows = include_str!("../../../data/glass/records.csv")
            .lines()
            .skip(1);
        for &glass in &CATALOG[..2] {
            let fields: Vec<_> = rows.next().unwrap().split(',').collect();
            let number = |i: usize| fields[i].parse::<f64>().unwrap();
            assert_eq!(fields[0], glass.name);
            assert_eq!(fields[1], "2");
            for (i, bound) in glass.wavelength_range_m.into_iter().enumerate() {
                near(bound * 1e6, number(i + 2), 1e-15);
            }
            assert_eq!(number(4), REFERENCE_TEMPERATURE_K);
            assert_eq!(number(5), 0.0);
            for (i, pair) in glass.terms.iter().enumerate() {
                assert_eq!(*pair, [number(6 + 2 * i), number(7 + 2 * i)]);
            }
            assert_eq!(fields[14], glass.source_sha256);
        }
        assert!(rows.next().is_none());
    }

    #[test]
    fn saved_material_requires_exact_source_identity() {
        for glass in CATALOG {
            let found = resolve(glass.name, glass.source_sha256).unwrap();
            assert!(std::ptr::eq(found, glass));
        }
        assert_eq!(
            resolve("BK7", N_BK7.source_sha256).unwrap_err(),
            GlassError::UnknownName
        );
        assert_eq!(
            resolve("N-F2", N_BK7.source_sha256).unwrap_err(),
            GlassError::SourceMismatch
        );
    }

    #[test]
    fn full_schott_catalog_matches_decimal_dispersion_and_closed_domains() {
        for (&glass, reference) in CATALOG.iter().zip(schott::REFERENCE) {
            let [lower, upper] = glass.wavelength_range_m;
            let [f, d, c, blue, red] =
                [F_M, D_M, C_M, lower, upper].map(|w| glass.index(w).unwrap());
            assert!(blue > f && f > d && d > c && c > red && red > 1.);
            let vd = (d - 1.) / (f - c);
            for (i, x) in [f, d, c, vd, blue, red].into_iter().enumerate() {
                near(x, reference[i], if i == 3 { 1e-11 } else { 2e-15 });
            }
            for w in [lower.next_down(), upper.next_up()] {
                assert!(matches!(glass.index(w), Err(GlassError::OutOfRange { .. })));
            }
        }
    }

    #[test]
    fn spectral_lines_and_abbe_number_match_decimal_reference() {
        // Independently computed to 80 digits by data/glass/reference.py.
        for (glass, expected, abbe) in [
            (
                &N_BK7,
                [1.5223762897312287, 1.5168000345005885, 1.5143223472613747],
                64.16733623749899,
            ),
            (
                &N_F2,
                [1.6320778636348956, 1.6200531373031555, 1.615057901310349],
                36.43093477409786,
            ),
        ] {
            let indices = [F_M, D_M, C_M].map(|w| glass.index(w).unwrap());
            for (n, reference) in indices.into_iter().zip(expected) {
                near(n, reference, 2e-15);
            }
            let [f, d, c] = indices;
            near((d - 1.0) / (f - c), abbe, 1e-11);
        }
    }

    #[test]
    fn closed_domain_and_no_extrapolation() {
        for (glass, bounds) in [
            (&N_BK7, [1.5527702635738705, 1.4860177095710363]),
            (&N_F2, [1.667075983765283, 1.5780487260271876]),
        ] {
            let [min, max] = glass.wavelength_range_m;
            near(glass.index(min).unwrap(), bounds[0], 2e-15);
            near(glass.index(max).unwrap(), bounds[1], 2e-15);
            for w in [min.next_down(), max.next_up(), 0.5875618] {
                assert!(matches!(glass.index(w), Err(GlassError::OutOfRange { .. })));
            }
            for w in [0.0, -D_M, f64::INFINITY, f64::NAN] {
                assert_eq!(glass.index(w), Err(GlassError::InvalidWavelength));
            }
        }
    }

    #[test]
    fn formula_two_uses_squared_resonances_and_rejects_poles() {
        let glass = Glass {
            name: "synthetic",
            wavelength_range_m: [0.5e-6, 2.5e-6],
            source_sha256: "",
            terms: [[1.0, 0.25], [0.0, 0.0], [0.0, 0.0]],
        };
        // At 1 µm, n² = 1 + 1/(1−1/4). The resonance itself is singular.
        near(glass.index(1e-6).unwrap(), (7.0_f64 / 3.0).sqrt(), 2e-15);
        assert_eq!(glass.index(0.5e-6), Err(GlassError::Numerical));
        let negative = Glass {
            terms: [[1.0, 1.5], [0.0, 0.0], [0.0, 0.0]],
            ..glass
        };
        assert_eq!(negative.index(1e-6), Err(GlassError::Numerical));
    }
}
