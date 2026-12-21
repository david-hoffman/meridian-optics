//! W23. Measure the effect of reversing a linear pupil tilt.
use meridian_core::diffraction::{Grid, Sample, monochromatic};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let n = 128;
    let grid = Grid {
        side: n,
        padded_side: 4 * n,
        pupil_pitch_m: 0.010 / n as f64,
        distance_m: 0.050,
        vacuum_m: 500e-9,
        image_index: 1.25,
    };
    println!(
        "tilt,x_um,y_um,peak_per_um2,energy,otf_re_250_per_mm,otf_im_250_per_mm,phase_alias_risk"
    );
    for tilt in [0., 1., -1.] {
        let coord = |i| (i as f64 + 0.5) / n as f64 - 0.5;
        let mut samples = Vec::with_capacity(n * n);
        for y in (0..n).map(coord) {
            for x in (0..n).map(coord) {
                samples.push(Sample {
                    amplitude: if x * x + y * y <= 0.25 { 1. } else { 0. },
                    waves: tilt * (0.5 * x - 0.25 * y),
                });
            }
        }
        let image = monochromatic(grid, &samples)?;
        let (peak, &density) = image
            .psf_per_m2
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .ok_or("empty PSF")?;
        let center = image.side / 2;
        let offset = |i: usize| (i as f64 - center as f64) * image.pitch_m * 1e6;
        let x = offset(peak % image.side);
        let y = offset(peak / image.side);
        let energy = image
            .psf_per_m2
            .chunks_exact(image.side)
            .map(|row| row.iter().sum::<f64>())
            .sum::<f64>()
            * image.pitch_m.powi(2);
        let lag = (250_000. / image.frequency_step_per_m).round() as usize;
        let [re, im] = image.otf[center * image.side + center + lag];
        println!(
            "{tilt},{x},{y},{},{energy},{re},{im},{}",
            density * 1e-12,
            image.phase_alias_risk
        );
    }
    Ok(())
}
