//! W31–W32. All lines share image axes. Only the pupil pitch varies with color.
use super::{CASES, Result, radial::Profile, reference};
use meridian_core::diffraction::{Grid, Image, Line, Sample, monochromatic, polychromatic};
use meridian_project::Design;
use std::f64::consts::PI;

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

pub(super) fn run(cutoffs: bool) -> Result<()> {
    println!(
        "design,line,lag,pitch_um,frequency_per_mm,power_ratio,energy,center_per_um2,otf_re,otf_im,phase_alias_risk"
    );
    for (name, json) in CASES {
        let design = Design::load(json, 1)?;
        for lag in [8, 32, 64, 128, 256] {
            let fields = fields(&design, 4096, lag)?;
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
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use meridian_core::diffraction::Error;

    #[test]
    fn refine_annuli_at_fixed_cartesian_pitch() -> Result<()> {
        for (_, json) in CASES {
            let design = Design::load(json, 1)?;
            let lag = 64;
            let coarse = fields(&design, 2048, lag)?;
            let fine = fields(&design, 4096, lag)?;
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
