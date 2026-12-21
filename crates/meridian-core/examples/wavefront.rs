//! Signed phase in air 1 mm past the singlet's rear vertex.
//! Run with cargo run --locked -q -p meridian-core --example wavefront.
use meridian_core::{Ray, System, singlet, wavefront::Reference};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lens = System::new(singlet().to_vec())?;
    let mut csv = io::BufWriter::new(io::stdout().lock());
    writeln!(csv, "slope,shift_mm,u_mm,v_mm,x_m,y_m,opd_m,waves,radians")?;
    for slope in [-0.05, 0., 0.05] {
        // Aim through the center of the first surface from z = −1 mm.
        let chief = Ray {
            id: 0,
            position: [-slope * 1e-3, 0., -1e-3],
            direction: [slope, 0., 1.],
        };
        for shift_mm in [-0.1, 0., 0.1] {
            let gap = 2.9 / 59. + shift_mm * 1e-3;
            let reference = Reference::new(&lens, chief, 0.001, gap, 587.5618e-9)?;
            // Launch offsets in millimetres. These samples have no area weights.
            let mut id = 0;
            for u in -5..=5 {
                for v in -5..=5 {
                    if u * u + v * v > 25 {
                        continue;
                    }
                    id += 1;
                    let xy = [(f64::from(u) - slope) * 1e-3, f64::from(v) * 1e-3];
                    let sample = reference.sample(id, xy)?;
                    let (Some(hit), Some(phase)) = (sample.trace.detector, sample.phase) else {
                        return Err(
                            format!("ray {id} failed: {:?}", sample.trace.ray.outcome).into()
                        );
                    };
                    let [x, y, _] = hit.position_m;
                    writeln!(
                        csv,
                        "{slope},{shift_mm},{u},{v},{x},{y},{},{},{}",
                        phase.opd_m, phase.waves, phase.radians
                    )?;
                }
            }
        }
    }
    csv.flush()?;
    Ok(())
}
