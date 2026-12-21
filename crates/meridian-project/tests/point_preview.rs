//! I41. Compare the saved-design job with the independent I40 rim integrals.
use meridian_project::{
    Design,
    job::PointSource,
    schema::{LengthUnit, Medium, Shape},
};
use std::sync::atomic::AtomicBool;

const SINGLET: &str = include_str!("../../../examples/singlet.json");
const OBJECT: PointSource = PointSource {
    distance_m: 0.100,
    height_m: 0.,
    radius_m: 0.005,
};

#[test]
fn both_field_signs_and_all_file_units_match_the_spherical_rim_integral() {
    let cancel = AtomicBool::new(false);
    for unit in [LengthUnit::M, LengthUnit::Mm, LengthUnit::Um] {
        let mut p = Design::load(SINGLET, 1).unwrap().prescription().clone();
        p.surfaces[1].gap = 100.;
        let scale = p.units.length.metres() / unit.metres();
        p.units.length = unit;
        p.object.beam_diameter *= scale;
        p.object.launch_z *= scale;
        for row in &mut p.surfaces {
            row.semi_diameter *= scale;
            row.gap *= scale;
            if let Shape::Sphere { radius } = &mut row.shape {
                *radius *= scale;
            }
        }
        let design = Design::compile(p, 37).unwrap();
        let original = design.analyze(&[], &cancel).unwrap();
        for sign in [-1., 1.] {
            let point = PointSource {
                height_m: sign * 0.005,
                ..OBJECT
            };
            let report = design.preview_point_source(point, &cancel).unwrap();
            assert_eq!(report.revision, 37);
            assert_eq!(report.source, point);
            assert!(report.failures.is_empty());
            assert_eq!(report.spot.transmitted, 2048);
            assert_eq!(report.spot.valid_flux, report.spot.total_flux);
            let image = report.conjugate.unwrap();
            assert!((image.image_gap_m - 0.1).abs() < 1e-14);
            assert!((image.magnification + 1.).abs() < 1e-14);
            let saved = report.spot.current.unwrap();
            let best = report.spot.best.unwrap();
            // Limits from docs/point-source.md at 128 radial samples.
            assert!((report.spot.total_flux - 0.007771321994639896).abs() < 5e-12);
            assert!((saved.centroid_m[1] + sign * 0.00499824181534432).abs() < 2e-11);
            assert!((saved.rms_radius_m - 0.000078311444748354).abs() < 1.2e-9);
            assert!((best.gap_m - 0.09789966424062612).abs() < 2.8e-8);
            assert!((best.rms_radius_m - 0.00002039077914781).abs() < 4e-10);
        }
        let after = design.analyze(&[], &cancel).unwrap();
        assert_eq!(original.report.spot, after.report.spot);
        assert_eq!(original.results, after.results);
    }
}

#[test]
fn virtual_and_infinite_conjugates_do_not_replace_a_real_detector() {
    let cancel = AtomicBool::new(false);
    let design = Design::load(SINGLET, 1).unwrap();
    let preview = |distance_m| {
        design
            .preview_point_source(
                PointSource {
                    distance_m,
                    ..OBJECT
                },
                &cancel,
            )
            .unwrap()
    };
    let near = preview(0.025);
    assert!(near.conjugate.unwrap().image_gap_m < 0.);
    assert!(near.spot.best.is_none());
    let focal = preview(2.9 / 59.);
    assert_eq!(
        focal.conjugate,
        Err(meridian_core::first_order::ConjugateError::UnresolvedDirection)
    );
    for report in [near, focal] {
        assert_eq!(report.spot.current.unwrap().gap_m, design.gap_m());
    }
}

#[test]
fn cancelled_or_numerically_unresolved_rays_cannot_be_reported_as_dark() {
    let design = Design::load(SINGLET, 1).unwrap();
    let error = design
        .preview_point_source(OBJECT, &AtomicBool::new(true))
        .unwrap_err();
    assert!(error.is::<meridian_core::Cancelled>());
    let mut p = design.prescription().clone();
    p.surfaces[0].medium = Medium::Constant { index: 1e-220 };
    let extreme = Design::compile(p, 2).unwrap();
    let error = extreme
        .preview_point_source(OBJECT, &AtomicBool::new(false))
        .unwrap_err();
    assert!(error.to_string().contains("unresolved"), "{error}");
}

#[test]
fn grazing_at_a_later_face_is_not_evidence_of_a_dark_disk() {
    // The four midpoint rays make sin(theta) = 1/sqrt(3) with +z.
    // The sphere centre lies 300 + g mm from the object. All four
    // rays intersect for g < 200 sqrt(3) - 300 = 46.41016151377546 mm.
    let mut p = Design::load(SINGLET, 1).unwrap().prescription().clone();
    p.surfaces[0].shape = Shape::Plane {};
    p.surfaces[0].medium = Medium::Constant { index: 1. };
    p.surfaces[0].semi_diameter = 100.;
    p.surfaces[1].shape = Shape::Sphere { radius: 200. };
    p.surfaces[1].semi_diameter = 200.;
    p.surfaces[1].gap = 400.;
    p.analysis.rings = 1;
    p.analysis.azimuths = 4;
    let mut preview = |gap, aperture| {
        p.surfaces[1].semi_diameter = aperture;
        p.surfaces[0].gap = gap;
        Design::compile(p.clone(), 1).unwrap().preview_point_source(
            PointSource {
                radius_m: 0.1,
                ..OBJECT
            },
            &AtomicBool::new(false),
        )
    };
    assert_eq!(
        preview(46.41016151377, 163.299315)
            .unwrap()
            .spot
            .transmitted,
        4
    );
    // At q = 300 + g the true radius is (q√2 − √(120000 − q²))/3
    // ≈ 163.299305589 mm. Using the double root would report a
    // spurious clip for the smaller of the two apertures.
    for aperture in [200., 163.299315] {
        let error = preview(46.410161513774, aperture).unwrap_err().to_string();
        assert!(
            error.contains("rear") && error.contains("grazing"),
            "{error}"
        );
    }
    let beyond = preview(46.4101615138, 200.).unwrap();
    assert_eq!(beyond.failures["rear"]["miss"], 4);
    assert!(beyond.spot.current.is_none());
}
