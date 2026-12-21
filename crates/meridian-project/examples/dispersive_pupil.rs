//! W30. Sample the on-axis field in the two saved dispersive designs.
//! At each detector gap all wavelengths share the image plane. Exit planes vary.
use meridian_core::{
    Ray, System,
    wavefront::{ExitPupil, PupilPoint, Reference},
};
use meridian_project::Design;
use std::{error::Error, f64::consts::PI};

#[path = "dispersive_pupil/contrast.rs"]
mod contrast;
#[path = "../../meridian-core/examples/singlet_contrast/radial.rs"]
mod radial;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const ACHROMAT: (&str, &str) = ("achromat", include_str!("../../../examples/achromat.json"));
const CASES: [(&str, &str); 2] = [
    ("crown", include_str!("../../../examples/crown.json")),
    ACHROMAT,
];

fn reference<'a>(design: &Design, lens: &'a System, wavelength_m: f64) -> Result<Reference<'a>> {
    if !design
        .imaging()
        .is_some_and(|i| i.fields.iter().any(|f| f.angle_deg == 0.))
    {
        return Err("expected the saved on-axis field".into());
    }
    let chief = Ray {
        id: 0,
        position: [0., 0., design.launch_z_m()],
        direction: [0., 0., 1.],
    };
    Ok(Reference::new(
        lens,
        chief,
        0.001,
        design.gap_m(),
        wavelength_m,
    )?)
}

fn pupil<'a>(design: &Design, lens: &'a System, wavelength_m: f64) -> Result<ExitPupil<'a>> {
    Ok(reference(design, lens, wavelength_m)?.exit_pupil(design.stop())?)
}

fn point(pupil: &ExitPupil<'_>, r: f64) -> Result<PupilPoint> {
    let sample = pupil.sample(1, [r, 0.])?;
    sample
        .point
        .ok_or_else(|| format!("lost ray at x = {r} m: {:?}", sample.trace.ray.outcome).into())
}

// Unit irradiance through the launch plane and lossless meridional rays.
// Each equal-area annulus carries the same power, including at a tilted surface.
fn integrate(pupil: &ExitPupil<'_>, radius_m: f64, rings: usize) -> Result<(f64, f64)> {
    if rings == 0 {
        return Err("empty radial rule".into());
    }
    let weight = PI * (radius_m * 1e3).powi(2) / rings as f64;
    let (mut power, mut moment, mut last) = (0., 0., 0.);
    for i in 0..rings {
        let radius = radius_m * ((i as f64 + 0.5) / rings as f64).sqrt();
        let hit = point(pupil, radius)?;
        if hit.position_m[0] <= last || hit.position_m[1] != 0. {
            return Err(format!("unresolved annulus {i}").into());
        }
        last = hit.position_m[0];
        moment += weight * hit.phase.waves;
        power += weight;
    }
    if point(pupil, radius_m)?.position_m[0] <= last {
        return Err("expected a mapped rim beyond the last annulus".into());
    }
    Ok((power, moment / power))
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    if let Some(arg) = args.next() {
        if args.next().is_none() {
            if arg == "--focus" {
                return contrast::focus();
            }
            if arg == "--contrast" || arg == "--cutoffs" {
                return contrast::run(arg == "--cutoffs");
            }
        }
        return Err("usage: dispersive_pupil [--contrast | --cutoffs | --focus]".into());
    }
    println!(
        "design,line_nm,rings,z_mm,paraxial_radius_mm,rim_x_mm,rim_opd_nm,rim_waves,power_uw,mean_waves"
    );
    for (name, json) in CASES {
        let design = Design::load(json, 1)?;
        let radius = design.beam_diameter_m() / 2.;
        for (line, wavelength) in design.wavelengths().iter().enumerate() {
            let exit = pupil(&design, design.system_at(line), wavelength.value)?;
            let geometry = exit.geometry();
            let rim = point(&exit, radius)?;
            for rings in [8, 16, 32, 64] {
                let (power, mean) = integrate(&exit, radius, rings)?;
                println!(
                    "{name},{:.4},{rings},{},{},{},{},{},{power},{mean}",
                    wavelength.value * 1e9,
                    geometry.z_m * 1e3,
                    geometry.radius_m * 1e3,
                    rim.position_m[0] * 1e3,
                    rim.phase.opd_m * 1e9,
                    rim.phase.waves
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use meridian_core::{Failure, Outcome};

    #[test]
    fn the_mapped_rim_is_not_a_second_physical_stop() -> Result<()> {
        for (name, json) in CASES {
            let design = Design::load(json, 1)?;
            for (line, wavelength) in design.wavelengths().iter().enumerate() {
                let exit = pupil(&design, design.system_at(line), wavelength.value)?;
                let rim = point(&exit, 0.005)?;
                let opposite = point(&exit, -0.005)?;
                assert!((rim.position_m[0] + opposite.position_m[0]).abs() < 1e-14);
                assert!((rim.phase.waves - opposite.phase.waves).abs() < 1e-9);
                assert_eq!(point(&exit, 0.)?.phase.opd_m, 0.);
                let overhang = rim.position_m[0] - exit.geometry().radius_m;
                if name == "achromat" {
                    assert!((12e-6..13e-6).contains(&overhang));
                } else {
                    assert!((-1.5e-6..-1e-6).contains(&overhang));
                }
                let stopped = exit.sample(2, [0.00501, 0.])?;
                assert!(matches!(
                    stopped.trace.ray.outcome,
                    Outcome::Failed {
                        surface: 0,
                        reason: Failure::Clipped
                    }
                ));
                assert!(stopped.point.is_none());
                assert!(
                    integrate(&exit, 0.006, 32)
                        .unwrap_err()
                        .to_string()
                        .contains("Clipped")
                );
            }
        }
        Ok(())
    }

    #[test]
    fn freezing_the_d_line_changes_the_phase_sign() -> Result<()> {
        for (name, json) in CASES {
            let design = Design::load(json, 1)?;
            assert_eq!(design.imaging().unwrap().reference_line, 1);
            let lambda = design.wavelengths()[0].value;
            let blue = pupil(&design, design.system_at(0), lambda)?;
            let frozen = pupil(&design, design.system(), lambda)?;
            assert!((blue.geometry().z_m - frozen.geometry().z_m).abs() > 9e-6);
            let f = point(&blue, 0.005)?.phase.waves;
            let wrong = point(&frozen, 0.005)?.phase.waves;
            let d = pupil(&design, design.system_at(1), design.wavelengths()[1].value)?;
            assert!((wrong - point(&d, 0.005)?.phase.opd_m / lambda).abs() < 1e-10);
            assert!(f * wrong < 0., "{name}: F {f}, frozen {wrong}");
        }
        Ok(())
    }
}
