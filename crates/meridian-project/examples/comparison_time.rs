//! Warm comparison wall time, excluding file I/O and export. See docs/imaging.md.
use meridian_project::Design;
use std::{env, error::Error, fs, sync::atomic::AtomicBool, time::Instant};

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let [_, path, rings]: [String; 3] = env::args()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "Expected an imaging project path and a positive ring count")?;
    let source = fs::read_to_string(path)?;
    let mut p = Design::load(&source, 1)?.prescription().clone();
    p.analysis.rings = rings.parse()?;
    let d = Design::compile(p, 1)?;
    let cancel = AtomicBool::new(false);
    let warm = d.compare(&cancel)?.rms_radius_m;
    let start = Instant::now();
    let result = d.compare(&cancel)?;
    let ms = start.elapsed().as_secs_f64() * 1000.;
    let bits = result
        .rms_radius_m
        .ok_or("No resolved field RMS")?
        .to_bits();
    if warm.map(f64::to_bits) != Some(bits) {
        return Err("Weighted RMS changed across identical runs".into());
    }
    println!("elapsed_ms,weighted_rms_m_f64_bits\n{ms:.6},{bits:016x}");
    Ok(())
}
