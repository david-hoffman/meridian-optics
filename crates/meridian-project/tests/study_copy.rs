use meridian_core::Cancelled;
use meridian_project::{
    Design,
    schema::{FieldSpec, Imaging, LengthUnit, Medium, ObjectKind, Prescription, Shape},
};
use std::sync::atomic::AtomicBool;

const EXAMPLE: &str = include_str!("../../../examples/singlet.json");
static RUN: AtomicBool = AtomicBool::new(false);

fn example() -> Prescription {
    Design::load(EXAMPLE, 0).unwrap().prescription().clone()
}

#[test]
fn study_copy_preserves_the_launch_disk_and_the_original_document() {
    // Independent meridional construction using signed Snell angles. The
    // second case clips only at the downstream surface. See project-versions.md.
    for (rear_mm, hits, rms_um) in [
        (10., 2048, 39.26281348836162),
        (4., 1392, 21.84089210243978),
    ] {
        let mut p = example();
        p.surfaces[1].semi_diameter = rear_mm;
        let source = Design::compile(p.clone(), 9).unwrap();
        let before = source.to_json().to_owned();
        let trial = source.verified_study_copy(42, &RUN).unwrap();
        assert_eq!(source.revision(), 9);
        assert_eq!(source.to_json(), before);
        assert_eq!(trial.revision(), 42);
        p.schema.minor = 1;
        p.object.kind = ObjectKind::InfiniteFields;
        p.imaging = Some(Imaging {
            fields: vec![FieldSpec {
                angle_deg: 0.,
                weight: 1.,
            }],
            reference_line: 0,
        });
        let reopened = Design::load(trial.to_json(), 1).unwrap();
        assert_eq!(reopened.prescription(), &p);
        assert_eq!(reopened.system(), source.system());
        let study = reopened.compare(&RUN).unwrap();
        let spot = study.fields[0].combined.unwrap().spot;
        assert_eq!(spot.transmitted, hits);
        assert!((spot.current.unwrap().rms_radius_m * 1e6 - rms_um).abs() < 1e-8);
    }
}

#[test]
fn study_copy_accepts_resolved_clipping_and_preserves_declared_weight() {
    let mut p = example();
    p.analysis.rings = 7;
    p.analysis.azimuths = 7;
    p.wavelengths[0].weight = 3.;
    p.surfaces[1].semi_diameter = 4.;
    let source = Design::compile(p, 1).unwrap();
    let trial = source.verified_study_copy(2, &RUN).unwrap();
    assert_eq!(trial.wavelengths(), source.wavelengths());
    // These fractions use different summation orders. Match the counts.
    let report = trial.compare(&RUN).unwrap();
    assert_eq!(
        report.fields[0].lines[0].metrics.unwrap().spot.transmitted,
        35
    );
    assert!((report.valid_flux - 35. / 49.).abs() <= f64::EPSILON);
}

#[test]
fn study_copy_rejects_incompatible_pupils_and_multiple_lines() {
    let mut p = example();
    p.stop = "rear".into();
    rejected(p, "first surface");
    for (beam, aperture) in [(10., 4.), (7.820000000000001, 3.91)] {
        let mut p = example();
        p.object.beam_diameter = beam;
        p.surfaces[0].semi_diameter = aperture;
        rejected(p, "overfills");
    }
    let mut p = example();
    p.wavelengths.push(p.wavelengths[0]);
    rejected(p, "one wavelength");
    let d = Design::load(include_str!("../../../examples/crown.json"), 1).unwrap();
    let err = d.verified_study_copy(2, &RUN).unwrap_err();
    assert!(err.to_string().contains("1.0"));
}

fn rejected(p: Prescription, expected: &str) {
    let d = Design::compile(p, 1).unwrap();
    let saved = d.to_json().to_owned();
    let err = d.verified_study_copy(2, &RUN).unwrap_err();
    assert!(err.to_string().contains(expected), "{err}");
    assert_eq!(d.to_json(), saved);
}

#[test]
fn study_copy_checks_real_results_before_accepting_an_imaging_design() {
    let mut p = example();
    p.units.length = LengthUnit::M;
    p.analysis.rings = 1;
    p.analysis.azimuths = 4;
    for surface in &mut p.surfaces {
        surface.shape = Shape::Plane {};
    }
    p.surfaces[0].medium = Medium::Constant { index: 1. };
    p.surfaces[1].medium = Medium::Constant { index: 2. };
    p.surfaces[0].gap = 1e308;
    p.surfaces[1].gap = 1e307;
    let source = Design::compile(p.clone(), 1).unwrap();
    assert_eq!(
        source.analyze(&[], &RUN).unwrap().report.spot.transmitted,
        4
    );
    // The exit pupil calculation overflows despite a usable source trace.
    rejected(p.clone(), "numerical range");
    p.surfaces[0].gap = 2.;
    p.surfaces[1].gap = 1.;
    p.surfaces[1].medium = Medium::Constant { index: 1e-310 };
    rejected(p, "unresolved");
    let mut dark = example();
    dark.surfaces[1].semi_diameter = 0.01;
    rejected(dark, "no transmitted");
}

#[test]
fn study_copy_propagates_cancellation() {
    let d = Design::load(EXAMPLE, 1).unwrap();
    let err = d
        .verified_study_copy(2, &AtomicBool::new(true))
        .unwrap_err();
    assert!(err.is::<Cancelled>());
    assert!(d.verified_study_copy(2, &RUN).is_ok());
}
