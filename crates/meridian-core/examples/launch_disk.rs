//! Uniform illumination in the launch plane of the worked singlet.
use meridian_core::{Ray, System, singlet, wavefront::Reference};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let system = System::new(singlet().to_vec())?;
    let mut csv = io::BufWriter::new(io::stdout().lock());
    writeln!(
        csv,
        "slope,shift_mm,panels,azimuths,piston,tilt_x,tilt_y,defocus,rms,without_piston,without_tilts,residual"
    )?;
    for (slope, shift_mm) in [(0., 0.), (0.05, 0.), (-0.05, 0.), (0., 0.1)] {
        let launch = Ray {
            id: 0,
            position: [-slope * 1e-3, 0., -1e-3],
            direction: [slope, 0., 1.],
        };
        let focus = 2.9 / 59. + shift_mm * 1e-3;
        let reference = Reference::new(&system, launch, 0.001, focus, 587.5618e-9)?;
        for (panels, azimuths) in [(8, 8), (16, 12), (32, 16), (64, 24), (128, 32)] {
            let m = reference.project_launch_disk(0.005, panels, azimuths)?;
            writeln!(
                csv,
                "{slope},{shift_mm},{panels},{azimuths},{},{},{},{},{},{},{},{}",
                m.piston,
                m.tilt_x,
                m.tilt_y,
                m.defocus,
                m.rms,
                m.without_piston,
                m.without_tilts,
                m.residual
            )?;
        }
    }
    csv.flush()?;
    Ok(())
}
