//! Solid-angle quadrature for a point illuminating the first surface.

use super::{CHECK_INTERVAL, Pupil, SpotError, Sum, disk_checked};
use crate::{Surface, System, batch::incident_direction, cap_profile, intersect, radial_distance};
use std::f64::consts::PI;

/// Sample the directions from a point in air to a centered disk on the
/// first surface. All coordinates and the projected radius are in metres.
/// Weights are solid angles in sr, before transmission losses. Multiply by
/// radiant intensity in W/sr for incident power. No normalization is applied.
///
/// The entire selected disk must face the source. For concave entrances
/// the full clear face is checked for possible obstruction. A stop behind
/// the entrance is handled only by tracing the rays and testing apertures.
/// Refine both sample counts before interpreting the power or focus.
pub fn point_source(
    system: &System,
    object_m: [f64; 3],
    radius_m: f64,
    rings: usize,
    azimuths: usize,
) -> Result<Pupil, SpotError> {
    point_source_checked(system, object_m, radius_m, rings, azimuths, || Ok(()))
}

/// Generate a [point_source] with cancellation checks during both the
/// projected disk sampling and the conversion to incident directions.
pub fn point_source_checked<E: From<SpotError>>(
    system: &System,
    object_m: [f64; 3],
    radius_m: f64,
    rings: usize,
    azimuths: usize,
    mut check: impl FnMut() -> Result<(), E>,
) -> Result<Pupil, E> {
    let [ox, oy, oz] = object_m;
    let &first = system
        .surfaces()
        .first()
        .ok_or(SpotError::InvalidPointSource)?;
    if !(object_m.into_iter().all(f64::is_finite)
        && radius_m > 0.
        && radius_m <= first.semi_diameter)
        || system
            .surfaces()
            .iter()
            .any(|s| oz >= s.vertex_z.min(s.z_at(s.semi_diameter)))
    {
        return Err(SpotError::InvalidPointSource.into());
    }
    let distance = first.vertex_z - oz;
    // A subnormal length can lose the ring position or the projected
    // distance even when the resulting dimensionless weight looks valid.
    if !radius_m.is_normal() || !distance.is_normal() {
        return Err(SpotError::Numerical.into());
    }
    visible(first, radius_m, distance, radial_distance(ox, oy))?;
    let mut pupil = disk_checked(radius_m, first.vertex_z, rings, azimuths, &mut check)?;
    let mut total = Sum::default();
    for (i, (ray, weight)) in pupil.rays.iter_mut().zip(&mut pupil.weights).enumerate() {
        if i.is_multiple_of(CHECK_INTERVAL) {
            check()?;
        }
        let [x, y, _] = ray.position;
        let rho = radial_distance(x, y);
        if !rho.is_normal() {
            return Err(SpotError::Numerical.into());
        }
        let (sag, zx, zy) = match first.radius {
            None => (0., 0., 0.),
            Some(r) => {
                let (sag, cos) = cap_profile(r, rho);
                (sag, (x / r) / cos, (y / r) / cos)
            }
        };
        let delta = [x - ox, y - oy, distance + sag];
        let [dx, dy, dz] = delta;
        let length = dx.hypot(dy).hypot(dz);
        // dΩ/dxdy = dot(delta, [-zx, -zy, 1]) / length³.
        // Form dimensionless ratios before the square to avoid cubing a length.
        let projection = (-dx).mul_add(zx, (-dy).mul_add(zy, dz));
        if !length.is_normal() || !dz.is_normal() || !projection.is_normal() {
            return Err(SpotError::Numerical.into());
        }
        *weight *= PI * (radius_m / length).powi(2) * (projection / length);
        if !weight.is_normal() || *weight <= 0. || dz <= 0. {
            return Err(SpotError::Numerical.into());
        }
        // Even the full forward hemisphere subtends only 2π sr.
        // A single coarse sample near the object projection can
        // already exceed that. Do not rescale an impossible estimate.
        total.add(*weight);
        if total.value > 2. * PI {
            return Err(SpotError::UnresolvedSolidAngle.into());
        }
        ray.position = object_m;
        ray.direction = delta.map(|v| v / length);

        // Require the direction as normalized by the batch tracer to
        // resolve the requested cap point, even at extreme aspect ratios.
        let direction = incident_direction(*ray).ok_or(SpotError::Numerical)?;
        let hit = intersect(first, object_m, direction).map_err(|_| SpotError::Numerical)?;
        let [hx, hy, _] = hit.position;
        if hit.grazing
            || radial_distance(hx - x, hy - y) > 2e-12 * radius_m
            || radial_distance(hx, hy) > radius_m
        {
            return Err(SpotError::Numerical.into());
        }
    }
    check()?;
    Ok(pupil)
}

