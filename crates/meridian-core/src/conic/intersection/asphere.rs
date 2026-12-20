//! First incident contact or grazing on a fourth and sixth order asphere.
use super::super::Error;
use super::{ApertureContact, Contact, Equation, Exact, aperture_squared, radial_excess};
use std::cmp::Ordering::{self, Equal, Greater, Less};

/// An unresolved interval is the first one still requiring investigation.
/// It can contain no roots, one or several. Later contacts remain untested.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Search<T = Contact> {
    Hit(T),
    Miss,
    Unresolved {
        /// Closed enclosure of the pending interval, in segment parameter.
        bounds: [f64; 2],
        /// Number of splits consumed across the whole search.
        splits: usize,
    },
}

impl<T> Search<T> {
    /// Annotate a proven contact without changing a miss or a pending interval.
    pub fn map_hit<U>(self, f: impl FnOnce(T) -> U) -> Search<U> {
        match self {
            Self::Hit(hit) => Search::Hit(f(hit)),
            Self::Miss => Search::Miss,
            Self::Unresolved { bounds, splits } => Search::Unresolved { bounds, splits },
        }
    }
}

// Low to high powers of x where t=(lo+hi*x)/(1+x). Preserve even the
// zero high coefficients for the endpoint and derivative tests.
struct Poly(Vec<Exact>);

impl Poly {
    fn add(mut self, rhs: &Self) -> Self {
        assert_eq!(self.0.len(), rhs.0.len());
        for (to, from) in self.0.iter_mut().zip(&rhs.0) {
            *to = std::mem::take(to).plus(from);
        }
        self
    }

    fn mul(&self, rhs: &Self) -> Self {
        let mut out = vec![Exact::default(); self.0.len() + rhs.0.len() - 1];
        for (i, a) in self.0.iter().enumerate() {
            for (j, b) in rhs.0.iter().enumerate() {
                out[i + j] = std::mem::take(&mut out[i + j]).plus(&a.times(b));
            }
        }
        Self(out)
    }

    fn scale(&self, x: f64) -> Self {
        Self(self.0.iter().map(|a| a.scaled(x)).collect())
    }

    fn signs(&self) -> impl DoubleEndedIterator<Item = Ordering> + '_ {
        self.0.iter().map(Exact::sign)
    }
}

struct Problem {
    radius: Option<f64>,
    k: f64,
    even: [f64; 2],
    p: [f64; 3],
    delta: [f64; 3],
}

// Halve the first eight ranges at zero geometrically. An immediate
// bit-pattern midpoint would start near 1e-154, needlessly widening
// exact expansions for ordinary segments. Even a subnormal contact
// then needs at most another 62 levels.
fn split(lo: f64, hi: f64) -> f64 {
    if lo == 0. && hi > 1. / 256. {
        hi * 0.5
    } else {
        f64::from_bits(lo.to_bits() + (hi.to_bits() - lo.to_bits()) / 2)
    }
}

