//! One machine-readable quality result, or a self-contained comparison of
//! two independently compiled and traced detectors. No editor state or cache.
use super::load;
use meridian_project::{
    Design,
    focus::FocusCriterion,
    quality::{LAGS, compute},
    worker::ImagingSnapshot,
};
use serde_json::{Value, json};
use std::{
    fs::OpenOptions,
    io::Write,
    sync::{Arc, atomic::AtomicBool},
};

const TEMPLATE: &str = include_str!("quality.html");

pub fn quality(file: &str, args: &[String]) -> Result<(), String> {
    let mut lag = None;
    let mut gap = None;
    let mut output = None;
    for option in args.chunks(2) {
        let [key, value] = option else {
            return Err(format!("Missing value for {}", option[0]));
        };
        match key.as_str() {
            "--lag" if lag.is_none() => {
                lag = Some(
                    value
                        .parse::<usize>()
                        .ok()
                        .filter(|n| LAGS.contains(n))
                        .ok_or_else(|| format!("Expected --lag in {LAGS:?}"))?,
                );
            }
            "--gap-mm" if gap.is_none() => {
                gap = Some(
                    value
                        .parse::<f64>()
                        .ok()
                        .filter(|x| *x > 0. && x.is_finite())
                        .ok_or("Expected a positive finite rear gap in mm")?
                        * 1e-3,
                );
            }
            "--report" if output.is_none() => output = Some(value),
            _ => return Err(format!("Unknown or repeated quality option {key}")),
        }
    }
    let lag = lag.unwrap_or(64);
    let design = Arc::new(load(file)?);
    let cancel = AtomicBool::new(false);
    let Some(path) = output else {
        let selected = match gap {
            Some(m) => Arc::new(design.trial_detector(m, 2).map_err(|e| e.to_string())?),
            None => design,
        };
        let data = evaluate(&selected, lag, &cancel)?;
        return writeln!(std::io::stdout().lock(), "{data}").map_err(|e| e.to_string());
    };
    let mut saved = evaluate(&design, lag, &cancel)?;
    let proposed = geometry(design.clone(), &mut saved, gap.is_none(), &cancel)?;
    let trial = design
        .trial_detector(gap.or(proposed).ok_or("No trial detector")?, 2)
        .map_err(|e| e.to_string())?;
    let mut comparison = evaluate(&trial, lag, &cancel)?;
    geometry(Arc::new(trial), &mut comparison, false, &cancel)?;
    saved["label"] = json!("Saved");
    comparison["label"] = json!(if gap.is_some() { "Trial" } else { "Common RMS" });

    // Prevent project text from closing the data element. All user-provided
    // strings in the viewer are displayed through textContent.
    let data = serde_json::to_string(&[saved, comparison]).map_err(|e| e.to_string())?;
    let html = TEMPLATE.replacen("@@QUALITY@@", &data.replace('<', "\\u003c"), 1);
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut report = options
        .open(path)
        .map_err(|e| format!("Cannot create {path}: {e}"))?;
    report
        .write_all(html.as_bytes())
        .and_then(|()| report.sync_all())
        .map_err(|e| format!("Incomplete report at {path}: {e}"))?;
    println!("Saved image quality comparison to {path}");
    Ok(())
}

fn evaluate(d: &Design, lag: usize, cancel: &AtomicBool) -> Result<Value, String> {
    let result = compute(d, lag, cancel).map_err(|e| e.to_string())?;
    let mut data = json!(result);
    data["format"] = json!("meridian-quality-1");
    data["prescription"] = json!(d.prescription());
    data["detector_z_m"] = json!(d.rear_z_m() + d.gap_m());
    Ok(data)
}

fn geometry(
    d: Arc<Design>,
    data: &mut Value,
    solve: bool,
    cancel: &AtomicBool,
) -> Result<Option<f64>, String> {
    let axis = d
        .imaging()
        .and_then(|study| study.fields.iter().position(|field| field.angle_deg == 0.))
        .ok_or("An axial field is required")?;
    let snapshot = ImagingSnapshot::compute(d, cancel).map_err(|e| e.to_string())?;
    let field = &snapshot.report().fields[axis];
    // Each line uses integer hit counts. A weighted sum can round below
    // one for a clear pupil, or conceal clipping on a weak line.
    if field.lines.iter().any(|line| line.valid_flux != 1.)
        || meridian_project::comparison::probe_warning(&field.lines).is_some()
    {
        return Err("The sampled axial pupil must be clear".into());
    }
    data["field_rms_m"] = json!(snapshot.resolved_rms_m().map_err(|e| e.to_string())?);
    let mut launched = 0;
    let mut rejected = 0;
    let mut probe_warnings = 0;
    for field in &snapshot.report().fields {
        if meridian_project::comparison::probe_warning(&field.lines).is_some() {
            probe_warnings += 1;
        }
        for line in &field.lines {
            launched += line.samples.len();
            rejected +=
                line.samples.len() - line.status_counts.get("transmitted").copied().unwrap_or(0);
        }
    }
    data["launched"] = json!(launched);
    data["rejected"] = json!(rejected);
    data["probe_warnings"] = json!(probe_warnings);
    data["valid_flux"] = json!(snapshot.report().valid_flux);
    data["axis_rms_m"] = json!(
        field
            .combined
            .and_then(|a| a.spot.current)
            .ok_or("Missing axial spot")?
            .rms_radius_m
    );
    for (line, metrics) in data["lines"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(&field.lines)
    {
        line["axis_rms_m"] = json!(
            metrics
                .metrics
                .and_then(|a| a.spot.current)
                .ok_or("Missing axial line spot")?
                .rms_radius_m
        );
    }
    solve
        .then(|| snapshot.focus_gap_m(FocusCriterion::Rms))
        .transpose()
        .map_err(|e| e.to_string())
}
