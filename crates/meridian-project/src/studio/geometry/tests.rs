use super::*;
use meridian_core::{Ray, Surface, conic};
use std::sync::atomic::AtomicBool;

const NM: f64 = 587.5618;

fn close<const N: usize>(actual: [f64; N], expected: [f64; N], tol: f64) {
    for (a, b) in actual.into_iter().zip(expected) {
        assert!(
            (a - b).abs() <= tol,
            "{actual:?} vs {expected:?}, difference {}",
            a - b
        );
    }
}

fn lens(rows: Vec<Row>) -> Lens {
    Lens {
        rows,
        ..Default::default()
    }
}

#[test]
fn incident_wavefront_carries_transverse_phase() {
    let train = Train::new(&Lens::default(), NM).unwrap();
    for field in [-17_f64, 0., 17.] {
        let a = field.to_radians();
        let hit = train.trace(field, [0.2, -0.3]).unwrap();
        close(hit.xy, [1., -1.5 + 5. * a.tan()], 1e-13);
        close([hit.opl], [-1.5 * a.sin() + 5. / a.cos()], 1e-13);
        close(hit.end, train.sensor(hit.xy[0], hit.xy[1]), 1e-13);
        assert_eq!(hit.path().len(), 3);
    }
}

#[test]
fn local_shift_then_x_tilt_and_next_shift_in_rotated_basis() {
    let first = Row {
        gap: 10.,
        shift: [1., 2.],
        tilt: [30., 0.],
        ..Default::default()
    };
    let second = Row {
        gap: 3.,
        shift: [1., 1.],
        ..Default::default()
    };
    let mut lens = lens(vec![first, second]);
    let train = Train::new(&lens, NM).unwrap();
    let a = 30_f64.to_radians();
    let trace = train.trace(0., [0.; 2]).unwrap();
    close(trace.hits[0].point, [0., 0., -2. * a.tan()], 1e-13);
    close(
        trace.hits[1].point,
        [0., 0., 10. / a.cos() - 2. * a.tan()],
        1e-13,
    );
    close(trace.xy, [-2., -2. / a.cos() + 13. * a.tan() - 1.], 1e-13);
    close(trace.slope, [0., a.tan()], 1e-14);
    close([trace.opl], [13. / a.cos() - 2. * a.tan()], 1e-13);
    close(
        train.point(1, 0., 0.).unwrap(),
        [2., 2. + a.cos() - 10. * a.sin(), a.sin() + 10. * a.cos()],
        1e-13,
    );
    lens.rows[1].gap += 1.;
    let moved = Train::new(&lens, NM).unwrap().trace(0., [0.; 2]).unwrap();
    close(moved.xy, [trace.xy[0], trace.xy[1] + trace.slope[1]], 1e-13);
}

#[test]
fn two_tilts_follow_intrinsic_axes() {
    let train = Train::new(
        &lens(vec![Row {
            tilt: [30., 45.],
            ..Default::default()
        }]),
        NM,
    )
    .unwrap();
    let root = 0.5_f64.sqrt();
    let y = 3_f64.sqrt() / 2.;
    close(
        train.point(0, 1., 0.).unwrap(),
        [root, root / 2., -root * y],
        1e-14,
    );
    close(train.point(0, 0., 1.).unwrap(), [0., y, 0.5], 1e-14);
    close(
        train.sensor(0., 0.),
        [5. * root, -2.5 * root, 5. * root * y],
        1e-14,
    );
}

#[test]
fn two_mirror_periscope_restores_parity_and_preserves_glass() {
    let lens = lens(vec![
        Row {
            gap: 12.,
            material: "1.5".into(),
            ..Default::default()
        },
        Row {
            gap: 20.,
            mirror: true,
            tilt: [45., 0.],
            ..Default::default()
        },
        Row {
            gap: 10.,
            mirror: true,
            tilt: [-45., 0.],
            ..Default::default()
        },
    ]);
    let trace = Train::new(&lens, NM)
        .unwrap()
        .trace(0., [0.2, 0.1])
        .unwrap();
    close(trace.hits[1].outgoing, [0., 1., 0.], 1e-14);
    close(trace.hits[2].outgoing, [0., 0., 1.], 1e-14);
    close(trace.end, [1., 20.5, 22.], 1e-12);
    close(trace.xy, [1., 0.5], 1e-12);
    close([trace.opl], [1.5 * (12. + 20. + 10.)], 1e-12);
    for h in &trace.hits[1..] {
        assert_eq!((h.n_before, h.n_after), (1.5, 1.5));
    }
}

#[test]
fn perfect_parabolic_mirror_has_a_common_focus_and_phase() {
    let mirror = Row {
        radius: -50.,
        conic: -1.,
        gap: 25.,
        mirror: true,
        ..Default::default()
    };
    let system = Train::new(&lens(vec![mirror]), NM).unwrap();
    for j in 0..=40 {
        let t = j as f64 / 40.;
        let trace = system.trace(0., [0.6 * t, 0.8 * t]).unwrap();
        close(trace.end, [0., 0., -25.], 1e-12);
        close([trace.opl], [25.], 1e-12);
    }
}

#[test]
fn folded_asphere_matches_unfolded_detector_at_all_lines() {
    let lens = folded();
    let mut other = lens.clone();
    let fold_gap = other.rows.pop().unwrap().gap;
    other.rows.last_mut().unwrap().gap += fold_gap;
    for [nm, _] in lens.lines.iter().copied() {
        let folded = Train::new(&lens, nm).unwrap();
        let straight = Train::new(&other, nm).unwrap();
        for [angle, _] in lens.fields.iter().copied() {
            for pupil in [[0., 0.], [0., 1.], [0., -1.], [0.3, -0.9], [-0.6, 0.8]] {
                let f = folded.trace(angle, pupil).unwrap();
                let s = straight.trace(angle, pupil).unwrap();
                close(f.xy, [s.xy[0], -s.xy[1]], 1e-12);
                close(f.slope, [s.slope[0], -s.slope[1]], 1e-13);
                close([f.opl], [s.opl], 1e-12);
            }
        }
    }
}

