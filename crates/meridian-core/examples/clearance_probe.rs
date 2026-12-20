//! W11. Read a pair of plane or paraboloid bases with A4 and A6, in SI.
//! See tools/check_clearance.py for exact independent minima.
use meridian_core::conic::clearance::{Issue, Sheet, check};
use std::io::{self, BufRead};

fn sheet(values: &[f64]) -> Sheet<'_> {
    let [vertex_m, semi_diameter_m, radius, ..] = *values else {
        panic!("expected vertex, aperture and radius")
    };
    Sheet {
        vertex_m,
        semi_diameter_m,
        radius_m: (radius != 0.).then_some(radius),
        k: -1.,
        even: &values[3..],
    }
}

fn main() {
    let budget = std::env::args()
        .nth(1)
        .expect("expected a split budget")
        .parse()
        .expect("expected an unsigned integer");
    for line in io::stdin().lock().lines() {
        let values: Vec<f64> = line
            .unwrap()
            .split_whitespace()
            .map(|field| field.parse().expect("expected a binary64 input"))
            .collect();
        assert_eq!(values.len(), 10);
        match check(&[sheet(&values[..5]), sheet(&values[5..])], budget) {
            Ok(()) => println!("clear"),
            Err(Issue::Conflict {
                first: 0,
                second: 1,
                height_m,
            }) => println!("conflict {height_m}"),
            Err(Issue::Unresolved {
                first: 0,
                second: 1,
                heights_m: [lo, hi],
            }) => println!("unresolved {lo} {hi}"),
            other => panic!("unexpected clearance verdict {other:?}"),
        }
    }
}
