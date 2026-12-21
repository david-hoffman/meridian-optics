//! I40. An isotropic 1 W/sr point seen through a spherical entrance.
use meridian_core::{System, first_order, singlet, spot};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lens = System::new(singlet().into())?;
    let rear = lens.surfaces()[1].vertex_z;
    let distance = 0.100;
    let gap = first_order::conjugate(&lens, distance)?.image_gap_m;
    let mut csv = io::BufWriter::new(io::stdout().lock());
    writeln!(
        csv,
        "object_y_mm,rings,angles,power_w,y_mm,rms_mm,best_gap_mm,best_rms_mm,best_y_mm,equal_area_gap_mm"
    )?;
    for h in [0., 5., -5.] {
        let object = [0., h * 1e-3, -distance];
        for (rings, angles) in [(8, 8), (16, 16), (32, 32), (64, 64), (128, 128), (256, 256)] {
            let pupil = spot::point_source(&lens, object, 0.005, rings, angles)?;
            let rays = lens.trace(&pupil.rays);
            let report = spot::analyze(&rays, &pupil.weights, rear, gap)?;
            if report.transmitted != rings * angles || report.valid_flux != report.total_flux {
                return Err("expected an unobstructed entrance disk and clear rear surface".into());
            }
            let current = report.current.ok_or("no finite spot")?;
            let best = report.best.ok_or("no minimum beyond the last surface")?;
            // Keep all the same rays but replace the physical weights.
            let uniform = spot::analyze(&rays, &vec![1.; rays.len()], rear, gap)?;
            let equal = uniform.best.ok_or("no projected-area minimum")?;
            writeln!(
                csv,
                "{h},{rings},{angles},{},{},{},{},{},{},{}",
                report.total_flux,
                current.centroid_m[1] * 1e3,
                current.rms_radius_m * 1e3,
                best.gap_m * 1e3,
                best.rms_radius_m * 1e3,
                best.centroid_m[1] * 1e3,
                equal.gap_m * 1e3
            )?;
        }
    }
    csv.flush()?;
    Ok(())
}
