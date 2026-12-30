//! P01. Polychromatic RMS and common image-plane fit in detector coordinates.
//! Recenter each field independently, retaining transverse color within a field.
use super::{
    Lens,
    geometry::{Reason, Train},
};
use std::{
    f64::consts::TAU,
    sync::atomic::{AtomicBool, Ordering},
};

pub const RINGS: usize = 32;
pub const AZIMUTHS: usize = 16;
pub const SAMPLES: usize = RINGS * AZIMUTHS;
pub struct Field {
    /// One slot per launch per wavelength, in ring-major order.
    pub points: Vec<Vec<Option<[f64; 2]>>>,
    pub center: [f64; 2],
    pub rms_um: f64,
    pub transmission: f64,
    pub losses: std::collections::BTreeMap<String, usize>,
}
impl Field {
    /// Equal-area surviving rays for one line. Recenter this metric independently,
    /// keeping the polychromatic centroid as the shared origin of the spot plots.
    pub fn monochromatic(&self, line: usize) -> Option<(usize, f64)> {
        let points = self.points.get(line)?.iter().flatten();
        let origin = *points.clone().next()?;
        let count = points.clone().count();
        let mean: [f64; 2] = std::array::from_fn(|i| {
            points.clone().map(|p| p[i] - origin[i]).sum::<f64>() / count as f64
        });
        let ss = points
            .map(|p| (p[0] - origin[0] - mean[0]).powi(2) + (p[1] - origin[1] - mean[1]).powi(2))
            .sum::<f64>();
        Some((count, (ss / count as f64).sqrt() * 1e3))
    }
}
pub struct Snapshot {
    pub fields: Vec<Field>,
    pub rms_um: f64,
    pub focus_mm: Option<f64>,
}
impl Lens {
    pub fn spots(&self, cancel: &AtomicBool) -> Result<Snapshot, String> {
        self.validate()?;
        let systems = self
            .lines
            .iter()
            .map(|l| Train::new(self, l[0]))
            .collect::<Result<Vec<_>, _>>()?;
        let mut fields = Vec::new();
        let mut objective = [0.; 3];
        let mut total_flux = 0.;
        let field_weight: f64 = self.fields.iter().map(|v| v[1]).sum();
        let line_weight: f64 = self.lines.iter().map(|v| v[1]).sum();
        for &[angle, fw] in &self.fields {
            let mut points = Vec::new();
            let mut samples = Vec::new();
            let mut mean = [0.; 4];
            let mut flux = 0.;
            let mut losses = std::collections::BTreeMap::new();
            for (system, &[nm, w]) in systems.iter().zip(&self.lines) {
                let mut band = Vec::with_capacity(SAMPLES);
                for i in 0..RINGS {
                    if cancel.load(Ordering::Relaxed) {
                        return Err("Cancelled".into());
                    }
                    let r = ((i as f64 + 0.5) / RINGS as f64).sqrt();
                    for j in 0..AZIMUTHS {
                        let (s, c) = (TAU * j as f64 / AZIMUTHS as f64).sin_cos();
                        match system.trace(angle, [r * c, r * s]) {
                            Ok(ray) => {
                                let data = [ray.xy[0], ray.xy[1], ray.slope[0], ray.slope[1]];
                                let weight = w / (line_weight * SAMPLES as f64);
                                flux += weight;
                                for k in 0..4 {
                                    mean[k] += weight * data[k];
                                }
                                samples.push((weight, data));
                                band.push(Some(ray.xy));
                            }
                            Err(e) if matches!(e.reason, Reason::Numerical | Reason::Grazing) => {
                                return Err(format!(
                                    "{angle}° · {nm} nm · unresolved ray {} · {e}",
                                    band.len() + 1
                                ));
                            }
                            Err(e) => {
                                *losses.entry(e.to_string()).or_default() += 1;
                                band.push(None);
                            }
                        }
                    }
                }
                points.push(band);
            }
            if samples.is_empty() {
                return Err(format!("{angle}°: no detector hits · {losses:?}"));
            }
            mean.iter_mut().for_each(|x| *x /= flux);
            let mut fit = [0.; 3];
            for (weight, data) in samples {
                for k in 0..2 {
                    let x = data[k] - mean[k];
                    let s = data[k + 2] - mean[k + 2];
                    fit[0] += weight * x * x;
                    fit[1] += weight * x * s;
                    fit[2] += weight * s * s;
                }
            }
            total_flux += flux * fw / field_weight;
            for k in 0..3 {
                objective[k] += fw / field_weight * fit[k];
            }
            fields.push(Field {
                points,
                center: [mean[0], mean[1]],
                rms_um: (fit[0] / flux).sqrt() * 1e3,
                transmission: flux.min(1.),
                losses,
            });
        }
        if !objective.iter().all(|v| v.is_finite()) {
            return Err("Detector moments overflow".into());
        }
        let mut focus_mm = None;
        if objective[2] > 1e-26 {
            let mut candidate = self.clone();
            let gap = self.rows.last().unwrap().gap - objective[1] / objective[2];
            candidate.rows.last_mut().unwrap().gap = gap;
            if Train::new(&candidate, self.lines[0][0]).is_ok() {
                focus_mm = Some(gap);
            }
        }
        Ok(Snapshot {
            fields,
            rms_um: (objective[0] / total_flux).sqrt() * 1e3,
            focus_mm,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::Document;
    #[test]
    fn compare_triplet_to_independent_sphere_backend() {
        let mut doc = Document::new(Lens::triplet());
        let token = AtomicBool::new(false);
        let mut previous = f64::INFINITY;
        for _ in 0..2 {
            let snapshot = doc.lens.spots(&token).unwrap();
            let comparison = doc.design().unwrap().compare(&token).unwrap();
            assert!(snapshot.rms_um < previous);
            previous = snapshot.rms_um;
            let mut worst: f64 = 0.;
            for (f, reference) in snapshot.fields.iter().zip(comparison.fields) {
                for (i, (b, line)) in f.points.iter().zip(reference.lines).enumerate() {
                    let (n, rms) = f.monochromatic(i).unwrap();
                    assert_eq!(n, SAMPLES);
                    assert!(
                        (rms * 1e-6 - line.metrics.unwrap().spot.current.unwrap().rms_radius_m)
                            .abs()
                            < 1e-12
                    );
                    assert_eq!(b.len(), line.samples.len());
                    for (xy, sample) in b.iter().zip(line.samples) {
                        let target = sample.sensor_m.expect("clear triplet pupil");
                        for (a, b) in xy.unwrap().into_iter().zip(target) {
                            worst = worst.max((a * 1e-3 - b).abs());
                        }
                    }
                }
            }
            eprintln!(
                "P01 RMS {} µm, optimum {:?} mm, worst {worst:e} m",
                snapshot.rms_um, snapshot.focus_mm
            );
            assert!(worst < 1e-12);
            assert!((snapshot.rms_um * 1e-6 - comparison.rms_radius_m.unwrap()).abs() < 1e-12);
            doc.lens.rows.last_mut().unwrap().gap = snapshot.focus_mm.unwrap();
        }
        // The narrower last face clips seven off-axis rays. Keep the incident
        // weights of survivors when forming the common focus and RMS.
        doc.lens.rows[6].semi = 10.;
        let clipped = doc.lens.spots(&token).unwrap();
        assert_eq!(clipped.fields[2].losses.values().sum::<usize>(), 7);
        let reference = doc.design().unwrap().compare(&token).unwrap();
        assert!((clipped.rms_um * 1e-6 - reference.rms_radius_m.unwrap()).abs() < 1e-12);
        token.store(true, Ordering::Relaxed);
        assert!(doc.lens.spots(&token).err().unwrap().contains("Cancelled"));
    }
}
