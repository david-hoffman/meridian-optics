//! I34. Keep compilation and comparison aligned at the ray weight limit.
use meridian_project::{
    Design,
    schema::{FieldSpec, Prescription},
};
use std::sync::atomic::AtomicBool;

const EXAMPLE: &str = include_str!("../../../examples/achromat.json");

fn check_rms(rms_m: f64) {
    // Independent skew trace (tools/achromat_reference.py), +6° F line.
    // The other contributions change the radius by far less than 1e-8 µm.
    assert!((rms_m * 1e6 - 56.98104231495732).abs() < 1e-8);
}

fn weighted_axis(weights: &[f64], spectral: bool) -> Prescription {
    let mut p = Design::load(EXAMPLE, 1).unwrap().prescription().clone();
    let spec = p.imaging.as_mut().unwrap();
    spec.reference_line = 0;
    let mut field = spec.fields[3];
    field.weight = 1.;
    let mut line = p.wavelengths[0];
    line.weight = 1.;
    spec.fields = vec![field];
    if spectral {
        // Keep the first three wavelengths, then append visible test lines.
        p.wavelengths.resize(weights.len(), line);
        for (i, (&weight, w)) in weights.iter().zip(&mut p.wavelengths).enumerate() {
            if i >= 3 {
                w.value = 520. + (i - 3) as f64 * 10.;
            }
            w.weight = weight;
        }
    } else {
        p.wavelengths = vec![line];
        spec.fields = weights
            .iter()
            .map(|&weight| FieldSpec { weight, ..field })
            .collect();
    }
    p
}

#[test]
fn weight_validation_rejects_the_largest_subnormal_ray_before_tracing() {
    let e = f64::EPSILON;
    let t = 512. * f64::MIN_POSITIVE;
    // Each half-ulp rounds away in an ordinary left fold, though together
    // they increase the denominator enough to leave the normal range.
    let weights = [1., e / 2., e / 2., t];
    assert_eq!(t / (1. + e) / 512., f64::MIN_POSITIVE.next_down());
    assert_eq!(t / 512., f64::MIN_POSITIVE);
    for spectral in [false, true] {
        let err = Design::compile(weighted_axis(&weights, spectral), 8).unwrap_err();
        let indices = if spectral {
            "field 1 and line 4"
        } else {
            "field 4 and line 1"
        };
        assert!(err.to_string().contains(indices), "{err}");
    }
}

#[test]
fn weight_validation_keeps_normal_rays_even_if_plain_sums_round_up() {
    let e = f64::EPSILON;
    let t = 512. * f64::MIN_POSITIVE;
    let a = 5. * e / 8.;
    // Three 5/8-ulp increments give 1+2e after rounding the sum. The
    // ordinary fold instead increases the denominator by three ulps.
    assert_eq!(t * (1. + 2. * e) / (1. + 2. * e) / 512., f64::MIN_POSITIVE);
    assert_eq!(
        t * (1. + 2. * e) / (1. + 3. * e) / 512.,
        f64::MIN_POSITIVE.next_down()
    );
    for spectral in [false, true] {
        for weights in [
            &[1., a, a, a, t * (1. + 2. * e)][..],
            &[1., e / 2., e / 2., t.next_up()],
        ] {
            let p = weighted_axis(weights, spectral);
            let design = Design::compile(p.clone(), 8).unwrap();
            let copy = Design::load(design.to_json(), 9).unwrap();
            assert_eq!(copy.prescription(), &p);
            let result = copy.compare(&AtomicBool::new(false));
            if spectral {
                // The ray fraction is normal, but its nonzero products
                // with small slope and position residuals are not. Keep
                // the independent covariance safeguard (docs/spot.md).
                use meridian_core::spot::SpotError;
                assert_eq!(
                    result.unwrap_err().downcast_ref::<SpotError>(),
                    Some(&SpotError::Numerical)
                );
            } else {
                check_rms(result.unwrap().rms_radius_m.unwrap());
            }
        }
    }
}

