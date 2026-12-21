//! I44. Snell's law on a plane followed by a spherical glass-air interface.
use meridian_core::{Failure, Outcome, spot};
use meridian_project::{
    Design, job,
    schema::{Medium, Shape},
};
use std::sync::atomic::AtomicBool;

const SOURCE: &str = include_str!("../../../data/validation/critical-angle.json");
const STUDY: &str = include_str!("../../../data/validation/critical-study.json");
static RUN: AtomicBool = AtomicBool::new(false);

fn project(index: f64, radius: f64, study: bool) -> Design {
    // Version 1.1 adds a clear air plane ahead of the first aperture.
    let (source, front) = if study { (STUDY, 1) } else { (SOURCE, 0) };
    let mut p = Design::load(source, 1).unwrap().prescription().clone();
    p.surfaces[front].medium = Medium::Constant { index };
    p.surfaces[front + 1].shape = Shape::Sphere { radius };
    Design::compile(p, 2).unwrap()
}

#[test]
fn no_false_asymmetry_or_focus_at_critical_incidence() {
    let n = 1.5_f64;
    for radius in [-6., 6.] {
        for index in [n.next_down(), n, n.next_up()] {
            let d = project(index, radius, false);
            let run = d.analyze(&[16], &RUN).unwrap();
            let ids: Vec<_> = run
                .results
                .iter()
                .filter(|ray| job::status(ray.outcome) == "critical_angle")
                .map(|ray| ray.id)
                .collect();
            assert_eq!(ids, (16..32).collect::<Vec<_>>());
            assert_eq!(run.report.unresolved_count(), 16);
            assert_eq!(run.report.failures["rear"]["critical_angle"], 16);
            assert_eq!(run.report.status_counts["clipped"], 64);
            assert_eq!(run.report.spot.transmitted, 16);
            assert!(run.report.spot.current.is_none() && run.report.spot.best.is_none());
            let terminal = &run.results[16].path[1];
            assert_eq!(terminal.surface, 1);
            assert!(terminal.direction.is_none());
            assert!((terminal.position[0] - 0.004).abs() < 1e-15);

            let study = project(index, radius, true).compare(&RUN).unwrap();
            let field = &study.fields[0];
            let line = &field.lines[0];
            let study_ids: Vec<_> = line
                .samples
                .iter()
                .filter(|sample| sample.status() == "critical_angle")
                .map(|sample| sample.id)
                .collect();
            assert_eq!(study_ids, ids);
            assert!(line.metrics.is_none() && field.combined.is_none());
            assert_eq!(study.unresolved_flux, 16. / 96.);
            assert!(study.rms_radius_m.is_none());
        }
    }
}

#[test]
fn signed_intercepts_and_rms_either_side_of_the_critical_ring() {
    // Values from the independent meridional equations in docs/batch.md.
    // The ± signs on the two rear radii reverse the direction of bending.
    for (radius, index, transmitted, hit_mm, rms_mm) in [
        (-6., 1.49999999, 32, -11.121097608984, 7.871197377615),
        (6., 1.49999999, 32, 15.705483542956, 11.632156668490),
        (-6., 1.50000001, 16, -0.482373719495, 0.482373719495),
        (6., 1.50000001, 16, 4.894070424576, 4.894070424576),
    ] {
        let design = project(index, radius, false);
        let run = design.analyze(&[], &RUN).unwrap();
        let study = project(index, radius, true).compare(&RUN).unwrap();
        let line = &study.fields[0].lines[0];
        assert_eq!(study.unresolved_flux, 0.);
        assert_eq!(run.report.unresolved_count(), 0);
        assert_eq!(line.status_counts, run.report.status_counts);
        for a in [run.report.spot, line.metrics.unwrap().spot] {
            assert_eq!(a.transmitted, transmitted);
            assert!((a.current.unwrap().rms_radius_m * 1e3 - rms_mm).abs() < 1e-8);
        }
        if transmitted == 16 {
            assert!(run.results[16..32].iter().all(|r| r.outcome
                == Outcome::Failed {
                    surface: 1,
                    reason: Failure::TotalInternalReflection
                }));
        }
        let i = transmitted - 16;
        let out = run.results[i].outcome;
        let xy = spot::intercept(out, design.rear_z_m(), design.gap_m())
            .unwrap()
            .unwrap();
        for point in [xy, line.samples[i].sensor_m.unwrap()] {
            assert!((point[0] * 1e3 - hit_mm).abs() < 1e-8 && point[1].abs() < 1e-14);
        }
    }
}

#[test]
fn subcritical_intercepts_converge_to_the_signed_tangent_limit() {
    // A 100-fold decrease in index offset gives a 10-fold drop in
    // the leading square-root error. Both directions still go forward.
    for (radius, limit_mm) in [(-6., -11.124611797498), (6., 15.708203932499)] {
        let mut previous = None;
        for offset in [1e-4, 1e-6, 1e-8, 1e-10] {
            let design = project(1.5 - offset, radius, false);
            let run = design.analyze(&[], &RUN).unwrap();
            assert_eq!(run.report.spot.transmitted, 32);
            assert_eq!(run.report.unresolved_count(), 0);
            let xy = spot::intercept(run.results[16].outcome, design.rear_z_m(), design.gap_m())
                .unwrap()
                .unwrap();
            let error = radius.signum() * (limit_mm - xy[0] * 1e3);
            assert!(error > 0.);
            if let Some(last) = previous {
                assert!((0.099..0.103).contains(&(error / last)), "{error} / {last}");
            }
            previous = Some(error);
        }
        assert!(previous.unwrap() < 4e-4);
    }
}
