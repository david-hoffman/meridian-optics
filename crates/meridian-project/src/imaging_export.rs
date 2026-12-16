//! Multi-field evidence at the original common detector. No implicit refocus.
mod study;
mod table;

use crate::{
    Design,
    comparison::{Comparison, LineReport, Sample},
    export::{bundle, metric},
    job::JobError,
};
use meridian_core::{Cancelled, glass, imaging::Analysis};
use serde_json::{Value, json};
use std::{
    io::{BufWriter, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

fn metrics(a: Analysis) -> Value {
    json!({
        "current":a.spot.current.map(metric),
        "best":a.spot.best.map(metric),
        "transmitted": a.spot.transmitted,
        "ee50_m":a.ee50_m, "ee80_m":a.ee80_m,
        "tangential_gap_m":a.tangential_gap_m,
        "sagittal_gap_m":a.sagittal_gap_m,
        "distortion_percent":a.distortion_percent
    })
}

fn line(l: &LineReport) -> Value {
    json!({
        "metrics":l.metrics.map(metrics),
        "chief_m":l.chief.sensor_m,
        "chief_status":l.chief.status(),
        "fan_y_m":l.fan.iter().map(|s|s.fan_y_m).collect::<Vec<_>>(),
        "status_counts":l.status_counts,
        "failures_by_surface":l.failures,
        "valid_flux":l.valid_flux, "unresolved_flux":l.unresolved_flux
    })
}

fn summary(d: &Design, run: &Comparison) -> Value {
    let settings = d.imaging().expect("validated comparison");
    let first_order: Vec<_> = run
        .first_order
        .iter()
        .map(|first| {
            json!({
                "matrix": first.matrix,
                "image_index": first.image_index,
                "afocal": first.focal.is_none(),
                "focal": first.focal.map(|f| json!({
                    "efl_m": f.efl_m, "bfl_m": f.bfl_m,
                    "front_principal_m": f.front_principal_m, "rear_principal_m": f.rear_principal_m
                }))
            })
        })
        .collect();
    let fields: Vec<_> = settings
        .fields
        .iter()
        .zip(&run.fields)
        .map(|(spec, f)| {
            json!({
                "angle_deg":spec.angle_deg, "weight":spec.weight, "ideal_y_m":f.ideal_y_m,
                "distortion_percent":f.distortion_percent,
                "valid_flux":f.valid_flux, "unresolved_flux":f.unresolved_flux,
                "combined":f.combined.map(metrics),
                "lines":f.lines.iter().map(line).collect::<Vec<_>>()
            })
        })
        .collect();
    json!({
        "format": "meridian-imaging-1", "project":d.prescription().name,
        "backend":"cpu", "precision":"f64", "revision":run.revision,
        "prescription":"prescription.json", "stop":d.prescription().stop,
        "sensor":d.prescription().sensor.id,
        "rear_vertex_z_m":d.rear_z_m(), "detector_gap_m":d.gap_m(),
        "sensor_z_m":d.rear_z_m()+d.gap_m(),
        "beam_diameter_m":d.beam_diameter_m(), "sampling":d.prescription().analysis,
        "weighting":"uniform projected stop area, spectral and field weights from source",
        "centering":"transmitted centroid per field, all wavelengths combined",
        "reference_line":settings.reference_line, "wavelengths_m":d.wavelengths(),
        "catalog_revision":glass::SOURCE_REVISION, "temperature_k":glass::REFERENCE_TEMPERATURE_K,
        "air_index":1.0,
        "first_order":first_order, "axial_color_m":run.axial_color_m,
        "rms_radius_m":run.rms_radius_m, "valid_flux":run.valid_flux,
        "unresolved_flux":run.unresolved_flux, "fields":fields
    })
}

fn sample(
    out: &mut impl Write,
    design: &Design,
    field: usize,
    line: usize,
    kind: &str,
    s: &Sample,
) -> Result<(), JobError> {
    let [x, y] = s.target_m;
    let failed = s.failed_surface().map_or("", |i| design.surface_id(i));
    write!(
        out,
        "{field},{line},{kind},{},{},{x},{y},{},{failed},",
        s.id,
        s.weight,
        s.status()
    )?;
    if let Some([sx, sy]) = s.sensor_m {
        write!(out, "{sx},{sy},")?;
    } else {
        write!(out, ",,")?;
    }
    if let Some(delta) = s.fan_y_m {
        write!(out, "{delta}")?;
    }
    writeln!(out)?;
    Ok(())
}

impl Design {
    pub fn export_comparison(
        &self,
        dir: &Path,
        cancel: &AtomicBool,
    ) -> Result<Comparison, JobError> {
        bundle(dir, |create| {
            let report = self.compare(cancel)?;
            write_comparison(self, &report, cancel, create)?;
            Ok(report)
        })
    }
}

// Both the command-line export and the frozen study use this exact format.
fn write_comparison(
    design: &Design,
    report: &Comparison,
    cancel: &AtomicBool,
    create: &mut dyn FnMut(&str) -> std::io::Result<std::fs::File>,
) -> Result<(), JobError> {
    let mut out = BufWriter::new(create("rays.csv")?);
    writeln!(
        out,
        "field,line,kind,ray_id,weight,target_x_m,target_y_m,status,failed_surface,sensor_x_m,sensor_y_m,fan_y_m"
    )?;
    for (i, f) in report.fields.iter().enumerate() {
        for (j, l) in f.lines.iter().enumerate() {
            for (kind, samples) in [
                ("area", l.samples.as_slice()),
                ("chief", std::slice::from_ref(&l.chief)),
                ("fan", l.fan.as_slice()),
            ] {
                for s in samples {
                    if cancel.load(Ordering::Relaxed) {
                        return Err(Cancelled.into());
                    }
                    sample(&mut out, design, i, j, kind, s)?;
                }
            }
        }
    }
    out.flush()?;
    create("prescription.json")?.write_all(design.to_json().as_bytes())?;
    let text = serde_json::to_string_pretty(&summary(design, report))?;
    if cancel.load(Ordering::Relaxed) {
        return Err(Cancelled.into());
    }
    writeln!(create("summary.json")?, "{text}")?;
    Ok(())
}
