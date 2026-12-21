//! W22. Compare one off-axis source at two detectors and a virtual pupil.
use meridian_core::{
    Surface, System,
    field::{Aimer, Field},
    wavefront::Reference,
};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let system = System::new(vec![
        Surface {
            vertex_z: 0.,
            radius: None,
            semi_diameter: 0.005,
            n_after: 1.5,
        },
        Surface {
            vertex_z: 0.006,
            radius: None,
            semi_diameter: 0.010,
            n_after: 1.25,
        },
    ])?;
    let field = Field::Finite {
        object_m: [-0.003, 0., -0.004],
    };
    let aimer = Aimer::new(&system, 0, field)?;
    let chief = aimer.aim([0., 0.], 0)?.ray;
    let mut csv = io::BufWriter::new(io::stdout().lock());
    writeln!(csv, "gap_mm,u_mm,v_mm,z_m,x_m,y_m,opd_m,waves,radians")?;
    for gap_mm in [2., 8.] {
        let reference = Reference::new(&system, chief, gap_mm * 1e-3, 0.010, 500e-9)?;
        let pupil = reference.exit_pupil(0)?;
        let mut id = 0;
        for i in -9..=9 {
            for j in -9..=9 {
                if i * i + j * j > 81 {
                    continue;
                }
                id += 1;
                let [u, v] = [i, j].map(|n| f64::from(n) / 2.);
                let ray = aimer.aim([u * 1e-3, v * 1e-3], id)?.ray;
                let plane = reference.sample_from_point(id, ray.direction)?;
                let image = pupil.sample_from_point(id, ray.direction)?;
                if plane.trace != image.trace {
                    return Err(format!("projection changed the trace for ray {id}").into());
                }
                let hit = plane.trace.detector.ok_or("no detector hit")?;
                let projected = image.point.ok_or("no pupil hit")?;
                for ([x, y, z], phase) in [
                    (hit.position_m, plane.phase.ok_or("no detector phase")?),
                    (projected.position_m, projected.phase),
                ] {
                    writeln!(
                        csv,
                        "{gap_mm},{u},{v},{z},{x},{y},{},{},{}",
                        phase.opd_m, phase.waves, phase.radians
                    )?;
                }
            }
        }
    }
    Ok(csv.flush()?)
}
