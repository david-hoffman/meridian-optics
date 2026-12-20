//! W14. Read R K semi-diameter x y z dx dy dz in vertex-local SI.
use meridian_core::conic::{Error, intersection::segment_with_aperture};
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let [r, k, clear, x, y, z, dx, dy, dz]: [f64; 9] =
            std::array::from_fn(|_| fields.next().unwrap().parse().unwrap());
        assert!(fields.next().is_none());
        match segment_with_aperture(r, k, clear, [x, y, z], [dx, dy, dz]) {
            Err(Error::OutsideDomain | Error::InvalidInput) => println!("invalid 0 0"),
            Err(Error::Numerical) => panic!("non-isolated contact in fixture"),
            Ok(None) => println!("miss 0 0"),
            Ok(Some(hit)) => {
                let c = hit.contact;
                let prefix = if hit.clipped { "clipped-" } else { "" };
                let kind = if c.grazing { "grazing" } else { "incident" };
                println!(
                    "{prefix}{kind} {:x} {:x}",
                    c.lower.to_bits(),
                    c.upper.to_bits()
                );
            }
        }
    }
}
