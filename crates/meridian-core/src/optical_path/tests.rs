use super::trace;
use crate::{Outcome, Ray, Surface, System, singlet};

const MM: f64 = 1e-3;
const BFL_MM: f64 = 2900.0 / 59.0;

fn near_mm(actual_m: f64, expected_mm: f64) {
    let expected_m = expected_mm * MM;
    assert!(
        (actual_m - expected_m).abs() <= 1e-12,
        "{actual_m} vs {expected_m} m"
    );
}

fn point_mm(actual_m: [f64; 3], expected_mm: [f64; 3]) {
    for (actual, expected) in actual_m.into_iter().zip(expected_mm) {
        near_mm(actual, expected);
    }
}

#[test]
fn skew_singlet_follows_three_oblique_segments() {
    let system = System::new(singlet().to_vec()).unwrap();
    let launch = Ray {
        id: 741,
        position: [0.001, 0.002, -0.001],
        direction: [0.025, -0.015, 1.0],
    };
    let result = trace(&system, launch, BFL_MM * MM).unwrap();
    assert_eq!(result.ray.id, launch.id);
    assert!(matches!(result.ray.outcome, Outcome::Transmitted { .. }));
    let path = &result.ray.path;
    assert_eq!(path.len(), 2);
    assert_eq!([path[0].surface, path[1].surface], [0, 1]);

    // Independent 68-digit decimal calculation in mm. For each unit ray
    // p + t*d, set q = p - center and b = q·d. Use the vertex cap root
    // t = -b - sign(R)*sqrt(b² - q·q + R²), centers z = 50 and -45.
    // Preserve tangential n*d and reconstruct the forward normal component.
    point_mm(
        path[0].position,
        [1.026248232660348, 1.984251060403791, 0.04992930641391032],
    );
    point_mm(
        path[1].position,
        [1.074376032395356, 1.870276813457029, 4.953456144515761],
    );
    let arrival = result.detector.unwrap();
    point_mm(
        arrival.position_m,
        [1.268654614675675, -0.7711224885199263, 5.0 + BFL_MM],
    );
    let air_in = 1.050375431587674;
    let glass = 4.905087345405742;
    let air_out = 49.27032392978729;
    near_mm(arrival.optical_path_m, air_in + 1.5 * glass + air_out);
}

#[test]
fn final_segment_uses_the_image_medium() {
    let system = System::new(vec![Surface {
        vertex_z: 0.0,
        radius: None,
        semi_diameter: 0.002,
        n_after: 1.5,
    }])
    .unwrap();
    let launch = Ray {
        id: 19,
        position: [0.0, 0.0, -0.003],
        direction: [3.0, 4.0, 12.0],
    };
    let result = trace(&system, launch, 0.012).unwrap();
    point_mm(result.ray.path[0].position, [0.75, 1.0, 0.0]);
    // Snell takes (3,4,12)/13 to (6,8,sqrt(1421))/39.
    let z = 1421_f64.sqrt();
    let arrival = result.detector.unwrap();
    point_mm(arrival.position_m, [0.75 + 72.0 / z, 1.0 + 96.0 / z, 12.0]);
    near_mm(
        arrival.optical_path_m,
        3.0 * 13.0 / 12.0 + 1.5 * 12.0 * 39.0 / z,
    );
}

#[test]
fn marginal_singlet_preserves_path_length_under_reflection_and_rotation() {
    let system = System::new(singlet().to_vec()).unwrap();
    // docs/optics.md, h = 5 mm. The marginal ray crosses the axis before the detector.
    for [x, y] in [[0.0, 1.0], [0.0, -1.0], [-0.6, 0.8]] {
        let launch = Ray {
            id: 5,
            position: [0.005 * x, 0.005 * y, -0.001],
            direction: [0.0, 0.0, 1.0],
        };
        let arrival = trace(&system, launch, BFL_MM * MM)
            .unwrap()
            .detector
            .unwrap();
        let h = -0.078974677781458;
        point_mm(arrival.position_m, [h * x, h * y, 5.0 + BFL_MM]);
        near_mm(arrival.optical_path_m, 57.65842275505318);
    }
}

#[test]
fn axial_singlet_counts_launch_glass_and_rear_gap() {
    let system = System::new(singlet().to_vec()).unwrap();
    let launch = Ray {
        id: 0,
        position: [0.0, 0.0, -0.001],
        direction: [0.0, 0.0, 1.0],
    };
    let arrival = trace(&system, launch, BFL_MM * MM)
        .unwrap()
        .detector
        .unwrap();
    point_mm(arrival.position_m, [0.0, 0.0, 5.0 + BFL_MM]);
    near_mm(arrival.optical_path_m, 1.0 + 1.5 * 5.0 + BFL_MM);
}

#[test]
fn empty_air_gap_starts_at_launch() {
    let system = System::new(vec![]).unwrap();
    let launch = Ray {
        id: 73,
        position: [0.0005, -0.005, -0.007],
        direction: [-3.0, 4.0, 12.0],
    };
    let result = trace(&system, launch, 0.012).unwrap();
    assert_eq!(result.ray.id, launch.id);
    assert!(result.ray.path.is_empty());
    let arrival = result.detector.unwrap();
    point_mm(arrival.position_m, [-2.5, -1.0, 5.0]);
    near_mm(arrival.optical_path_m, 13.0);
}