#[test]
fn weight_validation_at_the_joint_limit_traces_normal_samples() {
    // Split the contrast across both axes so the individual color
    // covariance products are well within range. The small field has
    // normalized weight 2^-506, the faint color 2^-507 at the limit.
    let e = f64::EPSILON;
    let f = 2_f64.powi(-506);
    let c = 2_f64.powi(-507);
    let mut p = weighted_axis(&[1., e / 2., e / 2., c], true);
    let fields = &mut p.imaging.as_mut().unwrap().fields;
    let mut faint = fields[0];
    faint.angle_deg = -3.;
    faint.weight = f;
    fields.push(faint);
    let err = Design::compile(p.clone(), 1).unwrap_err();
    assert!(err.to_string().contains("field 2 and line 4"), "{err}");
    p.wavelengths[3].weight = c.next_up();
    assert_eq!(f * (c.next_up() / (1. + e)) / 512., f64::MIN_POSITIVE);
    let design = Design::compile(p, 2).unwrap();
    let report = design.compare(&AtomicBool::new(false)).unwrap();
    assert_eq!(report.valid_flux, 1.);
    assert_eq!(report.unresolved_flux, 0.);
    assert_eq!(report.fields[1].lines[3].status_counts["transmitted"], 512);
    check_rms(report.rms_radius_m.unwrap());
}

#[test]
fn weight_validation_detects_compensated_overflow_on_either_axis() {
    let m = f64::MAX;
    let u = m - m.next_down();
    for spectral in [false, true] {
        let b = 3. * u / 8.;
        let bad = [m, b, b, b];
        let err = Design::compile(weighted_axis(&bad, spectral), 8).unwrap_err();
        assert!(err.to_string().contains("finite sum"), "{err}");
        let a = 5. * u / 8.;
        let ok = [m - 2. * u, a, a, a];
        let design = Design::compile(weighted_axis(&ok, spectral), 9).unwrap();
        design.compare(&AtomicBool::new(false)).unwrap();
    }
}

#[test]
fn weight_validation_keeps_the_version_1_0_sum_rule() {
    let mut p = Design::load(include_str!("../../../examples/singlet.json"), 1)
        .unwrap()
        .prescription()
        .clone();
    let m = f64::MAX;
    let u = m - m.next_down();
    let b = 3. * u / 8.;
    let a = 5. * u / 8.;
    p.wavelengths = weighted_axis(&[m, b, b, b], true).wavelengths;
    Design::compile(p.clone(), 1).unwrap();
    p.wavelengths = weighted_axis(&[m - 2. * u, a, a, a], true).wavelengths;
    let err = Design::compile(p, 2).unwrap_err();
    assert!(err.to_string().contains("finite sum"), "{err}");
}

#[test]
fn a_failed_common_fit_does_not_hide_the_spot_or_paraxial_result() {
    use meridian_core::spot::SpotError;
    use meridian_project::{focus::FocusCriterion, worker::ImagingSnapshot};

    // The weakest field has normal ray weights but multiplying its
    // normalized weight by the covariance coefficient underflows.
    let p = weighted_axis(&[1., 512. * f64::MIN_POSITIVE], false);
    let d = Design::compile(p, 1).unwrap();
    let cancel = AtomicBool::new(false);
    let err = d.compare_with_focus(&cancel).unwrap_err();
    assert_eq!(err.downcast_ref::<SpotError>(), Some(&SpotError::Numerical));
    let snapshot = ImagingSnapshot::compute(d.into(), &cancel).unwrap();
    check_rms(snapshot.report().rms_radius_m.unwrap());
    let err = snapshot.focus_gap_m(FocusCriterion::Rms).unwrap_err();
    assert_eq!(err.downcast_ref::<SpotError>(), Some(&SpotError::Numerical));
    let gap = snapshot.focus_gap_m(FocusCriterion::Paraxial).unwrap();
    assert!((gap * 1e3 - 95.418575539434).abs() < 1e-9);
}
