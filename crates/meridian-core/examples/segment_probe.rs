//! W12. Read R K x y z dx dy dz per line. Coordinates in metres.
//! Emit the kind of contact and the binary64 words of the two bounds.
use meridian_core::conic::intersection::segment;
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let [r, k, x, y, z, dx, dy, dz]: [f64; 8] =
            std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
        assert!(fields.next().is_none());
        match segment(r, k, [x, y, z], [dx, dy, dz]).expect("valid reference inputs") {
            None => println!("miss 0 0"),
            Some(c) => {
                let kind = if c.grazing { "grazing" } else { "incident" };
                println!("{} {:x} {:x}", kind, c.lower.to_bits(), c.upper.to_bits());
            }
        }
    }
}
