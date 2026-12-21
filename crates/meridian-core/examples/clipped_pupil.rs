//! W28. Power on the launch plane and its center on the virtual exit plane.
//! Only for the centered singlet with a front stop and star-shaped admission.
use meridian_core::{
    Failure, Outcome, Ray, System, singlet,
    wavefront::{ExitPupil, Reference},
};
use std::{
    error::Error,
    f64::consts::{PI, TAU},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const R: f64 = 5.; // outer illumination radius in mm
const STEPS: usize = 44;

struct Field<'a> {
    slope: f64,
    pupil: ExitPupil<'a>,
}

impl<'a> Field<'a> {
    fn new(lens: &'a System, slope: f64) -> Result<Self> {
        let chief = Ray {
            id: 0,
            position: [-slope * 1e-3, 0., -1e-3],
            direction: [slope, 0., 1.],
        };
        let reference = Reference::new(lens, chief, 0.001, 2.9 / 59., 587.5618e-9)?;
        Ok(Self {
            slope,
            pupil: reference.exit_pupil(0)?,
        })
    }

    // Only confirmed front clips count as blocked. Other failures invalidate the integral.
    fn point(&self, u: f64, v: f64) -> Result<Option<[f64; 2]>> {
        let sample = self.pupil.sample(1, [(u - self.slope) * 1e-3, v * 1e-3])?;
        match (sample.trace.ray.outcome, sample.point) {
            (Outcome::Transmitted { .. }, Some(point)) => {
                let [x, y, _] = point.position_m;
                Ok(Some([x * 1e3, y * 1e3]))
            }
            (
                Outcome::Failed {
                    surface: 0,
                    reason: Failure::Clipped,
                },
                None,
            ) => Ok(None),
            (status, _) => Err(format!("unresolved ray at ({u}, {v}) mm: {status:?}").into()),
        }
    }

    // For this fixture the projected stop contains the origin and is convex.
    fn edge(&self, theta: f64) -> Result<f64> {
        let (s, c) = theta.sin_cos();
        let clear = |r: f64| self.point(r * c, r * s).map(|p| p.is_some());
        if clear(R)? {
            return Ok(R);
        }
        bisect(R, clear)
    }

    fn integrate(&self, inner: f64, rings: usize) -> Result<Totals> {
        let right = self.edge(0.)?;
        let left = self.edge(PI)?;
        let mut totals = Totals::default();
        // Find the change of limiting rim on the upper semicircle. Split
        // there and at its reflection so no midpoint cell straddles a kink.
        let split = if (right == R) != (left == R) {
            bisect(PI, |theta| {
                let (s, c) = theta.sin_cos();
                Ok(self.point(R * c, R * s)?.is_some() == (right == R))
            })?
        } else {
            PI / 2.
        };
        for (start, end) in [(-split, split), (split, TAU - split)] {
            let sectors = 8 * rings;
            let step = (end - start) / sectors as f64;
            for j in 0..sectors {
                let theta = start + (j as f64 + 0.5) * step;
                let (s, c) = theta.sin_cos();
                let outer = self.edge(theta)?.max(inner);
                // 1 W/m² through z=0 gives 1 µW per mm². Integrate the
                // omitted annular sector separately from the transmitted rays.
                totals.blocked += 0.5 * (R - outer) * (R + outer) * step;
                if outer == inner {
                    continue;
                }
                let dr = (outer - inner) / rings as f64;
                for i in 0..rings {
                    let r = inner + (i as f64 + 0.5) * dr;
                    let (u, v) = (r * c, r * s);
                    let [x, y] = self
                        .point(u, v)?
                        .ok_or("clip inside the resolved boundary")?;
                    let weight = r * dr * step;
                    totals.power += weight;
                    for (moment, value) in totals.moments.iter_mut().zip([u, v, x, y]) {
                        *moment += weight * value;
                    }
                }
            }
        }
        Ok(totals)
    }
}

// The lower endpoint satisfies the predicate and the upper does not.
fn bisect(mut high: f64, mut inside: impl FnMut(f64) -> Result<bool>) -> Result<f64> {
    let mut low = 0.;
    for _ in 0..STEPS {
        let mid = (low + high) / 2.;
        if inside(mid)? {
            low = mid;
        } else {
            high = mid;
        }
    }
    Ok(low)
}

#[derive(Default)]
struct Totals {
    power: f64,
    blocked: f64,
    moments: [f64; 4],
}

impl Totals {
    fn centroids(&self) -> Option<[f64; 4]> {
        (self.power > 0.).then(|| self.moments.map(|m| m / self.power))
    }
}

