//! W27. Plane-to-plane illumination for the unvignetted W20 singlet.
//! Integrate over mapped polygons independently of the local area derivative.
use meridian_core::{
    Ray, System, singlet,
    wavefront::{ExitPupil, Reference},
};
use std::{error::Error, f64::consts::TAU};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Point = [f64; 2]; // mm
const RADIUS: f64 = 5.;

struct Map<'a> {
    slope: f64,
    pupil: ExitPupil<'a>,
}

impl Map<'_> {
    // (u, v) labels the incident line at z=0. Start it 1 mm upstream.
    fn point(&self, u: f64, v: f64) -> Result<Point> {
        let sample = self.pupil.sample(1, [(u - self.slope) * 1e-3, v * 1e-3])?;
        let Some(point) = sample.point else {
            return Err(
                format!("lost ray at ({u}, {v}) mm: {:?}", sample.trace.ray.outcome).into(),
            );
        };
        let [x, y, _] = point.position_m;
        Ok([x * 1e3, y * 1e3])
    }

    // Differentiate the smooth ray map, even at the illumination boundary.
    // Neighboring probe rays carry no additional power.
    fn local(&self, u: f64, v: f64, h: f64) -> Result<Local> {
        let diff = |a: Point, b: Point| [(a[0] - b[0]) / (2. * h), (a[1] - b[1]) / (2. * h)];
        let [xu, yu] = diff(self.point(u + h, v)?, self.point(u - h, v)?);
        let [xv, yv] = diff(self.point(u, v + h)?, self.point(u, v - h)?);
        let det = xu * yv - xv * yu;
        let gain = 1. / det;
        if !det.is_finite() || det <= 0. || !gain.is_finite() {
            return Err("expected a resolved upright pupil map".into());
        }
        Ok(Local {
            gain,
            matrix: [xu, xv, yu, yv],
        })
    }

    fn integrate(&self, rings: usize, h: f64) -> Result<(Moments, Moments)> {
        let mut area = Moments::default();
        let mut power = Moments::default();
        let sectors = 16 * rings;
        let dr = RADIUS / rings as f64;
        let angle = TAU / sectors as f64;
        let mut inner = vec![self.point(0., 0.)?; sectors];
        for i in 0..rings {
            let r = (i + 1) as f64 * dr;
            let mut outer = Vec::with_capacity(sectors);
            for j in 0..sectors {
                let (s, c) = (j as f64 * angle).sin_cos();
                outer.push(self.point(r * c, r * s)?);
            }
            for j in 0..sectors {
                let k = (j + 1) % sectors;
                let (s, c) = ((j as f64 + 0.5) * angle).sin_cos();
                let mid = r - dr / 2.;
                let gain = self.local(mid * c, mid * s, h)?.gain;
                let mut triangle = |a: Point, b: Point, c: Point| -> Result<()> {
                    let da = ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])) / 2.;
                    if !da.is_finite() || da <= 0. {
                        return Err("degenerate or reversed pupil triangle".into());
                    }
                    let center = [(a[0] + b[0] + c[0]) / 3., (a[1] + b[1] + c[1]) / 3.];
                    area.add(da, center);
                    // 1 W/m² incident on the launch plane gives 1 µW per mm².
                    power.add(da * gain, center);
                    Ok(())
                };
                triangle(inner[j], outer[j], outer[k])?;
                if i > 0 {
                    triangle(inner[j], outer[k], inner[k])?;
                }
            }
            inner = outer;
        }
        Ok((area, power))
    }
}

struct Local {
    gain: f64,
    matrix: [f64; 4],
}

#[derive(Default)]
struct Moments {
    total: f64,
    x: f64,
    y: f64,
}

impl Moments {
    fn add(&mut self, weight: f64, [x, y]: Point) {
        self.total += weight;
        self.x += x * weight;
        self.y += y * weight;
    }

    fn values(&self) -> [f64; 3] {
        [self.total, self.x / self.total, self.y / self.total]
    }
}

fn main() -> Result<()> {
    let lens = System::new(singlet().to_vec())?;
    println!(
        "slope,rings,area_mm2,area_x_mm,area_y_mm,power_uw,power_x_mm,power_y_mm,center_gain,right_gain,left_gain,top_gain,skew_gain,x_u,x_v,y_u,y_v"
    );
    for slope in [-0.05, 0., 0.05] {
        let chief = Ray {
            id: 0,
            position: [-slope * 1e-3, 0., -1e-3],
            direction: [slope, 0., 1.],
        };
        let reference = Reference::new(&lens, chief, 0.001, 2.9 / 59., 587.5618e-9)?;
        let map = Map {
            slope,
            pupil: reference.exit_pupil(0)?,
        };
        for rings in [8, 16, 32, 64] {
            let h = 0.1 / rings as f64;
            let (area, power) = map.integrate(rings, h)?;
            print!("{slope},{rings}");
            for value in area.values().into_iter().chain(power.values()) {
                print!(",{value}");
            }
            for [u, v] in [[0., 0.], [RADIUS, 0.], [-RADIUS, 0.], [0., RADIUS]] {
                print!(",{}", map.local(u, v, h)?.gain);
            }
            let skew = map.local(3., 4., h)?;
            let [xu, xv, yu, yv] = skew.matrix;
            println!(",{},{xu},{xv},{yu},{yv}", skew.gain);
        }
    }
    Ok(())
}
