//! W31–W33. All lines share image axes. Only the pupil pitch varies with color.
use super::{ACHROMAT, CASES, Result, radial::Profile, reference};
use meridian_core::diffraction::{Grid, Image, Line, Sample, monochromatic, polychromatic};
use meridian_project::{Design, focus::FocusCriterion, worker::ImagingSnapshot};
use std::{
    f64::consts::PI,
    sync::{Arc, atomic::AtomicBool},
};

struct Field {
    grid: Grid,
    samples: Vec<Sample>,
    weight: f64,
    power_ratio: f64,
}

fn fields(design: &Design, rings: usize, lag: usize) -> Result<Vec<Field>> {
    let radius = design.beam_diameter_m() / 2.;
    let mut fields = Vec::new();
    for (i, line) in design.wavelengths().iter().enumerate() {
        let plane = reference(design, design.system_at(i), line.value)?;
        let profile = Profile::from_reference(&plane, design.stop(), radius, rings)?;
        let (grid, samples) = profile.pupil(lag, line.value)?;
        let power =
            samples.iter().map(|s| s.amplitude.powi(2)).sum::<f64>() * grid.pupil_pitch_m.powi(2);
        let power_ratio = power / (PI * radius.powi(2));
        if !power_ratio.is_normal() || power_ratio <= 0. {
            return Err(format!("unresolved power at line {i}").into());
        }
        fields.push(Field {
            grid,
            samples,
            weight: line.weight,
            power_ratio,
        });
    }
    Ok(fields)
}

fn combine(fields: &[Field]) -> Result<Image> {
    let lines: Vec<_> = fields
        .iter()
        .map(|field| Line {
            grid: field.grid,
            samples: &field.samples,
            weight: field.weight,
        })
        .collect();
    Ok(polychromatic(&lines)?)
}

// The W31 grid parameter L is the lag at 100 cycles/mm. L is divisible
// by eight even on the coarsest grid. All four offsets are exact bins.
fn bins(lag: usize) -> [usize; 4] {
    [8, 13, 15, 17].map(|n| n * lag / 8)
}

fn report(name: &str, line: &str, lag: usize, power: f64, image: &Image, cutoffs: bool) {
    let center = (image.side / 2) * (image.side + 1);
    let energy = image.psf_per_m2.iter().sum::<f64>() * image.pitch_m.powi(2);
    for bin in bins(lag) {
        let [re, im] = image.otf[center + bin];
        println!(
            "{name},{line},{lag},{},{},{power},{energy},{},{re},{im},{}",
            image.pitch_m * 1e6,
            image.frequency_step_per_m * bin as f64 * 1e-3,
            image.psf_per_m2[center] * 1e-12,
            image.phase_alias_risk
        );
        if !cutoffs {
            break;
        }
    }
}

const HEADER: &str = "design,line,lag,pitch_um,frequency_per_mm,power_ratio,energy,center_per_um2,otf_re,otf_im,phase_alias_risk";

fn grid_series(name: &str, design: &Design, cutoffs: bool) -> Result<()> {
    for lag in [8, 32, 64, 128, 256] {
        let fields = fields(design, 4096, lag)?;
        let labels = ["F", "d", "C"];
        if fields.len() != labels.len() {
            return Err("expected three saved spectral lines".into());
        }
        let (mut power, mut weight) = (0., 0.);
        for (label, field) in labels.into_iter().zip(&fields) {
            let image = monochromatic(field.grid, &field.samples)?;
            report(name, label, lag, field.power_ratio, &image, cutoffs);
            power += field.power_ratio * field.weight;
            weight += field.weight;
        }
        report(
            name,
            "mix",
            lag,
            power / weight,
            &combine(&fields)?,
            cutoffs,
        );
    }
    Ok(())
}

pub(super) fn run(cutoffs: bool) -> Result<()> {
    println!("{HEADER}");
    for (name, json) in CASES {
        grid_series(name, &Design::load(json, 1)?, cutoffs)?;
    }
    Ok(())
}

// W33. Solve with the full saved field and spectrum, then form a fresh
// optical path and diffraction grid per wavelength at each detector.
fn focus_planes() -> Result<[ImagingSnapshot; 2]> {
    let cancel = AtomicBool::new(false);
    let saved = ImagingSnapshot::compute(Arc::new(Design::load(ACHROMAT.1, 1)?), &cancel)?;
    let gap = saved.focus_gap_m(FocusCriterion::Rms)?;
    let trial = saved.design().trial_detector(gap, 2)?;
    let focused = ImagingSnapshot::compute(Arc::new(trial), &cancel)?;
    Ok([saved, focused])
}

