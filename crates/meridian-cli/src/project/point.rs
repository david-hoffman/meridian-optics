//! I41. An explicit temporary object for an existing single-line design.
use super::{load, number};
use meridian_core::spot::Spot;
use meridian_project::job::PointSource;
use std::sync::atomic::AtomicBool;

fn length(option: &str, input: &str) -> Result<f64, String> {
    let invalid = || format!("{option} requires a representable length in mm");
    let mm = input.parse::<f64>().map_err(|_| invalid())?;
    let metres = mm * 1e-3;
    // Decimal parsing and unit conversion can each round a nonzero
    // height to zero. Never silently change the requested field.
    let nonzero = input
        .split(['e', 'E'])
        .next()
        .unwrap()
        .bytes()
        .any(|b| matches!(b, b'1'..=b'9'));
    if !metres.is_normal() && (metres != 0. || nonzero) {
        return Err(invalid());
    }
    if option != "--height-mm" && metres <= 0. {
        return Err(format!("{option} must be positive"));
    }
    Ok(metres)
}

fn source(args: &[String]) -> Result<PointSource, String> {
    let (mut distance, mut height, mut radius) = (None, None, None);
    for pair in args.chunks(2) {
        let option = pair[0].as_str();
        let slot = match option {
            "--distance-mm" => &mut distance,
            "--height-mm" => &mut height,
            "--radius-mm" => &mut radius,
            _ => return Err(format!("Unknown point-source option {option}")),
        };
        if slot.is_some() {
            return Err(format!("Duplicate option {option}"));
        }
        let value = pair
            .get(1)
            .ok_or_else(|| format!("Missing value for {option}"))?;
        *slot = Some(length(option, value)?);
    }
    Ok(PointSource {
        distance_m: distance.ok_or("Missing --distance-mm")?,
        height_m: height.ok_or("Missing --height-mm")?,
        radius_m: radius.ok_or("Missing --radius-mm")?,
    })
}

fn scaled(metres: f64, factor: f64, unit: &str) -> String {
    let scaled = metres * factor;
    if scaled.is_finite() {
        format!("{} {unit}", number(scaled))
    } else {
        format!("{} m", number(metres))
    }
}

fn mm(metres: f64) -> String {
    scaled(metres, 1e3, "mm")
}

fn show(label: &str, spot: Spot) {
    println!(
        "{label} gap {} | centroid y {} | RMS radius {}",
        mm(spot.gap_m),
        mm(spot.centroid_m[1]),
        scaled(spot.rms_radius_m, 1e6, "µm")
    );
}

pub fn point_source(file: &str, args: &[String]) -> Result<(), String> {
    if args.is_empty() && matches!(file, "-h" | "--help") {
        println!(
            "meridian point-source DESIGN.json --distance-mm D --height-mm Y --radius-mm R\n\
             Preview a temporary point source through a single-line 1.0 lens.\n\
             D is the positive distance before the first vertex. Y is signed.\n\
             R is the positive projected radius on the first face. All three use mm.\n\
             Uses 1 W/sr and the saved grid. The file stays unchanged."
        );
        return Ok(());
    }
    let point = source(args)?;
    let design = load(file)?;
    let report = design
        .preview_point_source(point, &AtomicBool::new(false))
        .map_err(|e| format!("Cannot preview {file}: {e}"))?;
    let analysis = report.spot;
    let grid = design.prescription().analysis;
    println!(
        "{} | CPU f64 | finite point preview | saved lens unchanged",
        design.prescription().name
    );
    println!(
        "Object distance {} before first vertex | y {} | entrance radius {} on first face",
        mm(point.distance_m),
        mm(point.height_m),
        mm(point.radius_m)
    );
    println!(
        "Isotropic 1 W/sr | {} | {} rings × {} azimuths",
        scaled(design.wavelengths()[0].value, 1e9, "nm"),
        grid.rings,
        grid.azimuths
    );
    match report.conjugate {
        Ok(image) => {
            let side = if image.image_gap_m < 0. {
                "virtual"
            } else {
                "real"
            };
            println!(
                "Paraxial gap {} ({side}) | magnification {}",
                mm(image.image_gap_m),
                number(image.magnification)
            );
        }
        Err(error) => println!("Paraxial image unavailable ({error})"),
    }
    println!(
        "Sampled power {:.9e} W incident | {:.9e} W transmitted | {} of {} rays",
        analysis.total_flux,
        analysis.valid_flux,
        analysis.transmitted,
        grid.rings * grid.azimuths
    );
    for (id, failures) in report.failures {
        for (reason, count) in failures {
            println!("  {id} · {reason} {count}");
        }
    }
    if let Some(current) = analysis.current {
        show("Saved detector", current);
        match analysis.best {
            Some(best) => show("Best RMS", best),
            None => println!("No unique forward RMS minimum clear of the lens"),
        }
    } else {
        println!(
            "Saved detector gap {} | no sampled transmission, no spot or best focus",
            mm(design.gap_m())
        );
    }
    println!("Refine both sample counts to check convergence. Each RMS uses its own centroid.");
    Ok(())
}
