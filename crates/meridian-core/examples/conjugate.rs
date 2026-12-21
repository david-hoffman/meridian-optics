//! I39. Compare a 1 mm tall object with its signed paraxial image.
use meridian_core::{
    Outcome, System,
    field::{Aimer, Field},
    first_order::conjugate,
    singlet,
};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lens = System::new(singlet().to_vec())?;
    let first_z = lens.surfaces()[0].vertex_z;
    let last_z = lens.surfaces()[1].vertex_z;
    let mut csv = io::BufWriter::new(io::stdout().lock());
    writeln!(
        csv,
        "object_distance_mm,image_gap_mm,magnification,object_y_mm,ideal_y_mm,stop_y_mm,ray_y_mm"
    )?;
    for distance_mm in [100., 50., 25.] {
        let distance = distance_mm * 1e-3;
        let image = conjugate(&lens, distance)?;
        let field = Field::Finite {
            object_m: [0., 1e-3, first_z - distance],
        };
        let job = Aimer::new(&lens, 0, field)?;
        let gap = image.image_gap_m;
        let m = image.magnification;
        for (id, stop_mm) in [-5., 0., 5.].into_iter().enumerate() {
            let ray = job.aim([0., stop_mm * 1e-3], id as u64)?;
            let Outcome::Transmitted {
                position,
                direction,
            } = ray.outcome
            else {
                return Err(format!("ray {id} failed: {:?}", ray.outcome).into());
            };
            // Continue in the final medium. A negative gap is a virtual
            // image. Never trace backwards through the optical system.
            let dz = gap - (position[2] - last_z);
            let y = (dz / direction[2]).mul_add(direction[1], position[1]);
            writeln!(
                csv,
                "{distance_mm},{},{m},1,{m},{stop_mm},{}",
                gap * 1e3,
                y * 1e3
            )?;
        }
    }
    csv.flush()?;
    Ok(())
}
