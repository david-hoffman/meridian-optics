//! W13. Read a split budget, radius (or "plane"), K, A4, A6 and p, delta.
use meridian_core::conic::intersection::asphere::{Search, segment};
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
        assert!(fields.next().is_none());
        match segment(radius, k, [a4, a6], [x, y, z], [dx, dy, dz], budget).expect("valid fixture")
        {
            Search::Miss => println!("miss 0 0 0"),
            Search::Hit(c) => {
                let kind = if c.grazing { "grazing" } else { "incident" };
                println!("{} {:x} {:x} 0", kind, c.lower.to_bits(), c.upper.to_bits());
            }
            Search::Unresolved {
                bounds: [a, b],
                splits,
            } => println!("unresolved {:x} {:x} {splits}", a.to_bits(), b.to_bits()),
        }
    }
}
