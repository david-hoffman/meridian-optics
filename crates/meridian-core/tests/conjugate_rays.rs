//! I39. Intersect rays from a finite object as the field and aperture shrink together.

use meridian_core::{
    Outcome, System,
    field::{Aimer, Field},
    first_order, singlet,
};

#[derive(Clone, Copy, Debug)]
struct ImageEstimate {
    gap_m: f64,
    magnification: f64,
}

fn physical_image(system: &System, object_distance_m: f64, scale: f64) -> ImageEstimate {
    // Shrink both field height and the two symmetric stop offsets together.
    let object_height_m = 1.0e-3 * scale;
    let pupil_offset_m = 5.0e-3 * scale;
    let field = Field::Finite {
        object_m: [0.0, object_height_m, -object_distance_m],
    };
    let aimer = Aimer::new(system, 0, field).unwrap();
    let negative = aimer.aim([0.0, -pupil_offset_m], 1).unwrap();
    let positive = aimer.aim([0.0, pupil_offset_m], 2).unwrap();

    fn outgoing(outcome: Outcome) -> ([f64; 3], [f64; 3]) {
        match outcome {
            Outcome::Transmitted {
                position,
                direction,
            } => (position, direction),
            failure => panic!("expected a transmitted physical ray, got {failure:?}"),
        }
    }

    let (p0, d0) = outgoing(negative.outcome);
    let (p1, d1) = outgoing(positive.outcome);
    assert!(d0[2].abs() > 0.9 && d1[2].abs() > 0.9);
    let slope0 = d0[1] / d0[2];
    let slope1 = d1[1] / d1[2];
    assert!(
        (slope0 - slope1).abs() > 1e-8,
        "ray lines do not define an image"
    );

    // Intersect the two actual outgoing meridional lines. For the virtual
    // case this is a backward extrapolation, so the signed gap stays negative.
    let image_z = (p1[1] - p0[1] + slope0 * p0[2] - slope1 * p1[2]) / (slope0 - slope1);
    let image_y = p0[1] + slope0 * (image_z - p0[2]);
    let last_vertex_m = system.surfaces().last().unwrap().vertex_z;
    ImageEstimate {
        gap_m: image_z - last_vertex_m,
        magnification: image_y / object_height_m,
    }
}

#[test]
fn finite_conjugates_match_signed_physical_ray_intersections() {
    let system = System::new(singlet().to_vec()).unwrap();
    // Exact answers from surface vergences in docs/first-order.md.
    for (distance, gap, gain) in [(0.100, 0.100, -1.), (0.025, -1.1 / 19., 40. / 19.)] {
        let image = first_order::conjugate(&system, distance).unwrap();
        assert!((image.image_gap_m - gap).abs() < 2e-14);
        assert!((image.magnification - gain).abs() < 2e-14);
        let mut previous = [0.; 2];
        for exponent in 0..=10 {
            let scale = 0.5_f64.powi(exponent);
            let estimate = physical_image(&system, distance, scale);
            assert_eq!(estimate.gap_m.signum(), gap.signum());
            assert_eq!(estimate.magnification.signum(), gain.signum());
            let errors = [
                (estimate.gap_m - gap).abs(),
                (estimate.magnification - gain).abs(),
            ];
            eprintln!("distance {distance} scale {scale} errors [m, gain] {errors:?}");
            // The leading departure from the paraxial limit is quadratic.
            // Check the rate after the first two full-aperture comparisons.
            if exponent >= 3 {
                for (now, last) in errors.into_iter().zip(previous) {
                    let ratio = now / last;
                    assert!((0.24..0.26).contains(&ratio), "error ratio {ratio}");
                }
            }
            previous = errors;
        }
        assert!(previous[0] < 5e-9 && previous[1] < 5e-8, "{previous:?}");
    }
}
