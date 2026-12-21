//! Reproducible offline bundle. The summary is the final completion record.
use crate::{
    Design,
    job::{JobError, Report, Run, status},
};
use meridian_core::{
    Outcome, Paths, RayResult,
    spot::{self, Spot},
};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

pub(super) fn metric(s: Spot) -> Value {
    json!({"gap_m": s.gap_m, "centroid_m": s.centroid_m, "rms_radius_m": s.rms_radius_m})
}

fn summary(project: &Design, report: &Report) -> Value {
    let first = report.first_order;
    let spot = report.spot;
    let source = project.prescription();
    let count = source.analysis.rings * source.analysis.azimuths;
    let unresolved = report.unresolved_count();
    json!({
        "format": "meridian-results-1",
        "project": source.name,
        "revision": report.revision,
        "prescription": "prescription.json",
        "backend": "cpu",
        "precision": "f64",
        "coordinates": source.coordinates,
        "stop": source.stop,
        "sensor": source.sensor.id,
        "rear_vertex_z_m": project.rear_z_m(),
        "detector_gap_m": project.gap_m(),
        "beam_diameter_m": project.beam_diameter_m(),
        "wavelengths_m": project.wavelengths(),
        "spectrum": "constant indices, identical geometric paths for all wavelengths",
        "sampling": source.analysis,
        "weighting": "uniform incident disk, unit transmission per surviving ray",
        "status_counts": report.status_counts,
        "failures_by_surface": report.failures,
        "first_order": {
            "matrix": first.matrix,
            "coordinates": ["height_m", "n_angle_rad"],
            "image_index": first.image_index,
            "afocal": first.focal.is_none(),
            "focal": first.focal.map(|f| json!({
                "efl_m": f.efl_m, "bfl_m": f.bfl_m, "f_number": f.f_number,
                "front_principal_m": f.front_principal_m, "rear_principal_m": f.rear_principal_m
            }))
        },
        "spot": {
            "centering": "weighted centroid of transmitted rays",
            "transmitted": spot.transmitted,
            "transmitted_rings": report.transmitted_rings,
            "sampling_warning": report.sampling_warning(),
            "valid_flux": spot.valid_flux, "total_flux": spot.total_flux,
            "unresolved_count": unresolved, "unresolved_flux": unresolved as f64 / count as f64,
            "current": spot.current.map(metric), "best": spot.best.map(metric)
        }
    })
}

fn write_paths(
    project: &Design,
    file: &mut impl Write,
    batch: &mut [RayResult],
) -> Result<(), JobError> {
    for ray in batch {
        for hit in std::mem::take(&mut ray.path) {
            let id = project.surface_id(hit.surface);
            let [x, y, z] = hit.position;
            write!(file, "{},{id},{x},{y},{z},", ray.id)?;
            if let Some([dx, dy, dz]) = hit.direction {
                writeln!(file, "{dx},{dy},{dz}")?;
            } else {
                writeln!(file, ",,")?;
            }
        }
    }
    Ok(())
}

fn write_rays(
    project: &Design,
    file: &mut impl Write,
    run: &Run,
    cancel: &AtomicBool,
) -> Result<(), JobError> {
    writeln!(
        file,
        "ray_id,weight,launch_x_m,launch_y_m,launch_z_m,status,failed_surface,exit_x_m,exit_y_m,exit_z_m,dx,dy,dz,sensor_x_m,sensor_y_m"
    )?;
    for ((launch, w), ray) in run
        .pupil
        .rays
        .iter()
        .zip(&run.pupil.weights)
        .zip(&run.results)
    {
        if cancel.load(Ordering::Relaxed) {
            return Err(meridian_core::Cancelled.into());
        }
        let [x, y, z] = launch.position;
        write!(file, "{},{w},{x},{y},{z},{},", ray.id, status(ray.outcome))?;
        match ray.outcome {
            Outcome::Failed { surface, .. } => {
                writeln!(file, "{},,,,,,,,", project.surface_id(surface))?
            }
            Outcome::Transmitted {
                position: [x, y, z],
                direction: [dx, dy, dz],
            } => {
                let [sx, sy] = spot::intercept(ray.outcome, project.rear_z_m(), project.gap_m())?
                    .ok_or("missing transmitted intercept")?;
                writeln!(file, ",{x},{y},{z},{dx},{dy},{dz},{sx},{sy}")?;
            }
        }
    }
    Ok(())
}

pub(super) fn bundle<T>(
    dir: &Path,
    write: impl FnOnce(&mut dyn FnMut(&str) -> std::io::Result<File>) -> Result<T, JobError>,
) -> Result<T, JobError> {
    fs::create_dir(dir)?;
    let mut created = Vec::new();
    let mut create = |name: &str| -> std::io::Result<File> {
        let path = dir.join(name);
        let file = File::create_new(&path)?;
        created.push(path);
        Ok(file)
    };
    let result = write(&mut create);
    if result.is_err() {
        for file in created {
            let _ = fs::remove_file(file);
        }
        let _ = fs::remove_dir(dir);
    }
    result
}

impl Design {
    /// Export to a new directory. No existing directory or file is replaced.
    pub fn export(&self, dir: &Path, cancel: &AtomicBool) -> Result<Report, JobError> {
        bundle(dir, |create| {
            let mut paths = BufWriter::new(create("paths.csv")?);
            writeln!(paths, "ray_id,surface_id,x_m,y_m,z_m,dx,dy,dz")?;
            let run = self.run(Paths::All, cancel, |chunk| {
                write_paths(self, &mut paths, chunk)
            })?;
            paths.flush()?;
            let mut rays = BufWriter::new(create("rays.csv")?);
            write_rays(self, &mut rays, &run, cancel)?;
            rays.flush()?;
            create("prescription.json")?.write_all(self.to_json().as_bytes())?;
            if let Some(best) = run.report.spot.best {
                let mut draft = self.prescription().clone();
                draft.surfaces.last_mut().unwrap().gap = best.gap_m / draft.units.length.metres();
                let focused = Self::compile(draft, self.revision())?;
                create("refocused.json")?.write_all(focused.to_json().as_bytes())?;
            }
            let text = serde_json::to_string_pretty(&summary(self, &run.report))?;
            writeln!(create("summary.json")?, "{text}")?;
            Ok(run.report)
        })
    }
}
