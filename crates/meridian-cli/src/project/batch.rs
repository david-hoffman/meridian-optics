//! R01. One strict JSON batch per invocation, bypassing field/stop aiming.
//! The CPU, status vocabulary and detector projector are the ordinary ones.
use meridian_core::{Backend, Cpu, Outcome, Paths, Ray, spot};
use meridian_project::{MAX_BYTES, job::status};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    sync::atomic::AtomicBool,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    line: usize,
    ids: Vec<u64>,
    positions_m: Vec<[f64; 3]>,
    directions: Vec<[f64; 3]>,
}

#[derive(Serialize)]
struct Report<'a> {
    format: &'static str,
    line: usize,
    wavelength_m: f64,
    detector_z_m: f64,
    ids: Vec<u64>,
    status: Vec<&'static str>,
    failed_surface: Vec<Option<&'a str>>,
    exit_m: Vec<Option<[f64; 3]>>,
    exit_direction: Vec<Option<[f64; 3]>>,
    sensor_m: Vec<Option<[f64; 2]>>,
}

pub fn trace(file: &str) -> Result<(), String> {
    let design = super::load(file)?;
    let mut input = String::new();
    io::stdin()
        .take(MAX_BYTES as u64 + 1)
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    if input.len() > MAX_BYTES || !input.trim_start().starts_with('{') {
        return Err("expected one named batch object up to 8 MiB".into());
    }
    let Request {
        line,
        ids,
        positions_m,
        directions,
    } = serde_json::from_str(&input).map_err(|e| format!("batch: {e}"))?;
    let n = ids.len();
    if !(1..=65_536).contains(&n) || positions_m.len() != n || directions.len() != n {
        return Err("expected 1–65536 ids, positions_m and directions of equal length".into());
    }
    let wavelength = design
        .wavelengths()
        .get(line)
        .ok_or("line must be a zero-based wavelength index in the project")?;
    let rays: Vec<_> = ids
        .iter()
        .zip(positions_m)
        .zip(directions)
        .map(|((&id, position), direction)| Ray {
            id,
            position,
            direction,
        })
        .collect();
    let results = Cpu
        .trace_batch(
            design.system_at(line),
            &rays,
            Paths::None,
            &AtomicBool::new(false),
        )
        .map_err(|e| e.to_string())?;
    let mut report = Report {
        format: "meridian-batch-1",
        line,
        wavelength_m: wavelength.value,
        detector_z_m: design.rear_z_m() + design.gap_m(),
        ids,
        status: Vec::with_capacity(n),
        failed_surface: Vec::with_capacity(n),
        exit_m: Vec::with_capacity(n),
        exit_direction: Vec::with_capacity(n),
        sensor_m: Vec::with_capacity(n),
    };
    for (i, ray) in results.into_iter().enumerate() {
        report.status.push(status(ray.outcome));
        let (surface, position, direction) = match ray.outcome {
            Outcome::Transmitted {
                position,
                direction,
            } => (None, Some(position), Some(direction)),
            Outcome::Failed { surface, .. } => (Some(design.surface_id(surface)), None, None),
        };
        report.failed_surface.push(surface);
        report.exit_m.push(position);
        report.exit_direction.push(direction);
        let intercept = spot::intercept(ray.outcome, design.rear_z_m(), design.gap_m())
            .map_err(|e| format!("detector projection at ray index {i}: {e}"))?;
        report.sensor_m.push(intercept);
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    serde_json::to_writer(&mut out, &report).map_err(|e| e.to_string())?;
    writeln!(out)
        .and_then(|()| out.flush())
        .map_err(|e| e.to_string())
}
