//! P06. Isotropic, lossless dielectric films and power-normalized polarized rays.
//! Light uses exp(+ikz − iωt). Layer order follows the incident ray.
//! See docs/films.md for the conventions and checks.
use serde::{Deserialize, Serialize};
mod polarization;
mod propagation;
mod stack;
pub use polarization::{Analysis, Interface, Jones, Source, analyze};
pub use propagation::{Beam, Plane, gaussian};
pub use stack::{Channel, Complex, Response, response};

/// A homogeneous layer with constant real index. Thickness is measured along the normal.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub index: f64,
    pub thickness_nm: f64,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            index: 1.38,
            thickness_nm: 550.0 / (4.0 * 1.38),
        }
    }
}

pub const MAX_LAYERS: usize = 64;

pub fn validate(layers: &[Layer]) -> Result<(), String> {
    if layers.len() > MAX_LAYERS {
        return Err(format!("At most {MAX_LAYERS} layers per surface"));
    }
    for (i, layer) in layers.iter().enumerate() {
        if !(1.0..=10.0).contains(&layer.index) || !(0.01..=100_000.0).contains(&layer.thickness_nm)
        {
            return Err(format!(
                "Layer {} needs index 1–10 and thickness 0.01–100000 nm",
                i + 1
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_nonfinite_or_excess_layers() {
        assert!(validate(&[Layer::default(); MAX_LAYERS]).is_ok());
        assert!(validate(&[Layer::default(); MAX_LAYERS + 1]).is_err());
        assert!(
            validate(&[Layer {
                index: f64::NAN,
                ..Layer::default()
            }])
            .is_err()
        );
    }
}