pub(super) fn focus() -> Result<()> {
    println!("plane,gap_mm,axis_rms_um,weighted_rms_um,{HEADER}");
    for (plane, snapshot) in ["saved", "weighted"].into_iter().zip(focus_planes()?) {
        let design = snapshot.design();
        let axis = design
            .imaging()
            .and_then(|i| i.fields.iter().position(|f| f.angle_deg == 0.))
            .ok_or("Missing axial field")?;
        let spot = snapshot.report().fields[axis]
            .combined
            .and_then(|m| m.spot.current)
            .ok_or("Missing axial spot")?;
        let prefix = format!(
            "{plane},{},{},{},{}",
            design.gap_m() * 1e3,
            spot.rms_radius_m * 1e6,
            snapshot.resolved_rms_m()? * 1e6,
            ACHROMAT.0
        );
        grid_series(&prefix, design, false)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{point, pupil};
    use meridian_core::diffraction::Error;

    #[test]
    fn refine_annuli_at_fixed_cartesian_pitch() -> Result<()> {
        let [saved, moved] = focus_planes()?;
        let crown = Design::load(CASES[0].1, 1)?;
        for design in [&crown, saved.design(), moved.design()] {
            let lag = 64;
            let coarse = fields(design, 2048, lag)?;
            let fine = fields(design, 4096, lag)?;
            for (a, b) in coarse.iter().zip(&fine) {
                let x = monochromatic(a.grid, &a.samples)?;
                let y = monochromatic(b.grid, &b.samples)?;
                let k = (x.side / 2) * (x.side + 1);
                assert!((a.power_ratio - b.power_ratio).abs() < 1e-6);
                for bin in bins(lag) {
                    let [re, im] = x.otf[k + bin];
                    let [re2, im2] = y.otf[k + bin];
                    assert!((re - re2).hypot(im - im2) < 1e-6);
                }
                assert!((x.psf_per_m2[k] - y.psf_per_m2[k]).abs() * 1e-12 < 1e-7);
            }
        }
        Ok(())
    }

    #[test]
    fn moving_the_detector_changes_the_reference_sphere_and_pitch() -> Result<()> {
        let [saved, moved] = focus_planes()?;
        let (a, b) = (saved.design(), moved.design());
        assert!(moved.resolved_rms_m()? < saved.resolved_rms_m()?);
        let lag = 32;
        let before = fields(a, 256, lag)?;
        let after = fields(b, 256, lag)?;
        for (i, line) in a.wavelengths().iter().enumerate() {
            let u = pupil(a, a.system_at(i), line.value)?;
            let v = pupil(b, b.system_at(i), line.value)?;
            let r = a.beam_diameter_m() / 2.;
            let x = point(&u, r)?;
            let y = point(&v, r)?;
            assert_eq!(x.position_m, y.position_m);
            let (g, h) = (before[i].grid, after[i].grid);
            assert!((h.distance_m - g.distance_m - (b.gap_m() - a.gap_m())).abs() < 1e-15);
            assert!(
                (h.pupil_pitch_m / g.pupil_pitch_m - h.distance_m / g.distance_m).abs() < 1e-14
            );
            // At a fixed exit radius in air the full OPD change is the
            // difference of the two unsigned spherical corrections.
            let rho = x.position_m[0];
            let sag = |d: f64| rho.powi(2) / (d.hypot(rho) + d);
            let change = sag(h.distance_m) - sag(g.distance_m);
            // Independent 60-digit W30 traces, in nm. Only F shifts
            // by more than one wave. Compare unwrapped phase as well.
            let change_nm = [567.909146879, 567.946996792, 567.939799881][i];
            assert!((change * 1e9 - change_nm).abs() < 1e-6);
            let waves = y.phase.waves - x.phase.waves;
            assert!((waves - change_nm * 1e-9 / line.value).abs() < 3e-9);
            assert!((y.phase.opd_m - x.phase.opd_m - change).abs() < 1e-15);
        }
        Ok(())
    }

    #[test]
    fn equal_pupil_pitch_does_not_register_images() -> Result<()> {
        for (_, json) in CASES {
            let design = Design::load(json, 1)?;
            let mut fields = fields(&design, 64, 8)?;
            combine(&fields)?;
            fields[1].grid.pupil_pitch_m = fields[0].grid.pupil_pitch_m;
            let error = combine(&fields).unwrap_err();
            assert_eq!(error.downcast_ref(), Some(&Error::IncompatibleAxes(1)));
        }
        Ok(())
    }
}
