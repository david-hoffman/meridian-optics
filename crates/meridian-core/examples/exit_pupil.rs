//! W20. Compare two physical observation planes at one paraxial pupil.
use meridian_core::{Ray, System, singlet, wavefront::Reference};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lens = System::new(singlet().to_vec())?;
    let mut csv = io::BufWriter::new(io::stdout().lock());
    writeln!(
        csv,
        "slope,shift_mm,plane_mm,u_mm,v_mm,z_m,radius_m,x_m,y_m,opd_m,waves,radians"
    )?;
    for slope in [-0.05, 0., 0.05] {
        let chief = Ray {
            id: 0,
            position: [-slope * 1e-3, 0., -1e-3],
            direction: [slope, 0., 1.],
        };
        for shift_mm in [-0.1, 0., 0.1] {
            let focus = 2.9 / 59. + shift_mm * 1e-3;
            for plane_mm in [6., 10.] {
                let gap = (plane_mm - 5.) * 1e-3;
                let pupil = Reference::new(&lens, chief, gap, focus, 587.5618e-9)?.exit_pupil(0)?;
                let radius = pupil.geometry().radius_m;
                let mut id = 0;
                for u in -5..=5 {
                    for v in -5..=5 {
                        if u * u + v * v > 25 {
                            continue;
                        }
                        id += 1;
                        let xy = [(f64::from(u) - slope) * 1e-3, f64::from(v) * 1e-3];
                        let sample = pupil.sample(id, xy)?;
                        let Some(point) = sample.point else {
                            return Err(
                                format!("ray {id} failed: {:?}", sample.trace.ray.outcome).into()
                            );
                        };
                        let [x, y, z] = point.position_m;
                        let phase = point.phase;
                        writeln!(
                            csv,
                            "{slope},{shift_mm},{plane_mm},{u},{v},{z},{radius},{x},{y},{},{},{}",
                            phase.opd_m, phase.waves, phase.radians
                        )?;
                    }
                }
            }
        }
    }
    csv.flush()?;
    Ok(())
}
