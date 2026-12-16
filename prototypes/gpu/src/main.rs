//! G02 research only. CPU f64 remains the reference and the only product route.
#![forbid(unsafe_code)]
#[path = "../../../crates/meridian-core/examples/benchmark/corpus.rs"]
mod corpus;
mod device;
mod probe;
mod wire;

use corpus::{Case, SCENES, SIDES};
use device::Device;
use meridian_core::{Outcome, RayResult, spot};
use probe::{Job, Probe};
use std::{
    env,
    process::ExitCode,
    sync::atomic::{AtomicBool, AtomicU64},
    time::Instant,
};

fn same_status(a: &RayResult, b: &RayResult) -> bool {
    a.id == b.id
        && match (a.outcome, b.outcome) {
            (Outcome::Transmitted { .. }, Outcome::Transmitted { .. }) => true,
            _ => a.outcome == b.outcome,
        }
}

fn points(case: &Case, reference: &[RayResult], trial: &[RayResult]) -> Result<[f64; 3], String> {
    let mut errors = Vec::new();
    let z = case.system.surfaces().last().unwrap().vertex_z;
    let point =
        |ray: &RayResult| spot::intercept(ray.outcome, z, case.gap_m).map_err(|e| e.to_string());
    for (r, g) in reference.iter().zip(trial) {
        if let (Some([x, y]), Some([u, v])) = (point(r)?, point(g)?) {
            errors.push((x - u).hypot(y - v) * 1e6);
        }
    }
    if errors.is_empty() {
        return Err("no paired transmitted rays".into());
    }
    errors.sort_unstable_by(f64::total_cmp);
    let n = errors.len();
    Ok([
        errors[n.div_ceil(2) - 1],
        errors[(n * 95).div_ceil(100) - 1],
        errors[n - 1],
    ])
}

fn run_case(
    probe: &mut Probe,
    job: &Job<'_>,
    case: Case,
    warm: usize,
    require_device: bool,
) -> Result<(), String> {
    // Both executable probes import these exact G01 fixtures.
    let n = case.pupil.rays.len();
    assert_eq!(case.first.surfaces(), &case.system.surfaces()[..1]);
    let z = case.system.surfaces().last().unwrap().vertex_z;
    let rms = |results: &[RayResult]| {
        spot::analyze(results, &case.pupil.weights, z, case.gap_m)
            .map_err(|e| e.to_string())?
            .current
            .map(|s| s.rms_radius_m)
            .ok_or_else(|| "no valid RMS".to_string())
    };
    let reference = case.system.trace(&case.pupil.rays);
    let expected = rms(&reference)?;
    let mut timings = Vec::with_capacity(warm);
    for iteration in 0..=warm {
        let start = Instant::now();
        let preview = probe
            .trace(job, &case.system, &case.pupil.rays)
            .map_err(|e| e.to_string())?;
        let rms_um = (rms(&preview.results)? - expected).abs() * 1e6;
        let ms = start.elapsed().as_secs_f64() * 1e3;
        if let Some(reason) = preview.fallback {
            if preview.results != reference {
                return Err("CPU fallback failed parity".into());
            }
            println!("{} {n} rays CPU f64 only ({reason})", case.name);
            return if require_device {
                Err("no device measurement for this case".into())
            } else {
                Ok(())
            };
        }
        if reference.len() != preview.results.len() {
            return Err("result length mismatch".into());
        }
        let mismatch = reference
            .iter()
            .zip(&preview.results)
            .filter(|(a, b)| !same_status(a, b))
            .count();
        let [p50, p95, max] = points(&case, &reference, &preview.results)?;
        let retries = preview.deferred.iter().sum::<usize>();
        let failed = mismatch != 0 || (case.name == "singlet_v1" && (max > 0.1 || rms_um > 0.05));
        if iteration == 0 || failed {
            println!(
                "{} {n} rays chunks={} deferred={:?} retry_pct={:.6} status_mismatches={mismatch} error_um(p50,p95,max)={p50:.9},{p95:.9},{max:.9} rms_delta_um={rms_um:.9} total_ms={ms:.3}",
                case.name,
                preview.chunks,
                preview.deferred,
                100.0 * retries as f64 / n as f64
            );
        }
        if failed {
            return Err("device result discarded, parity or singlet error budget failed".into());
        }
        if iteration > 0 {
            timings.push(ms);
        }
    }
    if warm > 0 {
        timings.sort_unstable_by(f64::total_cmp);
        println!(
            "{} {n} warm_runs={warm} median_ms={:.3} p95_ms={:.3}",
            case.name,
            (timings[(warm - 1) / 2] + timings[warm / 2]) / 2.0,
            timings[(warm * 95).div_ceil(100) - 1]
        );
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let mut software = false;
    let mut sweep = false;
    let mut benchmark = false;
    let mut require_device = false;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--software" => software = true,
            "--sweep" => sweep = true,
            "--benchmark" => {
                benchmark = true;
                sweep = true;
                require_device = true;
            }
            "--require-device" => require_device = true,
            _ => return Err(
                "usage: meridian-gpu-probe [--software] [--sweep] [--require-device] [--benchmark]"
                    .into(),
            ),
        }
    }
    println!(
        "Experimental WGSL f32 vs CPU f64, routing disabled. CPU retry order {:?}",
        wire::RETRIES
    );
    let start = Instant::now();
    let mut probe = Probe(Device::open(software));
    let no_adapter = probe.0.is_err();
    match &probe.0 {
        Ok(d) => {
            println!(
                "adapter={:?} native_candidate={} init_and_sentinel_ms={:.3}",
                d.info,
                d.native,
                start.elapsed().as_secs_f64() * 1e3
            );
            if !d.native && benchmark {
                return Err("physical Vulkan or Metal adapter required for timing".into());
            }
        }
        Err(e) => eprintln!("GPU unavailable, falling back to CPU f64 ({e})"),
    }
    let mut revision = 0;
    let mut success = true;
    for scene in SCENES {
        for side in SIDES
            .into_iter()
            .take(if sweep && !no_adapter { 4 } else { 2 })
        {
            revision += 1;
            let job = Job {
                revision,
                latest: &AtomicU64::new(revision),
                cancel: &AtomicBool::new(false),
            };
            let result = run_case(
                &mut probe,
                &job,
                Case::new(scene, side),
                if benchmark { 30 } else { 0 },
                require_device || !no_adapter,
            );
            if let Err(reason) = result {
                success = false;
                eprintln!("{reason}");
            }
        }
    }
    if success {
        Ok(())
    } else {
        Err("one or more cases did not pass".into())
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
