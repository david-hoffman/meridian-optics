//! W16 integration controls for well-conditioned W04 rays. This is not a
//! rule for rounding an arbitrary contact or accepting a near-critical ray.
use super::evaluate;
use super::intersection::{
    ApertureContact,
    asphere::{self, Search},
    segment_with_aperture,
};
use crate::{Failure, Outcome, Ray, Surface, Vector, advance, dot, refract, unit};

const AXIAL: Vector = [0., 0., 0.008];

fn close(value: f64, expected: f64) {
    // Absolute W04 budgets in metres or dimensionless components.
    assert!(
        (value - expected).abs() <= 1e-12,
        "{value} versus {expected}"
    );
}

fn components(actual: Vector, expected: Vector) {
    for (x, y) in actual.into_iter().zip(expected) {
        close(x, y);
    }
}

fn length(a: Vector, b: Vector) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

fn detector(hit: Vector, direction: Vector, z: f64) -> Vector {
    let distance = (z - hit[2]) / direction[2];
    assert!(distance > 0.);
    advance(hit, direction, distance)
}

struct Face {
    radius: f64,
    k: f64,
    even: [f64; 2],
}

impl Face {
    fn ellipsoid() -> Self {
        Self {
            radius: 0.005,
            k: -16. / 25.,
            even: [0.; 2],
        }
    }

    fn contact(&self, p: Vector, d: Vector, a: f64) -> ApertureContact {
        let result =
            asphere::segment_with_aperture(Some(self.radius), self.k, self.even, a, p, d, 256)
                .unwrap();
        let Search::Hit(hit) = result else {
            panic!("expected a resolved hit, got {result:?}")
        };
        if self.even == [0.; 2] {
            let pure = segment_with_aperture(self.radius, self.k, a, p, d).unwrap();
            assert_eq!(pure, Some(hit));
        }
        hit
    }

    fn bounds(&self, p: Vector, d: Vector) -> [(Vector, Vector); 2] {
        self.reconstruct(p, d, self.contact(p, d, 0.006))
    }

    // Check each bound as a separate reconstruction. Neither endpoint
    // is assumed to equal the root of the surface equation.
    fn reconstruct(&self, p: Vector, d: Vector, hit: ApertureContact) -> [(Vector, Vector); 2] {
        assert!(!hit.clipped && !hit.contact.grazing);
        [hit.contact.lower, hit.contact.upper].map(|t| {
            let [x, y, z] = advance(p, d, t);
            let point = evaluate(Some(self.radius), self.k, &self.even, [x, y]).unwrap();
            close(z, point.sag_m);
            close(dot(point.normal, point.normal), 1.);
            ([x, y, z], point.normal)
        })
    }
}

fn transmit(normal: Vector, delta: Vector, ratio: f64) -> Result<Vector, Failure> {
    let incoming = unit(delta).unwrap();
    assert!(dot(incoming, normal) < 0.);
    let outgoing = refract(incoming, normal, ratio)?;
    close(dot(outgoing, outgoing), 1.);
    assert!(dot(outgoing, normal) < 0.);
    Ok(outgoing)
}

#[test]
fn equal_optical_path_and_exact_focus_at_sixty_one_radii() {
    let face = Face::ellipsoid();
    for i in 0..=60 {
        let h = f64::from(i) / 10000.;
        let launch = [0., h, -0.001];
        for (hit, normal) in face.bounds(launch, AXIAL) {
            let outgoing = transmit(normal, AXIAL, 1. / 1.25).unwrap();
            let focus = detector(hit, outgoing, 0.025);
            components(focus, [0., 0., 0.025]);
            close(length(launch, hit) + 1.25 * length(hit, focus), 0.03225);
        }
    }
}

#[test]
fn exact_off_axis_height_and_total_internal_reflection() {
    let face = Face::ellipsoid();
    for (hit, normal) in face.bounds([0.003, 0.004, -0.001], AXIAL) {
        components(hit, [0.003, 0.004, 0.025 / 9.]);
        components(normal, [3., 4., -4.].map(|x| x / 41_f64.sqrt()));
        let outgoing = transmit(normal, AXIAL, 1. / 1.25).unwrap();
        components(outgoing, [-27., -36., 200.].map(|x| x / 205.));
        components(detector(hit, outgoing, 0.025), [0., 0., 0.025]);
        // Use the same geometry from glass into air. The transmitted
        // normal radicand 1 - (3/2)² (25/41) is strictly negative.
        assert_eq!(
            transmit(normal, AXIAL, 1.5),
            Err(Failure::TotalInternalReflection)
        );
    }
}

