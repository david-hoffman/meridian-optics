//! G01. Reference throughput, latency and strict parity. See docs/benchmarks.md.
#![forbid(unsafe_code)]

#[path = "benchmark/corpus.rs"]
mod corpus;
#[path = "benchmark/packets.rs"]
mod packets;

use corpus::{Case, SCENES, SIDES};
use meridian_core::{Outcome, Ray, RayResult, Surface, System, spot};
use std::{
    env,
    hint::black_box,
    mem::size_of,
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug)]
struct Mode {
    packets: bool,
    threads: usize,
}

fn modes(workers: usize) -> Vec<Mode> {
    let mut result = Vec::new();
    for packets in [false, true] {
        result.push(Mode {
            packets,
            threads: 1,
        });
        if workers > 1 {
            result.push(Mode {
                packets,
                threads: workers,
            });
        }
    }
    result
}

struct Run {
    results: Vec<RayResult>,
    retries: usize,
}

fn trace(case: &Case, rays: &[Ray], mode: Mode) -> Run {
    let one = |input: &[Ray]| {
        if mode.packets {
            packets::trace(&case.system, &case.first, input)
        } else {
            Run {
                results: case.system.trace(input),
                retries: 0,
            }
        }
    };
    if mode.threads == 1 {
        return one(rays);
    }
    // Reassemble contiguous chunks in launch order, irrespective of completion.
    thread::scope(|scope| {
        let jobs: Vec<_> = (0..mode.threads)
            .map(|i| {
                let lo = i * rays.len() / mode.threads;
                let hi = (i + 1) * rays.len() / mode.threads;
                let slice = &rays[lo..hi];
                scope.spawn(move || one(slice))
            })
            .collect();
        let mut results = Vec::with_capacity(rays.len());
        let mut retries = 0;
        for job in jobs {
            let mut part = job.join().expect("trace worker");
            results.append(&mut part.results);
            retries += part.retries;
        }
        Run { results, retries }
    })
}

fn same_state(expected: Outcome, actual: Outcome) -> bool {
    match (expected, actual) {
        (
            Outcome::Transmitted {
                position: p,
                direction: d,
            },
            Outcome::Transmitted {
                position: q,
                direction: e,
            },
        ) => {
            p.map(f64::to_bits) == q.map(f64::to_bits) && d.map(f64::to_bits) == e.map(f64::to_bits)
        }
        _ => expected == actual,
    }
}

fn check(reference: &[RayResult], actual: &[RayResult]) {
    assert_eq!(reference.len(), actual.len());
    for (i, (a, b)) in reference.iter().zip(actual).enumerate() {
        assert!(
            a.id == b.id && same_state(a.outcome, b.outcome) && b.path.is_empty(),
            "parity failure in slot {i}: {a:?} vs {b:?}"
        );
    }
}

struct Sample {
    run: Run,
    analysis: spot::Analysis,
    trace: Duration,
    total: Duration,
}

fn measure(case: &Case, mode: Mode) -> Sample {
    let start = Instant::now();
    let run = black_box(trace(case, &case.pupil.rays, mode));
    let trace = start.elapsed();
    let analysis = black_box(spot::analyze(
        &run.results,
        &case.pupil.weights,
        case.system.surfaces().last().unwrap().vertex_z,
        case.gap_m,
    ))
    .unwrap();
    let total = start.elapsed();
    Sample {
        run,
        analysis,
        trace,
        total,
    }
}

fn quantiles(mut samples: Vec<Duration>) -> (f64, f64) {
    samples.sort_unstable();
    let n = samples.len();
    let ms = |i: usize| samples[i].as_secs_f64() * 1e3;
    (
        (ms((n - 1) / 2) + ms(n / 2)) / 2.0,
        ms((95 * n).div_ceil(100) - 1),
    )
}

#[derive(Default)]
struct History {
    first_ms: f64,
    retries: usize,
    trace: Vec<Duration>,
    total: Vec<Duration>,
}

fn benchmark(case: &Case, workers: usize, runs: usize) {
    let n = case.pupil.rays.len();
    let variants = modes(workers);
    let mut data: Vec<_> = variants.iter().map(|_| History::default()).collect();
    let reference = measure(case, variants[0]);
    assert!(reference.analysis.current.is_some());
    for (i, r) in reference.run.results.iter().enumerate() {
        assert_eq!(r.id, i as u64);
    }
    // Rotate variant order to avoid a fixed warm-run preference. Validation
    // is outside the timer, before results are discarded.
    for round in 0..=runs {
        for j in 0..variants.len() {
            let i = (round + j) % variants.len();
            let sample = measure(case, variants[i]);
            check(&reference.run.results, &sample.run.results);
            assert_eq!(reference.analysis, sample.analysis);
            let history = &mut data[i];
            if round == 0 {
                history.first_ms = sample.total.as_secs_f64() * 1e3;
                history.retries = sample.run.retries;
            } else {
                assert_eq!(history.retries, sample.run.retries);
                history.trace.push(sample.trace);
                history.total.push(sample.total);
            }
        }
    }
    if runs == 0 {
        eprintln!(
            "{} {n} rays, exact parity across {} variants, {} transmitted, {} single-thread packet retries",
            case.name,
            variants.len(),
            reference.analysis.transmitted,
            data[variants.iter().position(|m| m.packets).unwrap()].retries
        );
        return;
    }
    let input_bytes = n * (size_of::<Ray>() + size_of::<f64>());
    let output_bytes = n * size_of::<RayResult>();
    let surfaces = case.system.surfaces().len();
    for (mode, history) in variants.into_iter().zip(data) {
        let label = if mode.packets { "packet4" } else { "scalar" };
        if env::var_os("MERIDIAN_RAW_TIMES").is_some() {
            for (round, (trace, total)) in history.trace.iter().zip(&history.total).enumerate() {
                eprintln!(
                    "sample,{},{n},{label},{},{},{},{}",
                    case.name,
                    mode.threads,
                    round + 1,
                    trace.as_nanos(),
                    total.as_nanos()
                );
            }
        }
        let (trace_ms, trace_p95) = quantiles(history.trace);
        let (total_ms, total_p95) = quantiles(history.total);
        let threads = mode.threads;
        let model_bytes = (surfaces + usize::from(mode.packets)) * size_of::<Surface>();
        let scratch = if threads > 1 { output_bytes } else { 0 }
            + if mode.packets {
                4 * threads * size_of::<RayResult>()
            } else {
                0
            };
        let payload = model_bytes + input_bytes + output_bytes + scratch;
        println!(
            "{},{surfaces},{n},{label},{threads},{runs},{},{},{:.12},{:.6},{trace_ms:.6},{trace_p95:.6},{total_ms:.6},{total_p95:.6},{:.0},{:.0},{input_bytes},{output_bytes},{payload}",
            case.name,
            reference.analysis.transmitted,
            history.retries,
            reference.analysis.current.unwrap().rms_radius_m * 1e6,
            history.first_ms,
            n as f64 * 1e3 / trace_ms,
            n as f64 * 1e3 / total_ms
        );
    }
}