fn main() -> Result<()> {
    println!(
        "front_mm,slope,inner_mm,rings,right_mm,left_mm,power_uw,blocked_uw,flux,launch_x_mm,launch_y_mm,power_x_mm,power_y_mm"
    );
    for (front, slope, inner) in [
        (4., 0., 0.),
        (5., 0.05, 0.),
        (5., -0.05, 0.),
        (10., 0.05, 0.),
        (4., 0., 4.5),
    ] {
        let mut surfaces = singlet();
        surfaces[0].semi_diameter = front * 1e-3;
        let lens = System::new(surfaces.to_vec())?;
        let field = Field::new(&lens, slope)?;
        let (right, left) = (field.edge(0.)?, field.edge(PI)?);
        for rings in [8, 16, 32, 64] {
            let totals = field.integrate(inner, rings)?;
            let Totals { power, blocked, .. } = totals;
            let flux = power / (power + blocked);
            print!("{front},{slope},{inner},{rings},{right},{left},{power},{blocked},{flux}");
            match totals.centroids() {
                Some([u, v, x, y]) => println!(",{u},{v},{x},{y}"),
                None => println!(",,,,"),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use meridian_core::diffraction::{self, Grid, Sample};

    #[test]
    fn traced_rim_matches_the_projected_disk() -> Result<()> {
        let mut surfaces = singlet();
        surfaces[0].semi_diameter = R * 1e-3;
        let lens = System::new(surfaces.to_vec())?;
        for slope in [-0.05, 0.05] {
            let field = Field::new(&lens, slope)?;
            let shift = slope * (50. - 2475_f64.sqrt());
            for i in 0..257 {
                let theta = TAU * i as f64 / 257.;
                let (s, c) = theta.sin_cos();
                let stop = (R * R - (shift * s).powi(2)).sqrt() - shift * c;
                assert!((field.edge(theta)? - R.min(stop)).abs() < 1e-10);
                for (offset, inside) in [(-1e-8, true), (1e-8, false)] {
                    let r = stop + offset;
                    assert_eq!(field.point(r * c, r * s)?.is_some(), inside);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn two_midpoint_grids_miss_the_crescent_and_get_the_sign_wrong() -> Result<()> {
        let mut surfaces = singlet();
        surfaces[0].semi_diameter = R * 1e-3;
        let lens = System::new(surfaces.to_vec())?;
        let field = Field::new(&lens, 0.05)?;
        for equal_area in [false, true] {
            let mut moment = 0.;
            for i in 0..64 {
                let t = (i as f64 + 0.5) / 64.;
                let (r, weight) = if equal_area {
                    (R * t.sqrt(), 1.)
                } else {
                    (R * t, 2. * t)
                };
                for j in 0..1024 {
                    let (s, c) = (TAU * (j as f64 + 0.5) / 1024.).sin_cos();
                    let [x, _] = field
                        .point(r * c, r * s)?
                        .expect("the grid misses all clips");
                    moment += x * weight;
                }
            }
            assert!(moment > 0.);
        }
        let resolved = field.integrate(0., 64)?;
        assert!(resolved.blocked > 0.125);
        assert!(resolved.centroids().unwrap()[2] < 0.);
        Ok(())
    }

    #[test]
    fn unexpected_loss_is_not_a_front_clip() -> Result<()> {
        let mut surfaces = singlet();
        surfaces[1].semi_diameter = 0.003;
        let lens = System::new(surfaces.to_vec())?;
        let field = Field::new(&lens, 0.)?;
        assert!(field.integrate(0., 8).is_err());
        assert!(field.point(f64::NAN, 0.).is_err());
        Ok(())
    }

    #[test]
    fn blocked_annulus_has_no_center_or_normalized_image() -> Result<()> {
        let mut surfaces = singlet();
        surfaces[0].semi_diameter = 0.004;
        let lens = System::new(surfaces.to_vec())?;
        let field = Field::new(&lens, 0.)?;
        let totals = field.integrate(4.5, 8)?;
        assert_eq!(totals.power, 0.);
        assert!(totals.centroids().is_none());
        // Every field amplitude vanishes for this annulus. Check the
        // diffraction API refuses normalization even on a valid grid.
        let grid = Grid {
            side: 2,
            padded_side: 4,
            pupil_pitch_m: 1e-3,
            distance_m: 0.05,
            vacuum_m: 587.5618e-9,
            image_index: 1.,
        };
        let samples = [Sample {
            amplitude: 0.,
            waves: 0.,
        }; 4];
        assert!(matches!(
            diffraction::monochromatic(grid, &samples),
            Err(diffraction::Error::DarkPupil)
        ));
        Ok(())
    }
}