impl Problem {
    fn checked(
        radius: Option<f64>,
        k: f64,
        even: [f64; 2],
        p: [f64; 3],
        delta: [f64; 3],
    ) -> Result<Self, Error> {
        if radius == Some(0.)
            || delta[2] <= 0.
            || !radius
                .into_iter()
                .chain([k])
                .chain(even)
                .chain(p)
                .chain(delta)
                .all(f64::is_finite)
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            radius,
            k,
            even,
            p,
            delta,
        })
    }

    // At either intersection with the aperture cylinder, the entire
    // polynomial sag is constant. The signed surface residual H there
    // reduces to a quadratic (linear for a plane base).
    fn residual_at_rim(&self, rim: &Exact) -> [Exact; 3] {
        let [a4, a6] = self.even;
        let sag = rim
            .times(rim)
            .times(&Exact::number(a4).plus(&rim.scaled(a6)));
        let b = Exact::number(self.p[2]).plus(&sag.scaled(-1.));
        let dz = self.delta[2];
        let Some(r) = self.radius else {
            return [Exact::default(), Exact::number(-dz), b.scaled(-1.)];
        };
        // sign(R) * (rim + (1+K)*(b+dz*t)² - 2R*(b+dz*t)).
        let s = r.signum();
        let beta = Exact::number(1.).plus(&Exact::number(self.k));
        let linear = beta.times(&b).plus(&Exact::number(-r));
        [
            beta.scaled(dz).scaled(dz).scaled(s),
            linear.scaled(2.).scaled(dz).scaled(s),
            rim.clone()
                .plus(&b.times(&linear.plus(&Exact::number(-r))))
                .scaled(s),
        ]
    }

    fn clipped(&self, hit: Contact, rim: &Exact) -> bool {
        let [u, v, w] = radial_excess(rim, self.p, self.delta);
        if hit.lower == hit.upper || u.sign() == Equal {
            // Zero transverse speed makes both u and v zero.
            return u
                .scaled(hit.lower)
                .plus(&v)
                .scaled(hit.lower)
                .plus(&w)
                .sign()
                == Greater;
        }
        // With nonzero transverse speed Q = u*t² + 2*b*t + w is
        // convex. Only points between its two roots (inclusive) pass.
        let b = v.scaled(0.5);
        let disc = b.times(&b).plus(&u.times(&w).scaled(-1.)).sign();
        if disc == Less {
            return true;
        }
        // Compare the surface contact with a cylinder root. For a
        // strict bracket, W13 certified one descending surface root
        // in the interior. H is positive before it, negative after.
        let compare = |sign| {
            let edge = Equation {
                a: u.scaled(sign),
                b: b.scaled(sign),
                c: w.scaled(sign),
                grazing: disc == Equal,
            };
            let one = Exact::number(1.);
            if edge.compare(&Exact::number(hit.lower), &one) != Greater {
                Greater
            } else if edge.compare(&Exact::number(hit.upper), &one) != Less {
                Less
            } else {
                edge.quadratic_sign(self.residual_at_rim(rim))
            }
        };
        // The right root is the descending root of −Q. This also
        // handles a double root, where equality alone is admitted.
        compare(1.) == Less || compare(-1.) == Greater
    }

    // Clear positive powers of (1+x). A plane base uses F directly.
    // For a conic multiply F by 2|R| to preserve the incidence sign.
    // With one parameter, evaluate at a point. With two, form the
    // coefficients for the whole interval in increasing powers of x.
    fn restriction<const N: usize>(&self, params: [f64; N]) -> (Poly, Poly) {
        let axis = |i: usize| {
            let at = |t| Exact::number(self.p[i]).plus(&Exact::number(self.delta[i]).scaled(t));
            Poly(params.map(at).into())
        };
        let (x, y, z) = (axis(0), axis(1), axis(2));
        let d = Poly(vec![Exact::number(1.); N]);
        let d2 = d.mul(&d);
        let d4 = d2.mul(&d2);
        let d5 = d4.mul(&d);
        let u = x.mul(&x).add(&y.mul(&y));
        let [a4, a6] = self.even;
        let p = u.mul(&u).mul(&d2.scale(a4).add(&u.scale(a6)));
        let b = z.mul(&d5).add(&p.scale(-1.));
        let Some(radius) = self.radius else {
            return (b.scale(-1.), d);
        };
        let sign = radius.signum();
        let d6 = d5.mul(&d);
        let beta_b = b.scale(self.k).add(&b);
        let w = d6.scale(radius.abs()).add(&beta_b.scale(-sign));
        let h = u
            .mul(&d5)
            .mul(&d5)
            .add(&b.mul(&beta_b))
            .scale(sign)
            .add(&b.mul(&d6).scale(-radius.abs()).scale(2.));
        (h, w)
    }

    // A single interior root is certified, on the right sheet and
    // descending. No need to reconstruct the polynomials at each split.
    fn refine(&self, mut lo: f64, mut hi: f64, left: &mut usize, limit: usize) -> Search {
        while hi.to_bits() - lo.to_bits() > 1 {
            if *left == 0 {
                return Search::Unresolved {
                    bounds: [lo, hi],
                    splits: limit,
                };
            }
            *left -= 1;
            let mid = split(lo, hi);
            let (h, _) = self.restriction([mid]);
            match h.0[0].sign() {
                Greater => lo = mid,
                Less => hi = mid,
                Equal => {
                    lo = mid;
                    hi = mid;
                    break;
                }
            }
        }
        Search::Hit(Contact {
            lower: lo,
            upper: hi,
            grazing: false,
        })
    }

    fn search(&self, lo: f64, hi: f64, left: &mut usize, limit: usize) -> Result<Search, Error> {
        let (h, w) = self.restriction([lo, hi]);
        let mut signs = h.signs().filter(|&s| s != Equal);
        let first = signs.next().ok_or(Error::Numerical)?;
        let mut last = first;
        let mut changes = 0;
        for next in signs {
            changes += usize::from(next != last);
            last = next;
        }
        let negative = w.signs().any(|s| s == Less);
        let positive = w.signs().any(|s| s == Greater);
        // Descartes' rule on x>0 excludes endpoints. With exactly one
        // variation the interior root is simple and its orientation is known.
        let possible = changes > 1 || (changes == 1 && first == Greater);
        if !possible || (negative && !positive) {
            // Only hi can still qualify. In the reversed polynomial the
            // linear coefficient has the opposite sign to the derivative.
            let mut edge = h.signs().rev();
            if edge.next() == Some(Equal) && w.signs().next_back() != Some(Less) {
                let side = edge.next().unwrap();
                if side != Less {
                    return Ok(Search::Hit(Contact {
                        lower: hi,
                        upper: hi,
                        grazing: side == Equal,
                    }));
                }
            }
            return Ok(Search::Miss);
        }

        let width = hi.to_bits() - lo.to_bits();
        if changes == 1 && !negative {
            return Ok(self.refine(lo, hi, left, limit));
        }
        if width == 1 || *left == 0 {
            return Ok(Search::Unresolved {
                bounds: [lo, hi],
                splits: limit - *left,
            });
        }
        *left -= 1;
        let mid = split(lo, hi);
        match self.search(lo, mid, left, limit)? {
            Search::Miss => self.search(mid, hi, left, limit),
            first => Ok(first),
        }
    }
}

