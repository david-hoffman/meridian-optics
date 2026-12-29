//! Project commands and a reference singlet demonstration. Internal lengths are metres.
mod project;
use meridian_core::{Outcome, System, first_order, singlet, trace};
use std::{env, process::ExitCode};

const RINGS: usize = 128;
const PUPIL_RADIUS: f64 = 0.005;
const HELP: &str = "meridian analyze DESIGN.json --out NEW_DIRECTORY
    Trace a validated design and save a reproducible CPU bundle.
meridian trace-batch DESIGN.json
    Read one ordered SI ray batch from JSON on stdin and write the results as JSON.
meridian migrate DESIGN.json --out NEW_DIRECTORY
    Back up the original 1.0 bytes and create a verified 1.1 study in a fresh directory.
meridian optimize DESIGN.json PLAN.json [--tolerance ERRORS.json] [--out NEW_DIRECTORY]
    Optimize a copy and optionally estimate yield. Write JSON or a new offline study.
meridian tolerance DESIGN.json ERRORS.json
    Write a seeded fixed and refocused yield comparison for the given design as JSON.
meridian quality DESIGN.json [--lag 8|32|64|128|256] [--gap-mm MM] [--report NEW.html]
    Axial diffraction JSON at one detector, or compare saved and trial detectors offline.
    The report uses common RMS focus unless a trial gap is given. Default lag is 64.
meridian focus DESIGN.json --criterion rms|paraxial [--out NEW.json]
    Preview one detector gap. Only --out creates a new prescription.
meridian point-source DESIGN.json --distance-mm D --height-mm Y --radius-mm R
    Preview a finite object and first-face disk on a single-line 1.0 lens.
meridian study-copy DESIGN.json --out NEW.json
    Check a one-wavelength 1.0 lens with a first-surface stop and write a new 1.1 study.
meridian validate DESIGN.json
    Write the validated prescription to standard output as JSON.
meridian [--gap-mm NUMBER | --samples]\n\
    Project a 10 mm collimated beam through the reference singlet.\n\
    Gap is measured from the rear vertex in mm (0 to 100, default paraxial focus).\n\
    --samples emits CSV for the offline design study, with a final marginal ray.";

struct Sample {
    height: f64,
    exit_y: f64,
    exit_z: f64,
    slope: f64,
}

impl Sample {
    fn intercept(&self, gap: f64) -> f64 {
        self.exit_y + (gap - self.exit_z) * self.slope
    }
}

fn sample() -> Result<Vec<Sample>, String> {
    let lens = singlet();
    // Equal-area annulus midpoints in squared radius. The edge is diagnostic only.
    let input: Vec<_> = (0..RINGS)
        .map(|i| [0.0, PUPIL_RADIUS * ((i as f64 + 0.5) / RINGS as f64).sqrt()])
        .chain([[0.0, PUPIL_RADIUS]])
        .collect();
    let rays = trace(&lens, &input).map_err(|e| e.to_string())?;
    input
        .iter()
        .zip(rays)
        .map(|(xy, ray)| match ray {
            Outcome::Transmitted {
                position,
                direction,
            } if direction[2] > 0.0 => Ok(Sample {
                height: xy[1],
                exit_y: position[1],
                exit_z: position[2] - lens[1].vertex_z,
                slope: direction[1] / direction[2],
            }),
            _ => Err(format!("Unexpected outcome at y={} m: {ray:?}", xy[1])),
        })
        .collect()
}

fn paraxial() -> (f64, f64) {
    let lens = System::new(singlet().to_vec()).expect("valid reference singlet");
    let f = first_order::analyze(&lens, 2.0 * PUPIL_RADIUS)
        .expect("finite singlet matrix")
        .focal
        .expect("powered singlet");
    (f.efl_m, f.bfl_m)
}

fn rms(rays: &[Sample], gap: f64) -> f64 {
    (rays.iter().map(|r| r.intercept(gap).powi(2)).sum::<f64>() / rays.len() as f64).sqrt()
}

