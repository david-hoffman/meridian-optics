//! O01–02 controls. Compare the ordinary retrace, the independent dense
//! singlet reference and the saved geometry on either side of a search.
use meridian_project::{
    Design,
    optimize::{Error, Focus, Kind, Metric, Parameter, Pickup, Plan, Solve, run},
    schema::LengthUnit,
};
use std::sync::atomic::AtomicBool;

const LENS: &str = include_str!("../../../examples/singlet.json");
const FOCUS: &str = include_str!("../../../examples/design/focus.json");
const ACHROMAT: &str = include_str!("../../../examples/achromat.json");
const FIT: &str = include_str!("../../../examples/design/optimize.json");

#[test]
fn restore_singlet_minimum_without_moving_the_lens() {
    let d = Design::load(LENS, 17).unwrap();
    let p = Plan::load(FOCUS).unwrap();
    let original = d.to_json().to_owned();
    let search = run(&d, &p, &AtomicBool::new(false)).unwrap();
    let report = &search.report;
    let mut expected = d.prescription().clone();
    expected.surfaces.last_mut().unwrap().gap =
        search.candidate.prescription().surfaces.last().unwrap().gap;
    assert_eq!(search.candidate.prescription(), &expected);
    assert_eq!(d.to_json(), original);
    assert_eq!(report.original.revision, 17);
    assert_eq!(report.best.revision, search.candidate.revision());
    assert!(report.best.revision > 17);
    assert!(report.history.iter().any(|s| s.accepted));
    assert!(report.history.windows(2).all(|w| w[1].merit <= w[0].merit));
    assert_eq!(report.best.rays, 128 * 16);
    // docs/optics.md absolute budgets include the prescribed radial quadrature.
    assert!(
        (report.best.gap_mm - 48.62539962).abs() < 0.000020,
        "{report:?}"
    );
    assert!((report.best.rms_um - 13.108394).abs() < 0.002);
    let analytic = d
        .analyze(&[], &AtomicBool::new(false))
        .unwrap()
        .report
        .spot
        .best
        .unwrap();
    assert!((report.best.gap_mm - analytic.gap_m * 1e3).abs() < 1e-6);
}

#[test]
fn units_bounds_and_conflicting_plans() {
    let mut lens = Design::load(LENS, 1).unwrap().prescription().clone();
    lens.units.length = LengthUnit::Um;
    lens.object.beam_diameter *= 1e3;
    lens.object.launch_z *= 1e3;
    for s in &mut lens.surfaces {
        s.semi_diameter *= 1e3;
        s.gap *= 1e3;
        if let meridian_project::schema::Shape::Sphere { ref mut radius } = s.shape {
            *radius *= 1e3;
        }
    }
    let d = Design::compile(lens, 1).unwrap();
    let mut plan = Plan::load(FOCUS).unwrap();
    let exec = |p: &Plan| run(&d, p, &AtomicBool::new(false));
    plan.variables[0].min_mm = 49.;
    let solved = exec(&plan).unwrap();
    assert!((solved.report.best.gap_mm - 49.).abs() < 1e-9);
    assert_eq!(solved.candidate.prescription().surfaces[1].gap, 49000.);
    let mut conflict = plan.clone();
    conflict.solve = Some(Solve {
        kind: Focus::Rms,
        min_mm: 49.,
        max_mm: 50.,
    });
    assert!(
        exec(&conflict)
            .unwrap_err()
            .to_string()
            .contains("duplicate")
    );
    conflict.variables[0].parameter.surface = "front".into();
    assert!(exec(&conflict).is_err());
    plan.variables[0].max_mm = 47.;
    assert!(exec(&plan).is_err());
}

#[test]
fn checked_inputs_losses_and_cancellation() {
    for text in [
        FOCUS.replace("\"iterations\": 32", "\"iterations\": 32,\"iterations\": 4"),
        FOCUS.replace("\"scale\": 20", "\"scale\": 20,\"typo\": 2"),
        FOCUS.replace(
            "{\"surface\": \"rear\", \"kind\": \"gap\"}",
            "[\"rear\",\"gap\"]",
        ),
    ] {
        assert!(Plan::load(&text).is_err(), "{text}");
    }
    let d = Design::load(LENS, 1).unwrap();
    let mut p = Plan::load(FOCUS).unwrap();
    assert_eq!(
        run(&d, &p, &AtomicBool::new(true)).unwrap_err(),
        Error::Cancelled
    );
    let mut clipped = d.prescription().clone();
    clipped.surfaces[1].semi_diameter = 4.5;
    let clipped = Design::compile(clipped, 2).unwrap();
    assert!(run(&clipped, &p, &AtomicBool::new(false)).is_err());
    let exec = |p: &Plan| run(&d, p, &AtomicBool::new(false));
    for value in [0., -1., f64::NAN, 1e-300, f64::INFINITY, 1e300] {
        let mut bad = p.clone();
        bad.variables[0].scale_mm = value;
        assert!(exec(&bad).is_err());
        bad = p.clone();
        bad.operands[0].scale = value;
        assert!(exec(&bad).is_err());
    }
    p.operands[0].metric = Metric::FieldRmsUm;
    assert!(exec(&p).is_err());
    p.operands[0].field = Some(1);
    assert!(exec(&p).is_err());
}

