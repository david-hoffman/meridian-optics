//! One on-axis, rotationally symmetric demonstration. All distances here are metres.
use meridian_core::{Outcome, singlet, trace};
use std::{env, process::ExitCode};

const RINGS: usize = 128;
const PUPIL_RADIUS: f64 = 0.005;
const HELP: &str = "meridian [--gap-mm NUMBER | --samples]\n\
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

// Thick lens in air. The rear focal distance follows from the ABCD matrix.
fn paraxial() -> (f64, f64) {
    let [front, back] = singlet();
    let p1 = (front.n_after - 1.0) / front.radius.unwrap();
    let p2 = (back.n_after - front.n_after) / back.radius.unwrap();
    let a = 1.0 - (back.vertex_z - front.vertex_z) * p1 / front.n_after;
    let efl = 1.0 / (p1 + a * p2);
    (efl, a * efl)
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
    let args: Vec<_> = env::args().skip(1).collect();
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