const USAGE: &str = "cargo run --release --locked -p meridian-core --example benchmark -- [--threads N] [--runs N | --check]\n--check verifies all workloads once without timing output. Timed runs require at least 30 warm rounds.";

fn main() -> ExitCode {
    let max = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(32);
    let mut workers = max.min(4);
    let mut runs = 30;
    let mut mode_set = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--threads" => workers = args.next().and_then(|s| s.parse().ok()).unwrap_or(0),
            "--check" if !mode_set => {
                runs = 0;
                mode_set = true;
            }
            "--runs" if !mode_set => {
                runs = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
                if runs == 0 {
                    runs = 1;
                }
                mode_set = true;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::FAILURE;
            }
        }
    }
    if !(1..=max).contains(&workers)
        || (runs != 0 && (!(30..=10000).contains(&runs) || cfg!(debug_assertions)))
    {
        eprintln!("Use an optimized build, 1..={max} threads and 30..=10000 runs.\n{USAGE}");
        return ExitCode::FAILURE;
    }
    eprintln!(
        "G01 {} {} parallelism limit {max}, requested {workers}, warm rounds {runs}",
        env::consts::OS,
        env::consts::ARCH
    );
    if runs > 0 {
        println!(
            "workload,surfaces,rays,path,threads,runs,transmitted,retry_rays,rms_um,first_ms,trace_median_ms,trace_p95_ms,total_median_ms,total_p95_ms,trace_rays_per_s,total_rays_per_s,input_bytes,result_bytes,peak_payload_bound_bytes"
        );
    }
    for scene in SCENES {
        for side in SIDES {
            benchmark(&Case::new(scene, side), workers, runs);
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use corpus::Scene;
    use meridian_core::{Failure, LAUNCH_Z, singlet};

    #[test]
    fn supported_batches_and_irregular_chunks_match_every_bit() {
        for scene in SCENES {
            let case = Case::new(scene, 16);
            let reference = case.system.trace(&case.pupil.rays);
            for mode in modes(3) {
                let run = trace(&case, &case.pupil.rays, mode);
                check(&reference, &run.results);
                assert!(run.retries < reference.len(), "no fast path");
            }
        }
    }

    #[test]
    fn fixed_corpora_agree_with_independent_vector_reference() {
        // Independently traced at 60 decimal digits. See docs/benchmarks.md.
        for (scene, survivors, radius_um) in [
            (Scene::Singlet, 256, 39.22388945966697),
            (Scene::Train, 252, 206.63596778929094),
        ] {
            let case = Case::new(scene, 16);
            let sample = measure(
                &case,
                Mode {
                    packets: true,
                    threads: 1,
                },
            );
            assert_eq!(sample.analysis.transmitted, survivors);
            assert!(
                (sample.analysis.current.unwrap().rms_radius_m - radius_um * 1e-6).abs() < 1e-12
            );
            for result in sample.run.results {
                if let Outcome::Failed { surface, reason } = result.outcome {
                    assert_eq!((surface, reason), (9, Failure::Clipped));
                }
            }
        }
    }

    #[test]
    fn mixed_failures_and_short_tail_keep_their_slots() {
        let mut case = Case::new(Scene::Singlet, 16);
        let mut rays = case.pupil.rays[..19].to_vec();
        rays[4].id = 999;
        rays[4].position[0] = f64::NAN;
        rays[8].position[1] = 0.020;
        rays[12].position[0] = 0.100;
        rays[17].position = [0.0, 0.010, LAUNCH_Z];
        let mut lens = singlet();
        lens[1].semi_diameter = 0.006;
        case.system = System::new(lens.to_vec()).unwrap();
        let reference = case.system.trace(&rays);
        for (slot, surface, reason) in [
            (4, 0, Failure::InvalidInput),
            (8, 0, Failure::Clipped),
            (12, 0, Failure::Miss),
            (17, 1, Failure::Clipped),
        ] {
            assert_eq!(reference[slot].outcome, Outcome::Failed { surface, reason });
        }
        for mode in modes(3) {
            let run = trace(&case, &rays, mode);
            check(&reference, &run.results);
            assert!(mode.packets == (run.retries > 0));
        }
    }

    #[test]
    fn summary_uses_median_and_nearest_rank() {
        let samples: Vec<_> = (1..=30).rev().map(Duration::from_millis).collect();
        assert_eq!(quantiles(samples), (15.5, 29.0));
    }
}
