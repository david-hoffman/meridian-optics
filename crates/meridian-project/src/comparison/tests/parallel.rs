use super::*;

fn plate() -> crate::schema::Prescription {
    let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
    p.surfaces[1].shape = Shape::Plane {};
    p.surfaces[2].shape = Shape::Plane {};
    p
}

fn no_minimum(m: Analysis) {
    assert!(m.spot.current.is_some());
    assert_eq!(m.spot.best, None);
    assert_eq!(m.sagittal_gap_m, None);
    assert_eq!(m.tangential_gap_m, None);
}

#[test]
fn dispersive_plate_in_air_only_translates_each_image() {
    for aperture in [8., 4.] {
        let mut p = plate();
        p.surfaces[2].semi_diameter = aperture;
        let mut last = None;
        for gap_mm in [98.39, 1., 1000.] {
            p.surfaces[2].gap = gap_mm;
            let d = Design::compile(p.clone(), 1).unwrap();
            let (report, best) = d.compare_with_focus(&AtomicBool::new(false)).unwrap();
            assert_eq!(best, None);
            assert_eq!(report.valid_flux < 1., aperture < 5.);
            let rms = report.rms_radius_m.unwrap();
            if aperture == 8. {
                near(rms, 3535.533918217563e-6);
            }
            if let Some(previous) = last {
                near(rms, previous);
            }
            last = Some(rms);
            for field in report.fields {
                no_minimum(field.combined.unwrap());
                for line in field.lines {
                    no_minimum(line.metrics.unwrap());
                }
            }
        }
    }
}

fn colored_exit(angle_deg: f64, rim: f64, azimuths: usize) -> crate::schema::Prescription {
    let mut p = plate();
    p.surfaces[2].medium = p.surfaces[1].medium.clone(); // N-BK7 image space
    p.surfaces[1].medium = Design::load(ACHROMAT, 1).unwrap().prescription().surfaces[2]
        .medium
        .clone(); // N-F2
    p.surfaces[2].semi_diameter = rim;
    p.analysis.rings = 1;
    p.analysis.azimuths = azimuths;
    p.imaging.as_mut().unwrap().fields = vec![FieldSpec {
        angle_deg,
        weight: 1.,
    }];
    p
}

fn solve(p: &crate::schema::Prescription) -> (Comparison, Option<f64>) {
    Design::compile(p.clone(), 1)
        .unwrap()
        .compare_with_focus(&AtomicBool::new(false))
        .unwrap()
}

#[test]
fn distinct_transmitted_colors_can_focus_without_powered_surfaces() {
    // Pairwise covariance of the exact slopes gives the I30 stationary
    // point. Only the +y (or mirrored −y) C ray is blocked.
    for angle in [-30., 30.] {
        let mut p = colored_exit(angle, 5.413, 4);
        let (report, best) = solve(&p);
        assert!(report.first_order.iter().all(|a| a.focal.is_none()));
        near(report.valid_flux, 15. / 16.);
        near(report.rms_radius_m.unwrap(), 3522.248967100797e-6);
        let best = best.unwrap();
        assert!((best * 1e3 - 365.622988687953).abs() < 1e-7);
        // A missing reference-line BFL must not disable a real common
        // minimum. Check both choices on a single verified result.
        use crate::{focus::FocusCriterion, worker::ImagingSnapshot};
        let design = Design::compile(p.clone(), 1).unwrap();
        let snapshot = ImagingSnapshot::compute(design.into(), &AtomicBool::new(false)).unwrap();
        assert_eq!(snapshot.focus_gap_m(FocusCriterion::Rms).unwrap(), best);
        assert!(snapshot.focus_gap_m(FocusCriterion::Paraxial).is_err());
        near(
            report.fields[0].combined.unwrap().spot.best.unwrap().gap_m,
            best,
        );
        for line in &report.fields[0].lines {
            no_minimum(line.metrics.unwrap());
        }
        for delta in [-100., 0., 100.] {
            p.surfaces[2].gap = best * 1e3 + delta;
            let expected = if delta == 0. {
                3516.507697612823
            } else {
                3517.312209567835
            };
            assert!((solve(&p).0.rms_radius_m.unwrap() * 1e6 - expected).abs() < 1e-7);
        }
        p.surfaces[2].gap = best * 1e3 + 100.;
        // All indices give slope zero on axis. The axial field still
        // contributes to RMS, but has no derivative in the common fit.
        p.imaging.as_mut().unwrap().fields.push(FieldSpec {
            angle_deg: 0.,
            weight: 1.,
        });
        let (pair, common) = solve(&p);
        no_minimum(pair.fields[1].combined.unwrap());
        near(common.unwrap(), best);
        near(
            pair.rms_radius_m.unwrap(),
            ((15. * 3517.312209567835_f64.powi(2) + 16. * 12_500_000.) / 31.).sqrt() * 1e-6,
        );
        assert_eq!(solve(&colored_exit(angle, 8., 4)).1, None);
    }
}

#[test]
fn dark_colors_do_not_supply_spurious_slopes() {
    let p = colored_exit(30., 2.128, 6);
    let (report, gap) = solve(&p);
    assert_eq!(gap, None);
    near(report.valid_flux, 1. / 12.);
    let field = &report.fields[0];
    assert_eq!(
        field.lines.iter().map(|l| l.valid_flux).collect::<Vec<_>>(),
        [0., 0., 1. / 3.]
    );
    near(report.rms_radius_m.unwrap(), 1767.766952966369e-6);
    no_minimum(field.combined.unwrap());
}

#[test]
fn weak_power_is_not_a_parallel_plate() {
    let cancel = AtomicBool::new(false);
    let singlet = Design::load(include_str!("../../../../../examples/singlet.json"), 1).unwrap();
    let mut p = singlet
        .verified_study_copy(2, &cancel)
        .unwrap()
        .prescription()
        .clone();
    p.surfaces[0].shape = Shape::Sphere { radius: 1e18 };
    p.surfaces[1].shape = Shape::Sphere { radius: -1e18 };
    let (report, best) = solve(&p);
    near(report.valid_flux, 1.);
    assert!((best.unwrap() / 1e15 - 1.).abs() < 1e-12);
    assert!(
        report.fields[0]
            .combined
            .unwrap()
            .spot
            .best
            .unwrap()
            .rms_radius_m
            < 1e-13
    );
}