/// Search the vertex sheet on p + t delta in metres for 0 < t <= 1.
/// None selects a plane base. The coefficients are [A4, A6] in m⁻³ and
/// m⁻⁵. A positive z displacement is required. The split budget is shared
/// by all subintervals. No physical aperture or refraction is applied.
pub fn segment(
    radius_m: Option<f64>,
    k: f64,
    even: [f64; 2],
    p: [f64; 3],
    delta: [f64; 3],
    max_splits: usize,
) -> Result<Search, Error> {
    let problem = Problem::checked(radius_m, k, even, p, delta)?;
    let mut left = max_splits;
    problem.search(0., 1., &mut left, max_splits)
}

/// Apply the centered circular clear radius in metres to the first
/// contact returned by [segment]. An exact tie passes. A clip takes
/// precedence over grazing, and never advances to a later root.
/// Invalid aperture geometry is an error even on a miss. Unresolved
/// intervals retain their original bounds and work count.
pub fn segment_with_aperture(
    radius_m: Option<f64>,
    k: f64,
    even: [f64; 2],
    semi_diameter_m: f64,
    p: [f64; 3],
    delta: [f64; 3],
    max_splits: usize,
) -> Result<Search<ApertureContact>, Error> {
    let problem = Problem::checked(radius_m, k, even, p, delta)?;
    let rim = aperture_squared(radius_m, k, semi_diameter_m)?;
    let mut left = max_splits;
    let result = problem.search(0., 1., &mut left, max_splits)?;
    Ok(result.map_hit(|contact| ApertureContact {
        contact,
        clipped: problem.clipped(contact, &rim),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_the_first_contact_even_when_a_later_one_is_clear() {
        let p = [0., 2., -7. / 16.];
        let d = [0., -2., 0.5];
        let even = [-0.25, 1. / 16.];
        let result = segment_with_aperture(None, 0., even, 1., p, d, 256).unwrap();
        let Search::Hit(hit) = result else {
            panic!("expected two incident crossings")
        };
        assert_eq!(
            segment(None, 0., even, p, d, 256),
            Ok(Search::Hit(hit.contact))
        );
        assert!(hit.clipped && hit.contact.upper < 0.5);
        assert!(matches!(
            segment_with_aperture(None, 0., even, 1., p, d, 0),
            Ok(Search::Unresolved {
                bounds: [0., 1.],
                splits: 0
            })
        ));
    }

    #[test]
    fn aperture_tangency_with_a_nonrepresentable_hit() {
        // At x=0 the ray just touches the cylinder y=1. The contact
        // z=x⁴+2x²+1 is simple. Both adjacent z launches are clipped.
        let d = [3., 0., 3.];
        let tiny = f64::from_bits(1);
        for z in [-tiny, 0., tiny] {
            let p = [-1., 1., z];
            let result = segment_with_aperture(None, 0., [1., 0.], 1., p, d, 256).unwrap();
            let Search::Hit(hit) = result else {
                panic!("expected a transverse surface crossing")
            };
            assert_eq!(hit.clipped, z != 0.);
            assert!(!hit.contact.grazing);
            assert_eq!(hit.contact.lower, 1. / 3.);
            assert_eq!(hit.contact.upper, (1. / 3_f64).next_up());
        }
    }

    #[test]
    fn invalid_clear_radius_precedes_a_miss() {
        let probe = |a| {
            segment_with_aperture(
                Some(2.),
                3.,
                [0.5, -0.25],
                a,
                [0., 0., 1.],
                [0., 0., 1.],
                32,
            )
        };
        assert_eq!(probe(1.), Ok(Search::Miss));
        assert_eq!(probe(1_f64.next_up()), Err(Error::OutsideDomain));
        assert_eq!(probe(0.), Err(Error::InvalidInput));
        assert_eq!(probe(f64::INFINITY), Err(Error::InvalidInput));
    }

    fn hit(t: f64, grazing: bool) -> Result<Search, Error> {
        Ok(Search::Hit(Contact {
            lower: t,
            upper: t,
            grazing,
        }))
    }

    fn three_roots(splits: usize) -> Result<Search, Error> {
        segment(
            None,
            0.,
            [0.25, -0.0625],
            [0., 0., -0.0625],
            [0., 2., 0.5],
            splits,
        )
    }

    #[test]
    fn three_crossings_select_the_first_of_two_incident_contacts() {
        // W04 with y=2t. Bisection of 4y^4-y^6-4y+1 on 1/4 < y < 1/2.
        let hi = 0.1270508441825262_f64;
        assert_eq!(
            three_roots(256),
            Ok(Search::Hit(Contact {
                lower: hi.next_down(),
                upper: hi,
                grazing: false
            }))
        );
        assert_eq!(
            three_roots(0),
            Ok(Search::Unresolved {
                bounds: [0., 1.],
                splits: 0
            })
        );
        for limit in [1, 4, 16, 32] {
            let Search::Unresolved {
                bounds: [lo, upper],
                splits,
            } = three_roots(limit).unwrap()
            else {
                panic!("expected an unresolved interval")
            };
            assert!(lo < hi && upper >= hi);
            assert_eq!(splits, limit);
        }
    }

    #[test]
    fn repeated_quartic_root_and_its_neighbors() {
        let ray = |z| segment(None, 0., [1., 0.], [0., 0., z], [0., 1., 0.5], 256);
        let z = -0.1875_f64;
        assert_eq!(ray(z), hit(0.5, true));
        assert_eq!(ray(z.next_down()), Ok(Search::Miss));
        let Search::Hit(c) = ray(z.next_up()).unwrap() else {
            panic!("expected a crossing")
        };
        assert!(!c.grazing && c.upper < 0.5);
        assert_eq!(
            segment(None, 0., [1., 0.], [0., 0., z], [0., 0.5, 0.25], 0),
            hit(1., true)
        );
    }

    #[test]
    fn nonrepresentable_repeated_root_is_never_a_miss() {
        // y=3t, z=12t-3. Tangency with y^4 at t=1/3.
        let t = 1.0_f64 / 3.;
        let a = segment(None, 0., [1., 0.], [0., 0., -3.], [0., 3., 12.], 256);
        let Search::Unresolved { bounds, splits } = a.unwrap() else {
            panic!("expected unresolved tangency")
        };
        assert_eq!(bounds, [t, t.next_up()]);
        assert!((1..=70).contains(&splits));
    }

    #[test]
    fn a_contact_smaller_than_the_least_subnormal_needs_one_more_split() {
        let tiny = f64::from_bits(1);
        let ray = |limit| segment(None, 0., [1., 0.], [0., 0., -tiny], [0., 0., 2.], limit);
        assert_eq!(
            ray(68),
            Ok(Search::Unresolved {
                bounds: [0., f64::from_bits(3)],
                splits: 68
            })
        );
        assert_eq!(
            ray(69),
            Ok(Search::Hit(Contact {
                lower: 0.,
                upper: tiny,
                grazing: false
            }))
        );
    }

    #[test]
    fn ignore_the_other_sheet_and_reject_exits() {
        let ray = |dz| segment(Some(-5.), 0., [1., 0.], [3., 0., 69.], [0., 0., dz], 256);
        // Polynomial translation by 81 m, so both roots shift by 81 m.
        assert_eq!(ray(16.), hit(11. / 16., false));
        assert_eq!(ray(9.), Ok(Search::Miss));
        assert_eq!(
            segment(None, 0., [1., 0.], [0., 0., 0.], [0., 1., 0.125], 256),
            Ok(Search::Miss)
        );
    }

    #[test]
    fn malformed_input_is_separate_from_root_failure() {
        for (r, k, a4, a6, dz) in [
            (Some(0.), 0., 0., 0., 1.),
            (Some(f64::INFINITY), 0., 0., 0., 1.),
            (None, f64::NAN, 0., 0., 1.),
            (None, 0., f64::NAN, 0., 1.),
            (None, 0., 0., f64::INFINITY, 1.),
            (None, 0., 0., 0., 0.),
        ] {
            assert_eq!(
                segment(r, k, [a4, a6], [0.; 3], [0., 0., dz], 0),
                Err(Error::InvalidInput)
            );
        }
    }
}
