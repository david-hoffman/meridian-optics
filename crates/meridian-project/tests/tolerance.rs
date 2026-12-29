//! O03. Keep manufacturing trials independent of saved edits and account for
//! every sample, including rejected geometries.
use meridian_project::{
    Design,
    schema::{LengthUnit, Medium, Shape},
    tolerance::{Error, Kind, Plan, run},
};
use std::sync::atomic::AtomicBool;

const LENS: &str = include_str!("../../../examples/achromat.json");
const PLAN: &str = r#"{
    "seed": 0, "trials": 8, "limit_um": 25, "travel_mm": 0.1,
    "errors": [
      {"kind":"radius_mm", "surface":"front", "half_width":0.05},
      {"kind":"thickness_mm", "surface":"cement", "half_width":0.02},
      {"kind":"index", "surface":"front", "half_width":0.0001}
    ]
}"#;

fn lens() -> Design {
    let mut p = Design::load(LENS, 1).unwrap().prescription().clone();
    p.analysis.rings = 3;
    p.analysis.azimuths = 8;
    Design::compile(p, 1).unwrap()
}

#[test]
fn seeded_offsets_replay_and_detector_travel_is_bounded() {
    let lens = lens();
    let before = lens.to_json().to_owned();
    let plan = Plan::load(PLAN).unwrap();
    let cancel = AtomicBool::new(false);
    let a = run(&lens, &plan, &cancel).unwrap();
    assert_eq!(a, run(&lens, &plan, &cancel).unwrap());
    assert_eq!(lens.to_json(), before);
    assert_eq!(a.trials.len(), plan.trials);
    assert_eq!(
        a.trials[0].offsets[0],
        (2. * 0.8833108082136426 - 1.) * 0.05
    );
    for t in &a.trials {
        assert!((t.fixed.gap_mm.unwrap() - 95.39).abs() < 1e-12);
        assert!((t.compensated.gap_mm.unwrap() - 95.29).abs() < 1e-12);
        assert!(t.compensated.rms_um.unwrap() < t.fixed.rms_um.unwrap());
    }
    assert_eq!(a.fixed.failed, 0);
    assert_eq!(a.compensated.failed, 0);
    assert!(a.fixed.linear_sigma_um.unwrap() > 0.);
    assert!(a.compensated.linear_sigma_um.unwrap() > 0.);
    let mut off = plan.clone();
    off.travel_mm = 0.;
    off.seed = 1;
    let b = run(&lens, &off, &cancel).unwrap();
    assert_ne!(b.trials[0].offsets, a.trials[0].offsets);
    assert_eq!(b.compensated, b.fixed);
    assert!(b.trials.iter().all(|t| t.compensated == t.fixed));
}

#[test]
fn physical_units_and_index_error_survive_refocus() {
    let mut p = lens().prescription().clone();
    p.units.length = LengthUnit::Um;
    p.object.launch_z *= 1000.;
    p.object.beam_diameter *= 1000.;
    for row in &mut p.surfaces {
        row.gap *= 1000.;
        row.semi_diameter *= 1000.;
        if let Shape::Sphere { radius } = &mut row.shape {
            *radius *= 1000.;
        }
    }
    // The nominal glass pin must be left alone. A constant permits an
    // independent check by compiling the expected shifted index literally.
    p.surfaces[1].medium = Medium::Constant { index: 1.517 };
    let mut plan = Plan::load(PLAN).unwrap();
    plan.trials = 1;
    plan.travel_mm = 1.;
    let cancel = AtomicBool::new(false);
    let report = run(&Design::compile(p.clone(), 4).unwrap(), &plan, &cancel).unwrap();
    let t = &report.trials[0];
    if let Shape::Sphere { radius } = &mut p.surfaces[1].shape {
        *radius += 1000. * t.offsets[0];
    }
    p.surfaces[2].gap += 1000. * t.offsets[1];
    p.surfaces[1].medium = Medium::Constant {
        index: 1.517 + t.offsets[2],
    };
    let expected = Design::compile(p, 5).unwrap();
    let (fixed, best) = expected.compare_with_focus(&cancel).unwrap();
    let gap = best.unwrap();
    let after = expected
        .trial_detector(gap, 6)
        .unwrap()
        .compare(&cancel)
        .unwrap();
    assert!((gap * 1000. - t.compensated.gap_mm.unwrap()).abs() < 1e-9);
    assert!((fixed.rms_radius_m.unwrap() * 1e6 - t.fixed.rms_um.unwrap()).abs() < 1e-9);
    assert!((after.rms_radius_m.unwrap() * 1e6 - t.compensated.rms_um.unwrap()).abs() < 1e-9);
    assert_eq!(report.fixed.sigma_um, None);
}

