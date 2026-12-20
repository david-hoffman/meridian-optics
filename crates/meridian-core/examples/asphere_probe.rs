//! W13 and W15. Budget, radius (or "plane"), K, A4, A6, p, delta,
//! and optionally the clear radius in metres.
use meridian_core::conic::intersection::{
    ApertureContact,
    asphere::{Search, segment, segment_with_aperture},
};
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let budget = fields.next().unwrap().parse().unwrap();
        let radius = match fields.next().unwrap() {
            "plane" => None,
            n => Some(n.parse().unwrap()),
        };
        let [k, a4, a6, x, y, z, dx, dy, dz]: [f64; 9] =
            std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
        let (even, p, d) = ([a4, a6], [x, y, z], [dx, dy, dz]);
        let result = if let Some(clear) = fields.next() {
            assert!(fields.next().is_none());
            segment_with_aperture(radius, k, even, clear.parse().unwrap(), p, d, budget)
                .expect("valid aperture fixture")
        } else {
            segment(radius, k, even, p, d, budget)
                .expect("valid fixture")
                .map_hit(|contact| ApertureContact {
                    contact,
                    clipped: false,
                })
        };
        match result {
            Search::Miss => println!("miss 0 0 0"),
            Search::Hit(ApertureContact {
                contact: c,
                clipped,
            }) => {
                let kind = if c.grazing { "grazing" } else { "incident" };
                let prefix = if clipped { "clipped-" } else { "" };
                println!(
                    "{prefix}{kind} {:x} {:x} 0",
                    c.lower.to_bits(),
                    c.upper.to_bits()
                );
            }
            Search::Unresolved {
                bounds: [a, b],
                splits,
            } => println!("unresolved {:x} {:x} {splits}", a.to_bits(), b.to_bits()),
        }
    }
}