#[test]
fn polynomial_images_match_the_independent_reference() {
    // data/validation/conic-reference.json, converted from mm to m.
    // A4 and A6 acquire factors of 10^9 and 10^15, respectively.
    // OPL and the bracket for the binary64 inputs were calculated
    // independently at 105 decimal digits. See docs/conics.md, W16.
    for (face, launch, delta, bracket, position, n, direction, image, optical_path) in [
        (
            Face {
                radius: 0.020,
                k: -1.,
                even: [1e5, -8e8],
            },
            [0.003, 0.004, -0.001],
            [0., 0., 0.003],
            [0.5583333333333332, 0.5583333333333333],
            [0.003, 0.004, 0.000675],
            [0.1644515877827608, 0.21926878371034773, -0.9617051917120515],
            [
                -0.05624695831935855,
                -0.0749959444258114,
                0.9955962474816289,
            ],
            [0.0013432620835127992, 0.001791016111350399, 0.030],
            0.045857066888326,
        ),
        (
            Face {
                radius: -0.030,
                k: 0.5,
                even: [3e3, -1e7],
            },
            [0.003, 0.004, -0.003],
            [0.00015, -0.00009, 0.003],
            [0.8592081320949501, 0.8592081320949502],
            [
                0.0031288812198142425,
                0.003922671268111454,
                -0.0004223756037151495,
            ],
            [
                -0.10424153392379372,
                -0.13068737396525626,
                -0.9859282493626399,
            ],
            [0.06836152561251966, 0.02401954075133126, 0.9973714270411119],
            [0.005214082332098904, 0.004655328601933011, 0.030],
            0.048335833327094,
        ),
    ] {
        let first = face.contact(launch, delta, 0.006);
        assert_eq!([first.contact.lower, first.contact.upper], bracket);
        for (hit, normal) in face.reconstruct(launch, delta, first) {
            components(hit, position);
            components(normal, n);
            let outgoing = transmit(normal, delta, 1. / 1.5).unwrap();
            components(outgoing, direction);
            let sensor = detector(hit, outgoing, 0.030);
            components(sensor, image);
            // The skew ray travels farther than its axial advance.
            close(
                length(launch, hit) + 1.5 * length(hit, sensor),
                optical_path,
            );
        }
    }
}

#[test]
fn both_sphere_signs_match_the_product_trace() {
    let ray = Ray {
        id: 7,
        position: [0.003, 0., -0.012],
        direction: [0., 0., 0.024],
    };
    for radius in [0.005_f64, -0.005] {
        let face = Face {
            radius,
            k: 0.,
            even: [0.; 2],
        };
        let surface = Surface {
            vertex_z: 0.,
            radius: Some(radius),
            semi_diameter: 0.004,
            n_after: 1.5,
        };
        let hit = face.contact(ray.position, ray.direction, surface.semi_diameter);
        assert!(!hit.clipped && !hit.contact.grazing);
        let mut path = vec![];
        let outcome = crate::batch::trace_one(&[surface], ray, Some(&mut path));
        let Outcome::Transmitted {
            position,
            direction,
        } = outcome
        else {
            panic!("unexpected failure {outcome:?}")
        };
        assert_eq!(path.len(), 1);
        assert_eq!(path[0].surface, 0);
        assert_eq!(path[0].position, position);
        assert_eq!(path[0].direction, Some(direction));
        components(position, [0.003, 0., 0.001 * radius.signum()]);
        for t in [hit.contact.lower, hit.contact.upper] {
            let q = advance(ray.position, ray.direction, t);
            components(q, position);
            let point = evaluate(Some(radius), 0., &face.even, [q[0], q[1]]).unwrap();
            components(
                transmit(point.normal, ray.direction, 1. / 1.5).unwrap(),
                direction,
            );
        }
    }
}

#[test]
fn surface_grazing_at_the_clear_edge_and_outside_it() {
    for (a, reason) in [(0.005, Failure::Grazing), (0.004, Failure::Clipped)] {
        let ray = Ray {
            id: 11,
            position: [0.005, 0., -0.005],
            direction: [0., 0., 0.020],
        };
        let face = Face {
            radius: 0.005,
            k: 0.,
            even: [0.; 2],
        };
        let hit = face.contact(ray.position, ray.direction, a);
        assert!(hit.contact.grazing);
        assert_eq!(hit.clipped, reason == Failure::Clipped);
        let s = Surface {
            vertex_z: 0.,
            radius: Some(face.radius),
            semi_diameter: a,
            n_after: 1.5,
        };
        let mut path = vec![];
        assert_eq!(
            crate::batch::trace_one(&[s], ray, Some(&mut path)),
            Outcome::Failed { surface: 0, reason }
        );
        assert_eq!(path.len(), 1);
        components(path[0].position, [0.005, 0., 0.005]);
        assert_eq!(path[0].direction, None);
    }
}