#[test]
fn bad_geometry_is_counted_and_never_resampled() {
    let lens = lens();
    let mut plan = Plan::load(PLAN).unwrap();
    plan.errors.truncate(1);
    plan.errors[0].kind = Kind::ThicknessMm;
    plan.errors[0].half_width = 10.;
    plan.trials = 32;
    plan.limit_um = 1e6;
    let report = run(&lens, &plan, &AtomicBool::new(false)).unwrap();
    let fixed = &report.fixed;
    assert!(fixed.failed > 0 && fixed.passed > 0);
    assert_eq!(fixed.failed + fixed.passed, plan.trials);
    assert_eq!(
        fixed.yield_fraction,
        fixed.passed as f64 / plan.trials as f64
    );
    assert!(fixed.wilson95[0] < fixed.yield_fraction && fixed.wilson95[1] > fixed.yield_fraction);
    for trial in &report.trials {
        if trial.offsets[0] <= -4. {
            assert!(trial.fixed.failure.is_some());
            assert_eq!(trial.fixed.rms_um, None);
            assert_eq!(trial.compensated, trial.fixed);
        }
    }
}

#[test]
fn reject_ambiguous_inputs_and_cancel_without_partial_success() {
    for bad in [
        PLAN.replace("\"seed\": 0", "\"seed\": 1, \"seed\": 0"),
        PLAN.replace("\"index\"", r#"{"index":null}"#),
        PLAN.replace(
            r#"{"kind":"index", "surface":"front", "half_width":0.0001}"#,
            r#"["front","index",0.0001]"#,
        ),
        PLAN.replace("limit_um", "limit_mm"),
    ] {
        assert!(Plan::load(&bad).is_err());
    }
    let lens = lens();
    let mut p = Plan::load(PLAN).unwrap();
    assert_eq!(
        run(&lens, &p, &AtomicBool::new(true)).unwrap_err(),
        Error::Cancelled
    );
    let reject = |p: &Plan| {
        assert!(matches!(
            run(&lens, p, &AtomicBool::new(false)),
            Err(Error::Invalid(_))
        ))
    };
    p.errors[1].surface = "rear".into();
    reject(&p);
    p.errors[1] = p.errors[0].clone();
    reject(&p);
    p.errors[1].surface = "aperture".into();
    reject(&p);
    p.errors[1].surface = "missing".into();
    reject(&p);
    p.errors[1].surface = "rear".into();
    for bad in [0., -1., f64::NAN, f64::INFINITY, 1e-25] {
        p.errors[1].half_width = bad;
        reject(&p);
    }
    p.errors[1].half_width = 0.01;
    p.trials = 0;
    reject(&p);
}

#[test]
fn failed_finite_differences_keep_the_cause_and_suppress_linear_spread() {
    let lens = lens();
    let mut plan = Plan::load(PLAN).unwrap();
    plan.trials = 8;
    plan.errors = vec![plan.errors[2].clone()];
    // A deliberately impossible glass for the negative sensitivity point.
    plan.errors[0].half_width = 32.;
    let r = run(&lens, &plan, &AtomicBool::new(false)).unwrap();
    let slope = &r.sensitivities[0].fixed;
    assert!(slope.failure.as_deref().unwrap().contains("index"));
    assert_eq!(slope.fine, None);
    assert_eq!(r.fixed.linear_sigma_um, None);
    assert_eq!(r.compensated.linear_sigma_um, None);
    assert_eq!(r.trials.len(), plan.trials);
    for row in r.trials {
        if row.offsets[0] < -2. {
            assert!(row.fixed.failure.as_deref().unwrap().contains("index"));
        }
    }
}

#[test]
fn nominal_must_be_clear_before_trials_begin() {
    let mut clipped = lens().prescription().clone();
    clipped.surfaces[1].semi_diameter = 4.5;
    let design = Design::compile(clipped, 1).unwrap();
    let plan = Plan::load(PLAN).unwrap();
    let error = run(&design, &plan, &AtomicBool::new(false)).unwrap_err();
    assert!(error.to_string().contains("nominal design"));
}
