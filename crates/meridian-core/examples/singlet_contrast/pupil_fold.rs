//! W29. Two clear rays can arrive at one point on the virtual pupil.
//! The bracketing and one-fold guarantee apply only to this prescription.
use meridian_core::{
    Failure, Outcome, Ray, Surface, System,
    wavefront::{ExitPupil, Reference},
};

fn lens() -> System {
    System::new(vec![
        Surface {
            vertex_z: 0.,
            radius: None,
            semi_diameter: 0.0061,
            n_after: 1.,
        },
        Surface {
            vertex_z: 0.008,
            radius: None,
            semi_diameter: 0.0062,
            n_after: 1.5,
        },
        Surface {
            vertex_z: 0.011,
            radius: Some(0.010),
            semi_diameter: 0.0062,
            n_after: 1.,
        },
    ])
    .unwrap()
}

fn reference(lens: &System) -> Reference<'_> {
    let chief = Ray {
        id: 0,
        position: [0., 0., -0.001],
        direction: [0., 0., 1.],
    };
    Reference::new(lens, chief, 0.003, 0.020, 587.5618e-9).unwrap()
}

#[derive(Debug, PartialEq)]
enum Loss {
    Clip,
    Unresolved,
}

type Result<T> = std::result::Result<T, Loss>;

// Use signed coordinates along the meridian, in mm.
fn project(pupil: &ExitPupil<'_>, r: f64) -> Result<f64> {
    let sample = pupil
        .sample(1, [r * 1e-3, 0.])
        .map_err(|_| Loss::Unresolved)?;
    match (sample.trace.ray.outcome, sample.point) {
        (Outcome::Transmitted { .. }, Some(point)) => {
            let [x, y, z] = point.position_m;
            assert!(y.abs() < 1e-13 && (z - 0.013 / 3.).abs() < 1e-15);
            Ok(x * 1e3)
        }
        (
            Outcome::Failed {
                surface: 0,
                reason: Failure::Clipped,
            },
            None,
        ) => Err(Loss::Clip),
        _ => Err(Loss::Unresolved),
    }
}

fn root(mut left: f64, mut right: f64, f: impl Fn(f64) -> Result<f64>) -> Result<f64> {
    let sign = f(left)?.is_sign_positive();
    if sign == f(right)?.is_sign_positive() {
        return Err(Loss::Unresolved);
    }
    for _ in 0..46 {
        let mid = (left + right) / 2.;
        if f(mid)?.is_sign_positive() == sign {
            left = mid;
        } else {
            right = mid;
        }
    }
    Ok((left + right) / 2.)
}

struct Branch {
    launch: f64,
    determinant: f64,
}

enum Map {
    Regular(Branch),
    Fold {
        turn: f64,
        inner: Branch,
        outer: Branch,
    },
}

impl Map {
    fn single_gain(&self) -> Option<f64> {
        match self {
            Self::Regular(b) if b.determinant > 0. => Some(1. / b.determinant),
            _ => None,
        }
    }
}

// Both test disks reach X=2 mm. Strict concavity (see docs) bounds
// the number of branches. Probe rays may extend outside the illumination.
fn at_two_mm(pupil: &ExitPupil<'_>, radius: f64, h: f64) -> Result<Map> {
    let x = |r| project(pupil, r);
    let derivative = |r| Ok((x(r + h)? - x(r - h)?) / (2. * h));
    let branch = |a, b| {
        let launch = root(a, b, |r| Ok(x(r)? - 2.))?;
        Ok(Branch {
            launch,
            determinant: x(launch)? / launch * derivative(launch)?,
        })
    };
    if derivative(radius)? > 0. {
        return Ok(Map::Regular(branch(0., radius)?));
    }
    let turn = root(0., radius, derivative)?;
    Ok(Map::Fold {
        turn,
        inner: branch(0., turn)?,
        outer: branch(turn, radius)?,
    })
}

#[test]
fn clear_rays_match_the_independent_angular_construction() {
    let lens = lens();
    let pupil = reference(&lens).exit_pupil(0).unwrap();
    assert!((pupil.geometry().z_m - 0.013 / 3.).abs() < 1e-15);
    for i in -128..=128 {
        let r = 6. * f64::from(i) / 128.;
        let angle = (1.5 * r / 10.).asin() - (r / 10.).asin();
        let sag = 10. - (100. - r * r).sqrt();
        let expected = r - (20. / 3. + sag) * angle.tan();
        assert!((project(&pupil, r).unwrap() - expected).abs() < 1e-10);
    }
    assert_eq!(project(&pupil, 6.15), Err(Loss::Clip));
    assert_eq!(project(&pupil, f64::NAN), Err(Loss::Unresolved));
    assert!(matches!(at_two_mm(&pupil, 6., 0.2), Err(Loss::Clip)));
}

#[test]
fn the_second_preimage_rules_out_a_single_gain() {
    let lens = lens();
    let pupil = reference(&lens).exit_pupil(0).unwrap();
    let mut previous: Option<[f64; 3]> = None;
    for h in [0.01, 0.005, 0.0025, 0.00125] {
        let regular = at_two_mm(&pupil, 4., h).unwrap();
        let folded = at_two_mm(&pupil, 6., h).unwrap();
        assert!(folded.single_gain().is_none());
        let Map::Fold { turn, inner, outer } = folded else {
            panic!("missed fold")
        };
        assert!(inner.determinant > 0. && outer.determinant < 0.);
        assert!((regular.single_gain().unwrap() * inner.determinant - 1.).abs() < 1e-9);
        assert!((inner.launch - 3.361354026606155).abs() < 1e-10);
        assert!((outer.launch - 5.632200169116283).abs() < 1e-10);
        for r in [inner.launch, outer.launch] {
            assert!((project(&pupil, r).unwrap() - 2.).abs() < 1e-10);
        }
        let peak = project(&pupil, turn).unwrap();
        assert!((peak - 2.333673899920723).abs() < 1e-9);
        // Independent roots of the analytic slope and the two image equations.
        let errors = [
            (turn - 4.6984277221118).abs(),
            (inner.determinant - 0.253655349608629).abs(),
            (outer.determinant + 0.313815635373567).abs(),
        ];
        for error in errors {
            assert!(error < 5e-7 * (h / 0.00125).powi(2));
        }
        if let Some(coarse) = previous {
            for (fine, old) in errors.into_iter().zip(coarse) {
                assert!((fine / old - 0.25_f64).abs() < 0.002);
            }
        }
        previous = Some(errors);
        println!(
            "step {h} mm, turn {turn:.9} mm, peak {peak:.9} mm, J {:+.9} and {:+.9}",
            inner.determinant, outer.determinant
        );
    }
}

#[test]
fn folded_trace_stops_before_diffraction_normalization() {
    let lens = lens();
    let plane = reference(&lens);
    for rings in [32, 128, 512] {
        let regular = super::Profile::from_reference(&plane, 0, 0.004, rings).unwrap();
        assert_eq!(regular.nodes.len(), rings + 1);
        assert!((regular.incident_step * rings as f64 - 0.004_f64.powi(2)).abs() < 1e-18);
        let folded = super::Profile::from_reference(&plane, 0, 0.006, rings);
        assert!(matches!(folded, Err(e) if e.to_string().contains("folded annular mapping")));
    }
}