#[test]
fn skew_polynomial_and_oblique_snell_match_decimal_reference() {
    // Reproducible independent 80-digit bisection and centered derivative
    // in docs/studio-geometry.md. All lengths are in mm.
    let surface = Row {
        radius: 40.,
        conic: -0.5,
        material: "1.5".into(),
        even: [1.25e-5, -1.5e-7, 2e-9],
        gap: 18.,
        ..Default::default()
    };
    let system = Train::new(&lens(vec![surface]), NM).unwrap();
    let trace = system.trace(30., [0.4, 0.6]).unwrap();
    close(
        trace.hits[0].point,
        [2., 3.0994597046212378, 0.17226926170977663],
        1e-12,
    );
    close(
        trace.hits[0].normal,
        [
            0.05098770596026744,
            0.07901717002746253,
            -0.9955684510277334,
        ],
        1e-13,
    );
    close(
        trace.hits[0].outgoing,
        [
            -0.019219424435919622,
            0.3035484175407605,
            0.9526221559111735,
        ],
        1e-13,
    );
    close(trace.xy, [1.6403204338022561, 8.780179411139768], 1e-12);
    close([trace.opl], [29.77048581308836], 1e-12);
}

#[test]
fn compare_existing_centered_kernel_with_three_skew_rays() {
    let mut design = folded();
    design.rows.pop();
    design.rows[1].gap = 47.;
    let system = Train::new(&design, NM).unwrap();
    let surfaces = vec![
        conic::Surface {
            base: Surface {
                vertex_z: 0.,
                radius: Some(0.05),
                semi_diameter: 0.007,
                n_after: design.rows[0].index(NM).unwrap(),
            },
            k: -0.8,
            even: [1e3, 0.],
        },
        conic::Surface {
            base: Surface {
                vertex_z: 0.004,
                radius: Some(-0.05),
                semi_diameter: 0.007,
                n_after: 1.,
            },
            k: 0.,
            even: [0.; 2],
        },
    ];
    let reference = conic::System::new(surfaces, -0.002, 0.051).unwrap();
    for f in [-3_f64, 0., 3.] {
        let a = f.to_radians();
        let trace = system.trace(f, [0.3, -0.7]).unwrap();
        let ray = Ray {
            id: 1,
            position: [0.0012, -0.0028 - 0.002 * a.tan(), -0.002],
            direction: [0., a.sin(), a.cos()],
        };
        let control = &reference
            .trace_batch(&[ray], &AtomicBool::new(false))
            .unwrap()[0];
        for (hit, c) in trace.hits.iter().zip(&control.path) {
            close(hit.point, c.position.map(|v| v * 1e3), 1e-11);
            close(hit.outgoing, c.direction.unwrap(), 1e-13);
        }
        let detector = control.detector.unwrap();
        close(trace.end, detector.position_m.map(|v| v * 1e3), 1e-11);
        let input_phase = dot(ray.direction, ray.position);
        close(
            [trace.opl],
            [(detector.optical_path_m + input_phase) * 1e3],
            1e-11,
        );
    }
}

#[test]
fn invalid_aperture_and_hidden_overlap_cannot_be_traced() {
    for row in [
        Row {
            radius: 9.,
            ..Default::default()
        },
        Row {
            semi: 5.,
            gap: 0.5,
            even: [0.01, -0.0004, 0.],
            ..Default::default()
        },
        Row {
            mirror: true,
            tilt: [45., 0.],
            gap: 1.,
            ..Default::default()
        },
    ] {
        assert!(Train::new(&lens(vec![row]), NM).is_err());
    }
}

#[test]
fn distinguish_clips_non_forward_and_total_internal_reflection() {
    let design = lens(vec![
        Row {
            gap: 20.,
            material: "1.6".into(),
            semi: 4.,
            ..Default::default()
        },
        Row {
            tilt: [45., 0.],
            ..Default::default()
        },
    ]);
    let train = Train::new(&design, NM).unwrap();
    assert_eq!(
        train.trace(0., [1., 0.]).unwrap_err(),
        Loss {
            row: 0,
            reason: Reason::Clipped
        }
    );
    assert_eq!(
        train.trace(0., [0.; 2]).unwrap_err(),
        Loss {
            row: 1,
            reason: Reason::Tir
        }
    );
    let back = Train::new(
        &lens(vec![Row {
            tilt: [70., 0.],
            ..Default::default()
        }]),
        NM,
    )
    .unwrap();
    assert_eq!(
        back.trace(50., [0.; 2]).unwrap_err().reason,
        Reason::NonForward
    );
}

#[test]
fn oblique_filled_front_stop_and_polynomial_boundary_loss() {
    let first = Row {
        semi: 5.,
        ..Default::default()
    };
    let system = Train::new(&lens(vec![first]), NM).unwrap();
    let hit = system.trace(37., [0., -1.]).unwrap();
    assert_eq!(hit.hits[0].point, [0., -5., 0.]);
    let edge = Row {
        semi: 5.,
        even: [0.0002, 0., 0.],
        ..Default::default()
    };
    let system = Train::new(&lens(vec![edge]), NM).unwrap();
    let loss = system.trace(15., [0., 0.999]).unwrap_err();
    assert_eq!(loss.reason, Reason::Clipped);
}
