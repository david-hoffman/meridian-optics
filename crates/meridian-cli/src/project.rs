pub mod batch;
pub mod design_tools;
pub mod migrate;
mod quality;
pub use quality::quality;
mod focus;
mod point;
pub use focus::focus;
pub use point::point_source;

use meridian_project::{Design, MAX_BYTES, comparison::probe_warning};
use std::{fs::File, io::Read, path::Path, sync::atomic::AtomicBool};

fn read(file: &str) -> Result<String, String> {
    let mut text = String::new();
    File::open(file)
        .and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_string(&mut text))
        .map_err(|e| format!("{file}: {e}"))?;
    Ok(text)
}

fn load(file: &str) -> Result<Design, String> {
    Design::load(&read(file)?, 1).map_err(|e| format!("{file}: {e}"))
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

fn number(value: f64) -> String {
    if value == 0. || (1e-5..1e6).contains(&value.abs()) {
        format!("{value:.9}")
    } else {
        format!("{value:.9e}")
    }
}

fn rms_um(metres: f64) -> String {
    let value = metres * 1e6;
    if value > 0. && value < 1e-5 {
        format!("{value:.6e}")
    } else {
        format!("{value:.6}")
    }
}

fn sampled_percentage(flux: f64, full: bool) -> String {
    if full {
        return "100.000%".into();
    }
    let value = format!("{:.3}%", flux * 100.);
    match value.as_str() {
        "100.000%" => ">99.999%".into(),
        "0.000%" if flux > 0. => "<0.001%".into(),
        _ => value,
    }
}

#[test]
fn rounding_keeps_small_fluxes_and_losses_visible() {
    assert_eq!(rms_um(0.), "0.000000");
    assert_eq!(rms_um(6.24e-19), "6.240000e-13");
    assert_eq!(rms_um(1.6139378e-5), "16.139378");
    assert_eq!(sampled_percentage(1., false), ">99.999%");
    assert_eq!(sampled_percentage(0.9999999, false), ">99.999%");
    assert_eq!(sampled_percentage(0.0000001, false), "<0.001%");
    assert_eq!(sampled_percentage(0., false), "0.000%");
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
            let full = result.lines.iter().all(|line| line.valid_flux == 1.);
            let percentage = sampled_percentage(result.valid_flux, full);
            if result.unresolved_flux > 0. {
                println!(
                    "{:+.3}°   unresolved   {percentage} confirmed transmitted   {} unresolved",
                    field.angle_deg,
                    sampled_percentage(
                        result.unresolved_flux,
                        result.lines.iter().all(|l| l.unresolved_flux == 1.)
                    )
                );
            } else {
                let label = match result.combined.and_then(|a| a.spot.current) {
                    Some(spot) => format!("{} µm", rms_um(spot.rms_radius_m)),
                    None => "no transmitted flux".to_owned(),
                };
                println!(
                    "{:+.3}°   {label}   {percentage} sampled transmission",
                    field.angle_deg
                );
            }
            if let Some(warning) = probe_warning(&result.lines) {
                println!("  {warning} · refine pupil sampling and inspect rays.csv");
            }
        }
        if let Some(rms) = report.rms_radius_m {
            println!("Field-weighted RMS radius {} µm", rms_um(rms));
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
        "{} | CPU f64 | {} equal-area {} × {} azimuths",
        project.prescription().name,
        sampling.rings,
        if sampling.rings == 1 { "ring" } else { "rings" },
        sampling.azimuths
    );
    let total = sampling.rings * sampling.azimuths;
    let unresolved = report.unresolved_count();
    let percentage =
        sampled_percentage(spot.valid_flux / spot.total_flux, spot.transmitted == total);
    if unresolved > 0 {
        println!(
            "Confirmed transmitted {}/{total} | {percentage} of uniform incident flux",
            spot.transmitted
        );
    } else {
        println!(
            "Transmitted {}/{total} | {percentage} of uniform incident flux",
            spot.transmitted
        );
    }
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
    if let Some(warning) = report.sampling_warning() {
        println!("{warning}");
    }
    if unresolved > 0 {
        println!("{unresolved} unresolved rays · spot and focus withheld · see rays.csv");
    } else if let Some(current) = spot.current {
        println!(
            "RMS radius about centroid {} µm",
            rms_um(current.rms_radius_m)
        );
        if let Some(best) = spot.best {
            println!(
                "Minimum RMS radius {} µm at {:.6} mm",
                rms_um(best.rms_radius_m),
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
