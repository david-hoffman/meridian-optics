//! W25–W26. Radial flux transfer for the on-axis, lossless example singlet only.
//! See docs/singlet-contrast.md for the scalar approximation and its limits.
use meridian_core::{
    LAUNCH_Z, Ray, System,
    diffraction::{Image, Line, monochromatic, polychromatic},
    singlet,
    wavefront::Reference,
};
use std::{error::Error, f64::consts::PI};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const WAVELENGTH: f64 = 587.5618e-9;
const RADIUS: f64 = 0.005;
const GAPS: [f64; 3] = [2.9 / 59., 48.62540776710226e-3, 48.75e-3];

#[path = "singlet_contrast/radial.rs"]
mod radial;
use radial::Profile;

impl Profile {
    fn trace(lens: &System, gap: f64, rings: usize) -> Result<Self> {
        let chief = Ray {
            id: 0,
            position: [0., 0., LAUNCH_Z],
            direction: [0., 0., 1.],
        };
        let reference = Reference::new(lens, chief, 0.001, gap, WAVELENGTH)?;
        Self::from_reference(&reference, 0, RADIUS, rings)
    }

    fn measure(&self, lag: usize) -> Result<Metrics> {
        let (grid, samples) = self.pupil(lag, WAVELENGTH)?;
        let d = grid.pupil_pitch_m;
        let m = grid.padded_side;
        let power = samples.iter().map(|s| s.amplitude.powi(2)).sum::<f64>() * d * d;
        let clear_field = samples.iter().map(|s| s.amplitude).sum::<f64>() * d * d;
        let clear_peak = (clear_field / (WAVELENGTH * self.distance_m)).powi(2) / power;
        let image = monochromatic(grid, &samples)?;
        let center = (m / 2) * (m + 1);
        let density = image.psf_per_m2[center];
        Ok(Metrics {
            power_ratio: power / (PI * self.incident_step * (self.nodes.len() - 1) as f64),
            center_per_um2: density * 1e-12,
            relative_center: density / clear_peak,
            transfer: image.otf[center + lag],
            alias: image.phase_alias_risk,
        })
    }
}

struct Metrics {
    power_ratio: f64,
    center_per_um2: f64,
    relative_center: f64,
    transfer: [f64; 2],
    alias: bool,
}

// W26. Equal-width midpoint bins over 500–730 nm. The common bin
// width cancels when polychromatic normalizes the detected energies.
fn band(profile: &Profile, count: usize, lag: usize) -> Result<Image> {
    let mut pupils = Vec::with_capacity(count);
    for i in 0..count {
        let t = (i as f64 + 0.5) / count as f64;
        // Only the constant-index W26 example can reuse physical OPD.
        let (grid, mut samples) = profile.pupil(lag, (500. + 230. * t) * 1e-9)?;
        for sample in &mut samples {
            sample.waves *= WAVELENGTH / grid.vacuum_m;
        }
        pupils.push((grid, samples, 1. + 2. * t));
    }
    let lines: Vec<_> = pupils
        .iter()
        .map(|(grid, samples, weight)| Line {
            grid: *grid,
            samples,
            weight: *weight,
        })
        .collect();
    Ok(polychromatic(&lines)?)
}

fn print_band(lens: &System) -> Result<()> {
    let profile = Profile::trace(lens, GAPS[2], 4096)?;
    println!("lines,lag,center_per_um2,otf_re_100_per_mm,otf_im_100_per_mm,phase_alias_risk");
    for (count, lag) in [
        (1, 128),
        (2, 64),
        (2, 128),
        (2, 256),
        (4, 128),
        (8, 128),
        (16, 128),
        (32, 128),
    ] {
        let image = band(&profile, count, lag)?;
        let center = (image.side / 2) * (image.side + 1);
        let [re, im] = image.otf[center + lag];
        println!(
            "{count},{lag},{},{re},{im},{}",
            image.psf_per_m2[center] * 1e-12,
            image.phase_alias_risk
        );
    }
    Ok(())
}

fn main() -> Result<()> {
    let lens = System::new(singlet().to_vec())?;
    let mut args = std::env::args_os().skip(1);
    if let Some(arg) = args.next() {
        if arg == "--band" && args.next().is_none() {
            return print_band(&lens);
        }
        return Err("usage: singlet_contrast [--band]".into());
    }
    println!(
        "gap_mm,lag,power_ratio,center_per_um2,relative_center,otf_re_100_per_mm,otf_im_100_per_mm,phase_alias_risk"
    );
    for gap in GAPS {
        let profile = Profile::trace(&lens, gap, 4096)?;
        for lag in [8, 32, 64, 128, 256] {
            let result = profile.measure(lag)?;
            let [re, im] = result.transfer;
            println!(
                "{},{lag},{},{},{},{re},{im},{}",
                gap * 1e3,
                result.power_ratio,
                result.center_per_um2,
                result.relative_center,
                result.alias
            );
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "singlet_contrast/pupil_fold.rs"]
mod pupil_fold;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_illuminated_rim_and_flux_follow_the_rays() -> Result<()> {
        let lens = System::new(singlet().to_vec())?;
        let profile = Profile::trace(&lens, GAPS[0], 4096)?;
        let rim = profile.nodes.last().unwrap().radius_squared;
        assert!((rim.sqrt() - 0.0051695060278929).abs() < 1e-14);
        assert!((profile.sample(0.).amplitude - 29. / 30.).abs() < 1e-6);
        assert!((profile.sample(rim).amplitude - 0.9678068773794253).abs() < 1e-6);
        assert!((profile.sample(rim).waves + 3.237636073773794).abs() < 1e-8);
        assert_eq!(profile.sample(rim.next_up()).amplitude, 0.);
        // Check radial interpolation separately from Cartesian sampling.
        for gap in GAPS {
            let medium = Profile::trace(&lens, gap, 2048)?.measure(64)?;
            let fine = Profile::trace(&lens, gap, 4096)?.measure(64)?;
            assert!((medium.relative_center - fine.relative_center).abs() < 1e-6);
            assert!((medium.transfer[0] - fine.transfer[0]).abs() < 1e-6);
        }
        Ok(())
    }

    #[test]
    fn reject_loss_and_non_increasing_pupil_radii() -> Result<()> {
        let mut surfaces = singlet();
        surfaces[0].semi_diameter = 0.004;
        let lens = System::new(surfaces.to_vec())?;
        let result = Profile::trace(&lens, GAPS[0], 32);
        assert!(matches!(result,Err(e) if e.to_string().contains("Clipped")));
        let lens = System::new(singlet().to_vec())?;
        let mut profile = Profile::trace(&lens, GAPS[0], 32)?;
        for factor in [1., 0.9, f64::NAN, f64::INFINITY] {
            profile.nodes[3].radius_squared = factor * profile.nodes[2].radius_squared;
            assert!(profile.validate().is_err());
        }
        Ok(())
    }
}
