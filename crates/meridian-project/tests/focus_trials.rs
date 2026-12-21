//! I35. Independent skew projections at three detector planes. See
//! tools/test_common_focus.py and docs/common-focus.md for the fixtures.
use meridian_project::{
    Design,
    focus::FocusCriterion::{Paraxial, Rms},
    schema::FieldSpec,
    worker::ImagingSnapshot,
};
use std::sync::{Arc, atomic::AtomicBool};

const ACHROMAT: &str = include_str!("../../../examples/achromat.json");

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual:.15} != {expected:.15} (tol {tolerance})"
    );
}

fn verify_focus(
    snapshot: &ImagingSnapshot,
    criterion: meridian_project::focus::FocusCriterion,
    gap_mm: f64,
    overall_um: f64,
    field_um: &[f64],
) {
    let cancel = AtomicBool::new(false);
    let base = snapshot.design();
    let original = base.prescription().clone();
    let gap_m = snapshot.focus_gap_m(criterion).unwrap();
    close(gap_m * 1e3, gap_mm, 1e-9);

    let trial = base.trial_detector(gap_m, base.revision() + 1).unwrap();
    let mut expected = original.clone();
    expected.surfaces.last_mut().unwrap().gap = gap_m / expected.units.length.metres();
    assert_eq!(trial.prescription(), &expected);
    assert_eq!(trial.revision(), base.revision() + 1);
    let fresh = ImagingSnapshot::compute(Arc::new(trial), &cancel).unwrap();
    let report = fresh.report();
    assert_eq!(
        fresh.resolved_rms_m().unwrap(),
        report.rms_radius_m.unwrap()
    );
    close(report.rms_radius_m.unwrap() * 1e6, overall_um, 1e-8);
    assert_eq!(report.fields.len(), field_um.len());
    for (field, expected_um) in report.fields.iter().zip(field_um) {
        close(
            field.combined.unwrap().spot.current.unwrap().rms_radius_m * 1e6,
            *expected_um,
            1e-8,
        );
    }
    assert_eq!(base.prescription(), &original);
}

#[test]
fn stock_achromat_focus_trials_match_independent_traces() {
    let base = Arc::new(Design::load(ACHROMAT, 7).unwrap());
    let snapshot = ImagingSnapshot::compute(base, &AtomicBool::new(false)).unwrap();
    verify_focus(
        &snapshot,
        Rms,
        94.938859609950,
        22.544605826478,
        &[
            7.792555047458,
            16.171711256525,
            7.792555047458,
            43.552266773295,
        ],
    );
    verify_focus(
        &snapshot,
        Paraxial,
        95.368450026491,
        27.234978241335,
        &[
            14.366456069642,
            1.375004319482,
            14.366456069642,
            57.377249892889,
        ],
    );
}

#[test]
fn mixed_weight_fields_focus_trials_match_independent_traces() {
    let mut input = Design::load(ACHROMAT, 11).unwrap().prescription().clone();
    input.imaging.as_mut().unwrap().fields = vec![
        FieldSpec {
            angle_deg: -3.,
            weight: 1.,
        },
        FieldSpec {
            angle_deg: 6.,
            weight: 3.,
        },
    ];
    input.imaging.as_mut().unwrap().reference_line = 0;
    for (line, weight) in input.wavelengths.iter_mut().zip([2., 1., 3.]) {
        line.weight = weight;
    }
    let base = Arc::new(Design::compile(input, 11).unwrap());
    let snapshot = ImagingSnapshot::compute(base.clone(), &AtomicBool::new(false)).unwrap();
    verify_focus(
        &snapshot,
        Rms,
        94.189363124199,
        26.144685219048,
        &[30.934853861928, 24.339358231431],
    );
    verify_focus(
        &snapshot,
        Paraxial,
        95.418575539434,
        51.234743413940,
        &[15.395976245711, 58.489200274383],
    );

    let cancel = AtomicBool::new(false);
    let best = snapshot.focus_gap_m(Rms).unwrap();
    for gap in [best - 0.0001, best + 0.0001] {
        let trial = base.trial_detector(gap, base.revision() + 1).unwrap();
        let adjacent = ImagingSnapshot::compute(Arc::new(trial), &cancel).unwrap();
        close(
            adjacent.report().rms_radius_m.unwrap() * 1e6,
            26.389272119840,
            1e-8,
        );
    }
    assert_eq!(
        base.prescription().imaging.as_ref().unwrap().fields.len(),
        2
    );
}