#[test]
fn out_of_order_pickups_cycles_and_solve_dependencies() {
    let d = Design::load(LENS, 1).unwrap();
    let mut p = Plan::load(FOCUS).unwrap();
    let radius = |name: &str| Parameter {
        surface: name.into(),
        kind: Kind::Radius,
    };
    let gap = |name: &str| Parameter {
        surface: name.into(),
        kind: Kind::Gap,
    };
    p.pickups = vec![
        Pickup {
            parameter: radius("rear"),
            source: radius("front"),
            factor: -1.,
            offset_mm: 0.,
            min_mm: -60.,
            max_mm: -40.,
        },
        Pickup {
            parameter: radius("front"),
            source: gap("front"),
            factor: 10.,
            offset_mm: 1.,
            min_mm: 40.,
            max_mm: 60.,
        },
    ];
    let exec = |p: &Plan| run(&d, p, &AtomicBool::new(false));
    let solved = exec(&p).unwrap();
    assert!((solved.report.initial.efl_mm.unwrap() - 51. * 51. / (51. - 5. / 6.)).abs() < 1e-10);
    p.pickups[1].source = radius("rear");
    assert!(exec(&p).unwrap_err().to_string().contains("cycle"));
    p.pickups[1].source = gap("rear");
    p.variables[0].parameter = gap("front");
    p.variables[0].min_mm = 4.;
    p.variables[0].max_mm = 6.;
    p.solve = Some(Solve {
        kind: Focus::Paraxial,
        min_mm: 47.,
        max_mm: 51.,
    });
    assert!(exec(&p).unwrap_err().to_string().contains("cycle"));
}

#[test]
fn saved_achromat_subset_uses_the_study_metrics_and_refocuses_every_trial() {
    let mut lens = Design::load(ACHROMAT, 4).unwrap().prescription().clone();
    lens.analysis.rings = 4;
    lens.analysis.azimuths = 8;
    let d = Design::compile(lens, 4).unwrap();
    let mut p = Plan::load(FIT).unwrap();
    p.iterations = 6;
    let result = run(&d, &p, &AtomicBool::new(false)).unwrap();
    let report = &result.report;
    assert!(report.initial.merit < report.original.merit);
    assert!(report.best.merit < report.initial.merit, "{report:?}");
    let rows = &result.candidate.prescription().surfaces;
    assert!((rows[1].gap + rows[2].gap - 7.).abs() < 1e-12);
    assert_eq!(report.best.rays, 4 * 8 * 4 * 3);
    let (r, gap) = result
        .candidate
        .compare_with_focus(&AtomicBool::new(false))
        .unwrap();
    assert!((gap.unwrap() - result.candidate.gap_m()).abs() < 1e-12);
    assert_eq!(r.rms_radius_m.unwrap() * 1e6, report.best.rms_um);
    assert_eq!(
        r.axial_color_m.unwrap() * 1e6,
        report.best.axial_color_um.unwrap()
    );
    assert_eq!(report.best.fields_um.len(), 4);
}

#[test]
fn a_worse_feasible_start_never_displaces_the_original() {
    let d = Design::load(LENS, 2).unwrap();
    let mut p = Plan::load(FOCUS).unwrap();
    // Force an optical change too large to compensate in the allowed gap.
    p.pickups.push(Pickup {
        parameter: Parameter {
            surface: "front".into(),
            kind: Kind::Radius,
        },
        source: Parameter {
            surface: "rear".into(),
            kind: Kind::Radius,
        },
        factor: -2.,
        offset_mm: 0.,
        min_mm: 90.,
        max_mm: 110.,
    });
    let result = run(&d, &p, &AtomicBool::new(false)).unwrap();
    assert!(result.report.initial.merit > result.report.original.merit);
    assert_eq!(result.report.status, "original retained");
    assert_eq!(result.candidate.to_json(), d.to_json());
    assert_eq!(result.report.best.revision, d.revision());
    assert_eq!(result.report.best.merit, result.report.original.merit);
    p.pickups[0].min_mm = 105.;
    assert!(run(&d, &p, &AtomicBool::new(false)).is_err());
}
