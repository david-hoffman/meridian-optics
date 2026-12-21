use meridian_core::{Backend, Cpu, Paths, Surface, System, singlet, spot};
use std::sync::atomic::AtomicBool;

fn rim_solid_angle(object_z: f64, surface: Surface, disk_radius: f64) -> f64 {
    let sag = surface.radius.map_or(0., |r| {
        r - r.signum() * (r * r - disk_radius * disk_radius).sqrt()
    });
    let axial = surface.vertex_z + sag - object_z;
    2.0 * std::f64::consts::PI * (1.0 - axial / axial.hypot(disk_radius))
}

fn total_weight(system: &System, object: [f64; 3], disk_radius: f64, rings: usize) -> f64 {
    let pupil = spot::point_source(system, object, disk_radius, rings, 16).unwrap();
    assert_eq!(pupil.rays.len(), rings * 16);
    assert_eq!(pupil.weights.len(), pupil.rays.len());
    assert!(pupil.weights.iter().all(|w| w.is_finite() && *w > 0.0));
    pupil.weights.iter().sum()
}

fn sphere_hit(surface: Surface, ray: meridian_core::Ray) -> [f64; 3] {
    let radius = surface.radius.unwrap();
    let center_z = surface.vertex_z + radius;
    let v = [ray.position[0], ray.position[1], ray.position[2] - center_z];
    let dot = v[0] * ray.direction[0] + v[1] * ray.direction[1] + v[2] * ray.direction[2];
    let c = v[0] * v[0] + v[1] * v[1] + v[2] * v[2] - radius * radius;
    assert!(radius > 0.);
    let root = -dot - (dot * dot - c).sqrt();
    std::array::from_fn(|axis| ray.position[axis] + root * ray.direction[axis])
}

#[test]
fn axial_plane_and_signed_spheres_integrate_the_rim_cone() {
    for curvature in [None, Some(0.05), Some(-0.05)] {
        let surface = Surface {
            vertex_z: 0.0,
            radius: curvature,
            semi_diameter: 0.01,
            n_after: 1.5,
        };
        let system = System::new(vec![surface]).unwrap();
        let object_z = -0.1;
        let expected = rim_solid_angle(object_z, surface, surface.semi_diameter);
        let errors: Vec<_> = [8, 16, 32, 64]
            .into_iter()
            .map(|rings| {
                (total_weight(&system, [0.0, 0.0, object_z], surface.semi_diameter, rings)
                    - expected)
                    .abs()
            })
            .collect();
        assert!(
            errors[3] < errors[2] && errors[2] < errors[1],
            "{curvature:?}: {errors:?}"
        );
        assert!(errors[3] < expected * 2e-6, "{curvature:?}: {errors:?}");
    }
}

#[test]
fn plane_point_source_has_the_small_angle_disk_limit() {
    let surface = Surface {
        vertex_z: 0.0,
        radius: None,
        semi_diameter: 0.01,
        n_after: 1.0,
    };
    let system = System::new(vec![surface]).unwrap();
    let distance = 10.0;
    let radius = 0.01;
    let solid_angle = total_weight(&system, [0.0, 0.0, -distance], radius, 64);
    let small_angle = std::f64::consts::PI * (radius / distance).powi(2);
    assert!((solid_angle / small_angle - 1.0).abs() < 2e-6);
}

#[test]
fn points_are_ordered_and_batch_rays_hit_the_front_cap() {
    let system = System::new(singlet().to_vec()).unwrap();
    let object = [0.0, 0.0, -0.1];
    let pupil = spot::point_source(&system, object, 0.005, 4, 8).unwrap();
    assert_eq!(pupil.rays.len(), 32);
    assert_eq!(pupil.weights.len(), 32);
    for (i, ray) in pupil.rays.iter().enumerate() {
        assert_eq!(ray.id, i as u64);
        assert_eq!(ray.position, object);
    }
    // Disk order is ring-major, with each ring starting on the +x meridian.
    assert!(pupil.rays[0].direction[0] > 0.0);
    assert!(pupil.rays[0].direction[1].abs() < 1e-15);
    assert!(pupil.rays[8].direction[0] > pupil.rays[0].direction[0]);
    assert!(pupil.rays[1].direction[1] > 0.0);

    let results = Cpu
        .trace_batch(&system, &pupil.rays, Paths::All, &AtomicBool::new(false))
        .unwrap();
    let front = system.surfaces()[0];
    for (ray, result) in pupil.rays.iter().zip(&results) {
        assert_eq!(result.id, ray.id);
        let first = result.path.first().unwrap();
        assert_eq!(first.surface, 0);
        let radial = first.position[0].hypot(first.position[1]);
        let i = ray.id as usize;
        let target_radius = 0.005 * ((i / 8) as f64 / 4. + 0.125).sqrt();
        let angle = std::f64::consts::TAU * (i % 8) as f64 / 8.;
        assert!((first.position[0] - target_radius * angle.cos()).abs() < 1e-14);
        assert!((first.position[1] - target_radius * angle.sin()).abs() < 1e-14);
        assert!((first.position[2] - front.z_at(radial)).abs() < 2e-12);
        let expected = sphere_hit(front, *ray);
        assert!(
            first
                .position
                .iter()
                .zip(expected)
                .all(|(actual, expected)| (*actual - expected).abs() < 2e-12)
        );
        assert!(matches!(
            result.outcome,
            meridian_core::Outcome::Transmitted { .. }
        ));
    }

    let analysis =
        spot::analyze(&results, &pupil.weights, system.surfaces()[1].vertex_z, 0.1).unwrap();
    let total: f64 = pupil.weights.iter().sum();
    assert_eq!(analysis.transmitted, pupil.rays.len());
    assert!((analysis.total_flux - total).abs() < total * 1e-14);
    assert!((analysis.valid_flux - total).abs() < total * 1e-14);
    assert!(analysis.current.is_some());
}

#[test]
fn accepted_extreme_directions_must_reach_the_disk_in_the_batch_tracer() {
    let system = System::new(vec![Surface {
        vertex_z: 0.,
        radius: None,
        semi_diameter: 1.,
        n_after: 1.,
    }])
    .unwrap();
    // With a large transverse offset, normalizing a direction directly
    // and using the batch backend's scaled normalization can disagree.
    let result = spot::point_source(&system, [6500., 0., -15165.], 1., 1, 4);
    if result == Err(spot::SpotError::Numerical) {
        return;
    }
    let rays = result.unwrap().rays;
    let disk = spot::disk(1., 0., 1, 4).unwrap();
    for (output, target) in system.trace(&rays).into_iter().zip(disk.rays) {
        let meridian_core::Outcome::Transmitted { position, .. } = output.outcome else {
            panic!("accepted ray missed the entrance");
        };
        let dx = position[0] - target.position[0];
        let dy = position[1] - target.position[1];
        assert!(dx.hypot(dy) <= 2e-12);
    }
}
