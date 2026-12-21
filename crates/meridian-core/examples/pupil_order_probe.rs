//! W21. Read axial three-surface controls from tools/test_exit_pupil.py.
//! Each row gives focus gap, stop index of refraction and two (z, R, n′)
//! triples. All coordinates and signed radii are in metres.
use meridian_core::{
    Ray, Surface, System,
    wavefront::{Error, Reference},
};
use std::io::{self, BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ray = Ray {
        id: 0,
        position: [0., 0., -1. / 256.],
        direction: [0., 0., 1.],
    };
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let values = line?
            .split_whitespace()
            .map(str::parse::<f64>)
            .collect::<Result<Vec<_>, _>>()?;
        let &[focus, n0, z1, r1, n1, z2, r2, n2] = values.as_slice() else {
            return Err("expected focus, stop index and two z, R, n triples".into());
        };
        let surface = |vertex_z, radius, n_after| Surface {
            vertex_z,
            radius,
            n_after,
            semi_diameter: 1. / 8192.,
        };
        let system = System::new(vec![
            surface(0., None, n0),
            surface(z1, Some(r1), n1),
            surface(z2, Some(r2), n2),
        ])?;
        let plane = Reference::new(&system, ray, 1. / 1024., focus, 500e-9)?;
        match plane.exit_pupil(0) {
            Ok(_) => writeln!(out, "accepted")?,
            Err(Error::InvalidFocus) => writeln!(out, "rejected")?,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(out.flush()?)
}