// Check support at the analytic worst azimuth and radius, even when the
// midpoint grid misses the horizon. See docs/point-source.md.
fn visible(first: Surface, radius: f64, distance: f64, lateral: f64) -> Result<(), SpotError> {
    if !distance.is_finite() || !lateral.is_finite() {
        return Err(SpotError::Numerical);
    }
    let Some(r) = first.radius else { return Ok(()) };
    let a = if r > 0. { radius } else { first.semi_diameter };
    let (sag, cos) = cap_profile(r, a);
    if cos == 0. {
        return Err(SpotError::UnresolvedVisibility);
    }
    let limit = if r > 0. {
        (sag + (a / r) * lateral) / cos
    } else {
        // The minimum can be inside the disk. Bounding it at the
        // edge with the nonnegative excess is conservative for b < a.
        -sag + ((a / -r) / cos) * (lateral - a).max(0.)
    };
    if !limit.is_finite() || distance - limit <= f64::EPSILON.sqrt() * distance {
        return Err(SpotError::UnresolvedVisibility);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SpotError::*, *};
    use crate::{singlet, spot};

    #[test]
    fn a_coarse_grid_can_miss_the_hidden_rim() {
        let lens = System::new(singlet().into()).unwrap();
        let front = lens.surfaces()[0];
        let a = 0.005;
        let r = 0.050;
        // A point .2 mm before the vertex sees the single midpoint
        // ring, but a line to the true edge crosses the sphere twice.
        let d = 0.0002;
        visible(front, a / 2_f64.sqrt(), d, 0.).unwrap();
        let z = front.z_at(a);
        let earlier = d * (2. * r + d) / (a * a + (z + d).powi(2));
        assert!(earlier > 0. && earlier < 1.);
        let sample = |b, distance: f64| point_source(&lens, [0., b, -distance], a, 1, 8);
        assert_eq!(sample(0., d), Err(UnresolvedVisibility));
        for b in [0., 0.005, -0.005_f64] {
            let touching = (r * r + a * b.abs()) / (r * r - a * a).sqrt() - r;
            for distance in [touching.next_down(), touching, touching.next_up()] {
                assert_eq!(sample(b, distance), Err(UnresolvedVisibility));
            }
            sample(b, touching + 1e-6).unwrap();
        }
    }

    #[test]
    fn concave_outer_cap_can_block_a_smaller_selected_disk() {
        let mut sphere = singlet()[0];
        sphere.radius = Some(-0.050);
        let system = System::new(vec![sphere]).unwrap();
        // Object before the edge and 25 mm off axis. Checking only
        // the 1 mm selected disk would miss the back-facing outer cap.
        let object = [0.025, 0., -0.002];
        // Along the segment from the object to the vertex, one
        // quadratic root is 1. The other falls on the clear annulus.
        let (b, d, r) = (0.025, 0.002, 0.050);
        let earlier = (b * b + d * d - 2. * r * d) / (b * b + d * d);
        assert!(earlier > 0. && earlier < 1.);
        assert!((0.001..0.010).contains(&(b * (1. - earlier))));
        assert_eq!(
            point_source(&system, object, 0.001, 1, 8),
            Err(UnresolvedVisibility)
        );
        point_source(&system, [0.025, 0., -0.006], 0.001, 1, 8).unwrap();
    }

    #[test]
    fn invalid_sources_and_singular_edges_fail_before_reporting_flux() {
        let lens = System::new(singlet().into()).unwrap();
        for object in [
            [0., 0., 0.],
            [f64::NAN, 0., -1.],
            [0., 0., f64::NEG_INFINITY],
        ] {
            assert_eq!(
                point_source(&lens, object, 0.005, 1, 8),
                Err(InvalidPointSource)
            );
        }
        let object = [0., 0., -0.1];
        let empty = System::new(Vec::new()).unwrap();
        assert_eq!(
            point_source(&empty, object, 0.005, 1, 8),
            Err(InvalidPointSource)
        );
        for radius in [0., -0.01, 0.01_f64.next_up(), f64::NAN] {
            assert_eq!(
                point_source(&lens, object, radius, 1, 8),
                Err(InvalidPointSource)
            );
        }
        assert_eq!(
            point_source(&lens, object, 0.005, usize::MAX, 8),
            Err(InvalidSampling)
        );
        let hemisphere = Surface {
            semi_diameter: 0.05,
            ..singlet()[0]
        };
        let system = System::new(vec![hemisphere]).unwrap();
        assert_eq!(
            point_source(&system, object, 0.05, 1, 8),
            Err(UnresolvedVisibility)
        );
        assert_eq!(
            point_source(&lens, [0., 0., -1e200], 0.005, 1, 8),
            Err(Numerical)
        );
    }

    #[test]
    fn subnormal_disk_cannot_recover_the_midpoint_by_normalizing() {
        let plane = Surface {
            radius: None,
            semi_diameter: 1.,
            n_after: 1.,
            ..singlet()[0]
        };
        let system = System::new(vec![plane]).unwrap();
        let sample = |a: f64| point_source(&system, [0., 0., -a], a, 1, 4);
        let expected = PI / 1.5_f64.powf(1.5);
        for a in [1., 1e-150] {
            let power: f64 = sample(a).unwrap().weights.iter().sum();
            assert!((power - expected).abs() < 2e-15);
        }
        assert_eq!(sample(f64::from_bits(1)), Err(Numerical));
    }

    #[test]
    fn a_nearby_plane_can_require_much_finer_sampling() {
        let plane = Surface {
            radius: None,
            ..singlet()[0]
        };
        let system = System::new(vec![plane]).unwrap();
        let a = 0.005;
        let object = [a / 2_f64.sqrt(), 0., -a / 100.];
        // The first sample lies directly above the source.
        assert_eq!(
            point_source(&system, object, a, 1, 4),
            Err(UnresolvedSolidAngle)
        );
    }

    #[test]
    fn interrupt_during_conversion_discards_the_whole_pupil() {
        let lens = System::new(singlet().into()).unwrap();
        let mut calls = 0;
        let result = point_source_checked(&lens, [0., 0., -0.1], 0.005, 256, 32, || {
            calls += 1;
            if calls == 5 {
                Err(InvalidWeights)
            } else {
                Ok(())
            }
        });
        assert_eq!(calls, 5);
        assert_eq!(result, Err(InvalidWeights));
    }

    #[test]
    fn a_later_aperture_changes_only_transmitted_power() {
        let plane = |vertex_z, semi_diameter| Surface {
            vertex_z,
            radius: None,
            semi_diameter,
            n_after: 1.,
        };
        let analyze = |radius| {
            let system = System::new(vec![plane(0., 0.005), plane(0.1, radius)]).unwrap();
            let pupil = point_source(&system, [0., 0., -0.1], 0.005, 128, 16).unwrap();
            spot::analyze(&system.trace(&pupil.rays), &pupil.weights, 0.1, 0.1).unwrap()
        };
        let clear = analyze(0.010);
        let clipped = analyze(0.005);
        let dark = analyze(1e-5);
        assert_eq!(clear.valid_flux, clear.total_flux);
        assert_eq!(clipped.total_flux, clear.total_flux);
        assert_eq!(dark.total_flux, clear.total_flux);
        // Half the projected radius at twice the distance. The passed
        // quarter of the rings carries slightly more than 1/4 of the flux.
        assert_eq!(clipped.transmitted, 32 * 16);
        assert!(clipped.valid_flux > 0.25 * clear.total_flux);
        let cone = 2. * PI * (1. - 0.2 / 0.2_f64.hypot(0.005));
        assert!((clipped.valid_flux - cone).abs() < 1e-12);
        assert_eq!(dark.valid_flux, 0.);
        assert!(dark.current.is_none() && dark.best.is_none());
    }
}
