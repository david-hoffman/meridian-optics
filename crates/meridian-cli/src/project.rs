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

pub fn analyze(file: &str, dir: &str) -> Result<(), String> {
    let project = load(file)?;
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