fn best_gap(rays: &[Sample]) -> f64 {
    // Minimize the sum of squared distances to the axis for a symmetric pupil.
    -rays.iter().map(|r| r.intercept(0.0) * r.slope).sum::<f64>()
        / rays.iter().map(|r| r.slope.powi(2)).sum::<f64>()
}

fn run() -> Result<(), String> {
    let args = env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().map_err(|_| "Expected UTF-8 arguments"))
        .collect::<Result<Vec<_>, _>>()?;
    match args.as_slice() {
        [command, file] if command == "trace-batch" => return project::batch::trace(file),
        [command, file, flag, dir] if command == "migrate" && flag == "--out" => {
            return project::migrate::migrate(file, dir);
        }
        [command, file, plan, options @ ..] if command == "optimize" => {
            return project::design_tools::optimize(file, plan, options);
        }
        [command, file, errors] if command == "tolerance" => {
            return project::design_tools::tolerance(file, errors);
        }
        [command, file, options @ ..] if command == "quality" => {
            return project::quality(file, options);
        }
        [command, file, options @ ..] if command == "point-source" => {
            return project::point_source(file, options);
        }
        [command, file, flag, dir] if command == "analyze" && flag == "--out" => {
            return project::analyze(file, dir);
        }
        [command, file, flag, out] if command == "study-copy" && flag == "--out" => {
            return project::study_copy(file, out);
        }
        [command, file, flag, criterion] if command == "focus" && flag == "--criterion" => {
            return project::focus(file, criterion, None);
        }
        [command, file, flag, criterion, save, path]
            if command == "focus" && flag == "--criterion" && save == "--out" =>
        {
            return project::focus(file, criterion, Some(path));
        }
        [command, file] if command == "validate" => return project::validate(file),
        _ => {}
    }
    let (efl, bfl) = paraxial();
    let gap = match args.as_slice() {
        [] => bfl,
        [flag] if flag == "--samples" => {
            println!("input_y_m,exit_y_m,exit_z_from_rear_m,slope");
            for r in sample()? {
                println!(
                    "{:.15e},{:.15e},{:.15e},{:.15e}",
                    r.height, r.exit_y, r.exit_z, r.slope
                );
            }
            return Ok(());
        }
        [flag] if flag == "-h" || flag == "--help" => {
            println!("{HELP}");
            return Ok(());
        }
        [flag, value] if flag == "--gap-mm" => {
            value
                .parse::<f64>()
                .ok()
                .filter(|n| (0.0..=100.0).contains(n))
                .ok_or_else(|| "Expected a finite image gap in [0, 100] mm".to_owned())?
                / 1000.0
        }
        _ => return Err(HELP.into()),
    };

    let all = sample()?;
    let rings = &all[..RINGS];
    let best = best_gap(rings);
    println!("Reference singlet | CPU f64 | {RINGS} equal-area rings");
    println!("Effective focal length     {:10.6} mm", efl * 1e3);
    println!("Paraxial back focal length {:10.6} mm", bfl * 1e3);
    println!("Image gap                  {:10.6} mm", gap * 1e3);
    println!(
        "Geometric RMS radius       {:10.6} µm",
        rms(rings, gap) * 1e6
    );
    println!(
        "Marginal ray height        {:10.6} µm",
        all[RINGS].intercept(gap) * 1e6
    );
    println!("Minimum RMS at             {:10.6} mm", best * 1e3);
    println!(
        "Minimum RMS radius         {:10.6} µm",
        rms(rings, best) * 1e6
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paraxial_and_finite_aperture_foci_differ() {
        let (efl, bfl) = paraxial();
        assert!((efl - 3.0 / 59.0).abs() < 1e-12);
        assert!((bfl - 2.9 / 59.0).abs() < 1e-12);
        let samples = sample().unwrap();
        let rays = &samples[..RINGS];
        assert!((samples[RINGS].intercept(bfl) + 78.97467778146e-6).abs() < 1e-12);
        // Compare finite quadrature to a high-density independent calculation.
        assert!((rms(rays, bfl) - 39.2634e-6).abs() < 2e-9);
        let best = best_gap(rays);
        assert!((best - 0.0486254).abs() < 2e-8);
        assert!((rms(rays, best) - 13.1084e-6).abs() < 2e-9);
    }
}
