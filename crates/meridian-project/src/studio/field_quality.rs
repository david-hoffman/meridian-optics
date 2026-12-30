//! P03. Scalar local diffraction about a field's chief intercept.
//! See docs/field-quality.md for the reference plane, flux and spatial axes.
use super::{
    Lens,
    geometry::{Reason, Trace, Train},
};
use meridian_core::diffraction::{self, Grid, Image, Sample};
use std::sync::atomic::{AtomicBool, Ordering};

mod mesh;
use mesh::{Mesh, Node};
#[cfg(test)]
mod tests;

#[derive(Debug)]
pub struct Report {
    /// A common sensor origin, even for the weighted PSF.
    pub reference_mm: [f64; 2],
    /// The exit cone departs substantially from the assumed reference sphere.
    pub outside_near_focus: bool,
    /// Selected line's piston-removed OPD in waves, row-major, increasing y.
    pub wavefront: Vec<Option<f64>>,
    pub rms_waves: f64,
    pub pv_waves: f64,
    /// Ratio of the sampled PSF peak to the ideal peak on the same pupil(s).
    pub strehl: f64,
    /// Approximate geometric throughput, with the supplied relative line weights.
    pub transmission: f64,
    pub image: Image,
}

fn poll(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Diffraction cancelled".into())
    } else {
        Ok(())
    }
}

// Continue each outgoing geometrical ray to the rear vertex plane. Compare
// with a reference sphere there. Only differences enter the complex field.
fn node(ray: &Trace, gap: f64, target: [f64; 2], nm: f64, piston: f64) -> Result<Node, String> {
    let index = ray.hits.last().unwrap().n_after;
    let [x, y] = std::array::from_fn(|i| (-gap).mul_add(ray.slope[i], ray.xy[i] - target[i]));
    let range = gap.hypot(x.hypot(y));
    let axial_path = gap * 1_f64.hypot(ray.slope[0].hypot(ray.slope[1]));
    let scale = 1e6 / nm;
    let waves = ((ray.opl - piston) + index * (range - axial_path)) * scale;
    // Frequencies in cycles/mm, conjugate to displacements on the detector.
    let q = [x, y].map(|v| index * scale * (v / range));
    if !waves.is_finite()
        || !q.iter().all(|x| x.is_finite())
        || ray.opl.abs().max(index * axial_path) * scale * f64::EPSILON > 1e-5
    {
        return Err("Optical path cannot resolve the phase at this wavelength".into());
    }
    Ok(Node { q, waves })
}

fn chief(train: &Train, field: f64) -> Result<Trace, String> {
    train
        .trace(field, [0., 0.])
        .map_err(|e| format!("No chief ray at {field}° · {e}"))
}

// A transparent dummy surface changes neither the wave nor its angular
// extent. Keep its clipping, but project the pupil at the last optical
// interaction, parallel to the local detector even across a frame break.
fn reference_distance(train: &Train, lens: &Lens, chief: &Trace) -> Result<f64, String> {
    let last = chief
        .hits
        .iter()
        .zip(&lens.rows)
        .rposition(|(h, r)| r.mirror || h.n_before != h.n_after)
        .unwrap_or(0);
    let v = train.point(last, 0., 0.)?;
    let end = train.sensor(0., 0.);
    let [[x, y, z], [a, b, c]] = chief.detector_axes;
    let normal = [y * c - z * b, z * a - x * c, x * b - y * a];
    let d = (0..3).map(|k| (end[k] - v[k]) * normal[k]).sum::<f64>();
    if d > 0. && d.is_finite() {
        Ok(d)
    } else {
        Err("No forward pupil reference plane".into())
    }
}

fn trace_pupil(
    lens: &Lens,
    field: f64,
    target: [f64; 2],
    line: usize,
    n: usize,
    cancel: &AtomicBool,
) -> Result<(Mesh, bool), String> {
    let [nm, weight] = lens.lines[line];
    let train = Train::new(lens, nm)?;
    let chief = chief(&train, field)?;
    let gap = reference_distance(&train, lens, &chief)?;
    let mut cone = 0_f64;
    let mut mismatch = 0_f64;
    let direction = |ray: &Trace| {
        let length = 1_f64.hypot(ray.slope[0].hypot(ray.slope[1]));
        ray.slope.map(|v| v / length)
    };
    let axis = direction(&chief);
    let index = chief.hits.last().unwrap().n_after;
    let mut mesh = Mesh::new(n, nm, weight, index);
    for j in 0..=n {
        poll(cancel)?;
        for i in 0..=n {
            let point = mesh::pupil(i, j, n);
            let value = match train.trace(field, point) {
                Ok(ray) => {
                    let sample = node(&ray, gap, target, nm, chief.opl)?;
                    // A ray aimed at the reference point would have transverse
                    // direction -q λ/n. Compare the actual directions to that
                    // approximation in units of the exit cone semi-aperture.
                    let [a, b] = direction(&ray);
                    let [x, y] = sample.q.map(|v| v * nm * 1e-6 / index);
                    cone = cone.max((a - axis[0]).hypot(b - axis[1]));
                    mismatch = mismatch.max((a + x).hypot(b + y));
                    Some(sample)
                }
                Err(loss) if loss.reason == Reason::Clipped => None,
                Err(loss) => return Err(format!("Unresolved pupil at {field}°, {nm} nm · {loss}")),
            };
            mesh.push(point, value);
        }
    }
    Ok((mesh, cone == 0. || mismatch > 0.1 * cone))
}

