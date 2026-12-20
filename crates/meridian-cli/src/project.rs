use meridian_project::{Design, MAX_BYTES};
use std::{fs::File, io::Read, path::Path, sync::atomic::AtomicBool};

fn load(file: &str) -> Result<Design, String> {
    let mut text = String::new();
    File::open(file)
        .and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_string(&mut text))
        .map_err(|e| format!("{file}: {e}"))?;
    Design::load(&text, 1).map_err(|e| format!("{file}: {e}"))
}

pub fn validate(file: &str) -> Result<(), String> {
    print!("{}", load(file)?.to_json());
    Ok(())
}

#[cfg(not(unix))]
pub fn study_copy(_: &str, _: &str) -> Result<(), String> {
    Err("A verified study copy requires Unix project storage.".into())
}

#[cfg(unix)]
pub fn study_copy(file: &str, out: &str) -> Result<(), String> {
    use meridian_project::storage::ProjectFile;
    let (_source, design) =
        ProjectFile::open(file, 1).map_err(|e| format!("Cannot open {file}: {e}"))?;
    let copy = design
        .verified_study_copy(2, &AtomicBool::new(false))
        .map_err(|e| format!("Cannot make study copy of {file}: {e}"))?;
    ProjectFile::create(out, &copy).map_err(|e| format!("Cannot create {out}: {e}"))?;
    println!("Verified study copy written to {out}");
    Ok(())
}

pub fn analyze(file: &str, dir: &str) -> Result<(), String> {
    let project = load(file)?;
    if let Some(imaging) = project.imaging() {
        let report = project
            .export_comparison(Path::new(dir), &AtomicBool::new(false))
            .map_err(|e| format!("Cannot export to {dir}: {e}"))?;
        println!(
            "{} | CPU f64 | {} fields × {} lines | detector z {:.6} mm",
            project.prescription().name,
            imaging.fields.len(),
            project.wavelengths().len(),
            (project.rear_z_m() + project.gap_m()) * 1e3
        );
        if let Some(color) = report.axial_color_m {
            println!(
                "Axial color (shortest − longest BFL) {:+.9} mm",
                color * 1e3
            );
        }
        println!("Polychromatic RMS radius about centroid at the common detector");
        for (field, result) in imaging.fields.iter().zip(&report.fields) {
            let label = match result.combined.and_then(|a| a.spot.current) {
                Some(spot) => format!("{:.6} µm", spot.rms_radius_m * 1e6),
                None if result.unresolved_flux > 0.0 => "unresolved".to_owned(),
                None => "no transmitted flux".to_owned(),
            };
            println!(
                "{:+.3}°   {label}   {:.3}% transmitted",
                field.angle_deg,
                result.valid_flux * 100.
            );
        }
        if let Some(rms) = report.rms_radius_m {
            println!("Field-weighted RMS radius {:.6} µm", rms * 1e6);
        }
        println!("Results written to {dir}");
        return Ok(());
    }
    let report = project
        .export(Path::new(dir), &AtomicBool::new(false))
        .map_err(|e| format!("Cannot export to {dir}: {e}"))?;
    let sampling = project.prescription().analysis;
    let spot = report.spot;
    println!(
        "{} | CPU f64 | {} equal-area rings × {} azimuths",
        project.prescription().name,
        sampling.rings,
        sampling.azimuths
    );
    println!(
        "Transmitted {}/{} | {:.3}% of uniform incident flux",
        spot.transmitted,
        sampling.rings * sampling.azimuths,
        spot.valid_flux / spot.total_flux * 100.0
    );
    for (id, counts) in &report.failures {
        for (cause, n) in counts {
            println!("  {id} · {cause} {n}");
        }
    }
    match report.first_order.focal {
        Some(f) => {
            println!(
                "Effective focal length {:.6} mm | nominal f/{:.4}",
                f.efl_m * 1e3,
                f.f_number
            );
            println!("Paraxial back focal length {:.6} mm", f.bfl_m * 1e3);
        }
        None => println!("Afocal at f64 resolution"),
    }
    println!(
        "Detector gap {:.6} mm from rear vertex",
        project.gap_m() * 1e3
    );
    if let Some(current) = spot.current {
        println!(
            "RMS radius about centroid {:.6} µm",
            current.rms_radius_m * 1e6
        );
        if let Some(best) = spot.best {
            println!(
                "Minimum RMS radius {:.6} µm at {:.6} mm",
                best.rms_radius_m * 1e6,
                best.gap_m * 1e3
            );
        } else {
            println!("No unique forward minimum clear of the optics");
        }
    } else {
        println!("No rays reached the detector");
    }
    println!("Results written to {dir}");
    Ok(())
}
