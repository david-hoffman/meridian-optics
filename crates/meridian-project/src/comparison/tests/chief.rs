use super::*;

#[test]
fn chief_angles_predict_the_intercepts_at_another_detector() {
    // Signed meridional Snell calculation in docs/imaging.md. Each
    // row is [F, d, C] in degrees, at +3° and +6° respectively.
    for (example, three, six) in [
        (
            CROWN,
            [2.929390560392, 2.929996285320, 2.930266101896],
            [5.857672069337, 5.858890907087, 5.859433837757],
        ),
        (
            ACHROMAT,
            [2.974947475859, 2.974007275789, 2.973668140452],
            [5.949291666435, 5.947402657833, 5.946721473610],
        ),
    ] {
        let original = Design::load(example, 1).unwrap();
        let shift_m = 0.1e-3;
        let trial = original
            .trial_detector(original.gap_m() + shift_m, 2)
            .unwrap();
        let cancel = AtomicBool::new(false);
        let a = original.compare(&cancel).unwrap();
        let b = trial.compare(&cancel).unwrap();
        for (i, row) in [three.map(|v| -v), [0.; 3], three, six]
            .into_iter()
            .enumerate()
        {
            for (j, expected) in row.into_iter().enumerate() {
                let before = &a.fields[i].lines[j];
                let after = &b.fields[i].lines[j];
                let angle = before.chief_image_angle_rad().unwrap();
                assert!((angle.to_degrees() - expected).abs() < 1e-10);
                assert_eq!(after.chief_image_angle_rad(), Some(angle));
                let dy = after.chief.sensor_m.unwrap()[1] - before.chief.sensor_m.unwrap()[1];
                assert!((dy - shift_m * angle.tan()).abs() < 1e-16);
            }
        }
    }
}

#[test]
fn a_paraxially_telecentric_lens_can_have_nonzero_chief_angles() {
    // The stop lies 40 mm before a 20 mm sphere into index 1.5.
    // Paraxial D = 1 - 40 * 0.5 / 20 = 0. At finite angle the
    // direction after the curved face follows the exact Snell triangle.
    let mut p = Design::load(CROWN, 1).unwrap().prescription().clone();
    p.object.beam_diameter = 2.;
    p.surfaces[0].semi_diameter = 1.;
    p.surfaces[0].gap = 40.;
    p.surfaces[1].shape = Shape::Sphere { radius: 20. };
    p.surfaces[1].medium = Medium::Constant { index: 1.5 };
    p.surfaces[1].gap = 5.;
    p.surfaces[2].shape = Shape::Plane {};
    p.surfaces[2].gap = 40.;
    let d = Design::compile(p, 2).unwrap();
    let report = d.compare(&AtomicBool::new(false)).unwrap();
    near(report.first_order[0].matrix[1][1], 0.);
    for (i, setting) in d.imaging().unwrap().fields.iter().enumerate() {
        let theta = setting.angle_deg.to_radians();
        let inside = theta - (3. * theta.sin()).asin() + (2. * theta.sin()).asin();
        let expected = (1.5 * inside.sin()).asin();
        for line in &report.fields[i].lines {
            near(line.chief_image_angle_rad().unwrap(), expected);
        }
    }
    let edge = report.fields[3].lines[0].chief_image_angle_rad().unwrap();
    near(edge.to_degrees(), -0.312517927602);
}
