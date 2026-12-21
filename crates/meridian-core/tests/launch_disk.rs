//! W19. Continuous disk moments for an oblique plane wave in air.
use meridian_core::wavefront::{ProjectionError, Reference};
use meridian_core::{Failure, Ray, Surface, System};

const MM: f64 = 1e-3;
const TX: f64 = 0.4036661750672668;
const TY: f64 = 0.5382215667563557;

fn check_air(position: [f64; 3], direction: [f64; 3], tx: f64, ty: f64) {
    let system = System::new(vec![]).unwrap();
    let launch = Ray {
        id: 700,
        position,
        direction,
    };
    let reference = Reference::new(&system, launch, MM, 13.0 * MM, 500e-9).unwrap();
    let m = reference.project_launch_disk(MM, 16, 16).unwrap();
    assert_eq!(m.samples, 512);

    // The sphere center is (3,4,12) mm from the reference hit. Rotate
    // the unit disk to t=(3X+4Y)/5 and let u=X²+Y². The paths to the
    // observation plane are equal. In waves, the launch and sphere give
    // W = 2000 [5t/13 + sqrt(169 - 10t + u) - 13].
    // Independently expand the root through degree 30 in (u-10t)/169
    // (magnitude ≤11/169). Integrate W, its mode products and W² using
    // E[t^(2j) u^q] = binom(2j,j) / [4^j (j+q+1)], odd moments zero.
    // Subtract squared coefficients from E[W²] in 64-digit arithmetic
    // before taking each square root. Rotate the tilt back to x and y.
    for (observed, expected) in [
        (m.piston, 35.59410958274397),
        (m.tilt_x, tx),
        (m.tilt_y, ty),
        (m.defocus, 20.543735287469453),
        (m.rms, 41.16829303893053),
        (m.without_piston, 20.685446931378355),
        (m.without_tilts, 20.67450328097522),
        (m.residual, 2.32164302885638),
    ] {
        assert!(
            (observed - expected).abs() < 1e-8,
            "{observed} vs {expected}"
        );
    }
}

#[test]
fn a_quarter_turn_rotates_the_two_signed_tilts() {
    check_air([0.0; 3], [3.0, 4.0, 12.0], TX, TY);
    check_air([0.0; 3], [-4.0, 3.0, 12.0], -TY, TX);
}

#[test]
fn the_disk_is_centered_on_the_reference_launch() {
    check_air([0.003, -0.007, 0.021], [3.0, 4.0, 12.0], TX, TY);
}

#[test]
fn the_first_lost_node_rejects_the_projection() {
    let stop = |semi_diameter| {
        System::new(vec![Surface {
            vertex_z: 0.0,
            radius: None,
            semi_diameter,
            n_after: 1.0,
        }])
        .unwrap()
    };
    let ray = Ray {
        id: 700,
        position: [0.0, 0.0, -MM],
        direction: [0.0, 0.0, 1.0],
    };
    // One panel samples radii 0.45970 and 0.88807 mm in that order.
    let system = stop(0.0007);
    let reference = Reference::new(&system, ray, MM, 13.0 * MM, 500e-9).unwrap();
    assert!(matches!(
        reference.project_launch_disk(MM, 1, 4),
        Err(ProjectionError::Lost {
            id: 4,
            surface: 0,
            reason: Failure::Clipped
        })
    ));

    // Passing the sampled nodes alone says nothing about the unsampled rim.
    let system = stop(0.00095);
    let reference = Reference::new(&system, ray, MM, 13.0 * MM, 500e-9).unwrap();
    assert_eq!(reference.project_launch_disk(MM, 1, 4).unwrap().samples, 8);
    assert!(reference.sample(8, [MM, 0.0]).unwrap().phase.is_none());
}
