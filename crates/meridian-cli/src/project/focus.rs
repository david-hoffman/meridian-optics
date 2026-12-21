//! Preview a detector change without altering a prescription or an export.
//! Keep compact summaries so only one full set of area rays is live at once.
use super::{load, sampled_percentage};
use meridian_project::{
    Design,
    comparison::{ProbeWarning, probe_warning},
    focus::FocusCriterion as Criterion,
    job::JobError,
    schema::WavelengthUnit,
    worker::ImagingSnapshot,
};
use std::sync::{Arc, atomic::AtomicBool};

struct Field {
    radius_m: Option<f64>,
    transmission: String,
    warning: Option<ProbeWarning>,
}

struct Plane {
    radius_m: f64,
    fields: Vec<Field>,
    proposed_gap_m: Option<f64>,
}

fn trace(d: &Arc<Design>, solve: Option<Criterion>) -> Result<Plane, JobError> {
    let cancel = AtomicBool::new(false);
    if d.imaging().is_some() {
        let snapshot = ImagingSnapshot::compute(d.clone(), &cancel)?;
        let report = snapshot.report();
        let proposed_gap_m = solve
            .map(|criterion| snapshot.focus_gap_m(criterion))
            .transpose()?;
        let radius_m = snapshot.resolved_rms_m()?;
        let fields = report
            .fields
            .iter()
            .map(|field| {
                let full = field.lines.iter().all(|line| line.valid_flux == 1.);
                Field {
                    radius_m: field
                        .combined
                        .and_then(|a| a.spot.current)
                        .map(|s| s.rms_radius_m),
                    transmission: sampled_percentage(field.valid_flux, full),
                    warning: probe_warning(&field.lines),
                }
            })
            .collect();
        Ok(Plane {
            radius_m,
            fields,
            proposed_gap_m,
        })
    } else {
        let report = d.analyze(&[], &cancel)?.report;
        if report.status_counts.contains_key("numerical")
            || report.status_counts.contains_key("invalid_input")
        {
            return Err("Unresolved launch rays prevent a focus comparison".into());
        }
        let spot = report.spot;
        let radius_m = spot
            .current
            .ok_or("No transmitted launch rays")?
            .rms_radius_m;
        let grid = d.prescription().analysis;
        Ok(Plane {
            radius_m,
            fields: vec![Field {
                radius_m: Some(radius_m),
                transmission: sampled_percentage(
                    spot.valid_flux / spot.total_flux,
                    spot.transmitted == grid.rings * grid.azimuths,
                ),
                warning: None,
            }],
            proposed_gap_m: match solve {
                Some(Criterion::Rms) => Some(
                    spot.best
                        .ok_or("No unique forward RMS minimum clear of the optics")?
                        .gap_m,
                ),
                Some(Criterion::Paraxial) => Some(
                    report
                        .first_order
                        .focal
                        .ok_or("The reference system is afocal")?
                        .bfl_m,
                ),
                None => None,
            },
        })
    }
}

fn number(value: f64) -> String {
    if value == 0. || (1e-5..1e6).contains(&value) {
        format!("{value:.9}")
    } else {
        format!("{value:.9e}")
    }
}

fn radius(value: Option<f64>) -> String {
    value.map_or_else(|| "dark".into(), |r| format!("{} µm", number(r * 1e6)))
}

fn print_report(d: &Design, before: &Plane, trial: &Design, after: &Plane, criterion: Criterion) {
    let p = d.prescription();
    let reference = d.imaging().map_or(0, |i| i.reference_line);
    let unit = match p.units.wavelength {
        WavelengthUnit::M => "m",
        WavelengthUnit::Um => "µm",
        WavelengthUnit::Nm => "nm",
    };
    match criterion {
        Criterion::Rms => println!("One detector minimizing the weighted sampled RMS radius"),
        Criterion::Paraxial => println!(
            "Paraxial focus at {} {unit}",
            p.wavelengths[reference].value
        ),
    }
    println!(
        "CPU f64 · {} equal-area rings × {} azimuths",
        p.analysis.rings, p.analysis.azimuths
    );
    if d.imaging().is_some() {
        println!("RMS uses each field’s centroid, spectrum, field weight and sampled transmission");
        for line in &p.wavelengths {
            println!("  {} {unit} · weight {}", line.value, line.weight);
        }
    } else {
        println!(
            "On-axis launch · constant indices · identical geometry for all {} listed wavelengths",
            p.wavelengths.len()
        );
    }
    for (label, design, plane) in [("Saved", d, before), ("Proposed", trial, after)] {
        println!(
            "{label}   rear gap {} mm   RMS radius {}",
            number(design.gap_m() * 1e3),
            radius(Some(plane.radius_m))
        );
    }
    for (i, (a, b)) in before.fields.iter().zip(&after.fields).enumerate() {
        let (angle, weight) = d.imaging().map_or((0., 1.), |img| {
            (img.fields[i].angle_deg, img.fields[i].weight)
        });
        println!(
            "Field {angle:+}° · weight {weight} · {} sampled transmission · {} → {}",
            a.transmission,
            radius(a.radius_m),
            radius(b.radius_m)
        );
        if let Some(warning) = a.warning {
            println!("  {warning} · refine pupil sampling before relying on this focus");
        }
    }
}

pub fn focus(file: &str, criterion: &str, out: Option<&str>) -> Result<(), String> {
    let criterion = match criterion {
        "rms" => Criterion::Rms,
        "paraxial" => Criterion::Paraxial,
        _ => return Err("Expected --criterion rms or --criterion paraxial".into()),
    };
    let d = Arc::new(load(file)?);
    let before = trace(&d, Some(criterion)).map_err(|e| format!("Cannot analyze {file}: {e}"))?;
    let trial = Arc::new(
        d.trial_detector(before.proposed_gap_m.ok_or("No focus was proposed")?, 2)
            .map_err(|e| format!("Cannot focus {file}: {e}"))?,
    );
    let after = trace(&trial, None).map_err(|e| format!("Cannot verify detector: {e}"))?;
    if let Some(path) = out {
        #[cfg(unix)]
        {
            meridian_project::storage::ProjectFile::create(path, &trial)
                .map_err(|e| format!("Cannot create {path}: {e}"))?;
            println!("Focused copy written to {path}");
        }
        #[cfg(not(unix))]
        return Err(format!("Writing {path} requires Unix project storage."));
    } else {
        println!("Focus preview · no file written");
    }
    print_report(&d, &before, &trial, &after, criterion);
    Ok(())
}
