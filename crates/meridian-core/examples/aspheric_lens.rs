//! W01. Trace a two-asphere lens and export detector coordinates and OPL.
use meridian_core::{Ray, Surface, conic};
use std::io::{self, Write};
use std::sync::atomic::AtomicBool;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Both W04 polynomial profiles in one 4 mm thick singlet in air.
    // All inputs are SI, including A4 (m⁻³) and A6 (m⁻⁵).
    let front = conic::Surface {
        base: Surface {
            vertex_z: 0.,
            radius: Some(0.020),
            semi_diameter: 0.006,
            n_after: 1.5,
        },
        k: -1.,
        even: [1e5, -8e8],
    };
    let rear = conic::Surface {
        base: Surface {
            vertex_z: 0.004,
            radius: Some(-0.030),
            semi_diameter: 0.006,
            n_after: 1.,
        },
        k: 0.5,
        even: [3e3, -1e7],
    };
    let lens = conic::System::new(vec![front, rear], -0.003, 0.026)?;
    let rays = [
        Ray {
            id: 1,
            position: [0., 0., -0.003],
            direction: [0., 0., 1.],
        },
        Ray {
            id: 2,
            position: [0.003, 0.004, -0.003],
            direction: [0., 0., 1.],
        },
        Ray {
            id: 3,
            position: [0.003, 0.004, -0.003],
            direction: [0.05, -0.03, 1.],
        },
    ];
    let traces = lens.trace_batch(&rays, &AtomicBool::new(false))?;
    let mut csv = io::BufWriter::new(io::stdout().lock());
    writeln!(
        csv,
        "id,x_mm,y_mm,dx,dy,dz,detector_x_mm,detector_y_mm,opl_mm"
    )?;
    for (ray, trace) in rays.into_iter().zip(traces) {
        let hit = trace
            .detector
            .map_err(|stop| format!("ray {}: {stop:?}", trace.id))?;
        let [dx, dy, dz] = ray.direction;
        writeln!(
            csv,
            "{},{},{},{dx},{dy},{dz},{},{},{}",
            trace.id,
            ray.position[0] * 1e3,
            ray.position[1] * 1e3,
            hit.position_m[0] * 1e3,
            hit.position_m[1] * 1e3,
            hit.optical_path_m * 1e3,
        )?;
    }
    Ok(csv.flush()?)
}