fn stats(samples: &[Sample]) -> (Vec<Option<f64>>, f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut weight = 0.;
    let mut phase = 0.;
    for s in samples.iter().filter(|s| s.amplitude > 0.) {
        lo = lo.min(s.waves);
        hi = hi.max(s.waves);
        weight += s.amplitude.powi(2);
        phase += s.amplitude.powi(2) * s.waves;
    }
    let piston = phase / weight;
    let mut variance = 0.;
    let field = samples
        .iter()
        .map(|s| {
            let w = s.waves - piston;
            variance += s.amplitude.powi(2) * w * w;
            (s.amplitude > 0.).then_some(w)
        })
        .collect();
    (field, (variance / weight).sqrt(), hi - lo)
}

/// Trace the requested field and line of a native prescription. With `weighted`
/// enabled, combine all line intensities about the selected line's chief ray.
/// Wavefront values are always for the selected line. Pass 32, 64, 128 or 256
/// samples across the pupil. A returned alias warning invalidates quantitative use.
pub fn calculate(
    lens: &Lens,
    field: usize,
    line: usize,
    weighted: bool,
    resolution: usize,
    cancel: &AtomicBool,
) -> Result<Report, String> {
    poll(cancel)?;
    lens.validate()?;
    let n = resolution;
    if ![32, 64, 128, 256].contains(&n) {
        return Err("Expected 32, 64, 128 or 256 samples across the pupil".into());
    }
    let angle = lens.fields.get(field).ok_or("Unknown field")?[0];
    let nm = lens.lines.get(line).ok_or("Unknown wavelength")?[0];
    let reference_mm = chief(&Train::new(lens, nm)?, angle)?.xy;
    let mut meshes = Vec::new();
    let mut outside_near_focus = false;
    let mut dq = 0_f64;
    let mut power = 0.;
    let mut input = 0.;
    for i in 0..lens.lines.len() {
        if !weighted && i != line {
            continue;
        }
        let (mesh, far) = trace_pupil(lens, angle, reference_mm, i, n, cancel)?;
        outside_near_focus |= far;
        dq = dq.max(mesh.step()?);
        input += mesh.weight;
        meshes.push((i, mesh));
    }
    let m = 4 * n;
    let mut result: Option<Image> = None;
    let mut selected = None;
    let mut ideal = 0.;
    for (i, mesh) in meshes {
        poll(cancel)?;
        let (samples, transmission, undersampled) = mesh.raster(dq, cancel)?;
        if i == line {
            // The selected wavefront retains its own native grid when a
            // shorter line widens the spectral PSF frequency span.
            let step = mesh.step()?;
            selected = Some(if step == dq {
                stats(&samples)
            } else {
                stats(&mesh.raster(step, cancel)?.0)
            });
        }
        // A synthetic flat pupil with this pitch has precisely the target
        // transverse frequencies. The physical q-grid spacing is in cycles/mm.
        let vacuum_m = mesh.nm * 1e-9;
        let distance_m = lens.rows.last().unwrap().gap * 1e-3;
        let grid = Grid {
            side: n,
            padded_side: m,
            pupil_pitch_m: dq * 1000. * distance_m * (vacuum_m / mesh.index),
            distance_m,
            vacuum_m,
            image_index: mesh.index,
        };
        let mut image = diffraction::monochromatic(grid, &samples).map_err(|e| e.to_string())?;
        image.phase_alias_risk |= undersampled;
        let sum_a: f64 = samples.iter().map(|s| s.amplitude).sum();
        let sum_a2: f64 = samples.iter().map(|s| s.amplitude.powi(2)).sum();
        let w = mesh.weight * transmission;
        // At zero phase all phasors align at the origin. Use the same Parseval
        // normalization as the single-line FFT. Accumulate intensities, not MTFs.
        let line_ideal = (sum_a / (m as f64 * image.pitch_m)).powi(2) / sum_a2;
        ideal = (ideal * power + line_ideal * w) / (power + w);
        if let Some(out) = &mut result {
            let alpha = w / (w + power);
            for (a, b) in out.psf_per_m2.iter_mut().zip(image.psf_per_m2) {
                *a += alpha * (b - *a);
            }
            for (a, b) in out
                .otf
                .iter_mut()
                .flatten()
                .zip(image.otf.into_iter().flatten())
            {
                *a += alpha * (b - *a);
            }
            out.phase_alias_risk |= image.phase_alias_risk;
        } else {
            result = Some(image)
        }
        power += w;
    }
    poll(cancel)?;
    let image = result.unwrap();
    let peak = image.psf_per_m2.iter().copied().fold(0_f64, f64::max);
    let (wavefront, rms_waves, pv_waves) = selected.unwrap();
    let strehl = peak / ideal;
    if !strehl.is_finite() || !(0.0..=1.00000001).contains(&strehl) {
        return Err("Unresolved normalized peak".into());
    }
    Ok(Report {
        reference_mm,
        outside_near_focus,
        wavefront,
        rms_waves,
        pv_waves,
        strehl,
        transmission: power / input,
        image,
    })
}
