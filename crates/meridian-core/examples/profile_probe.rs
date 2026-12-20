//! Batch bridge for tools/check_profile.py. Use exact binary64 bits on both sides.
//! Each line is radius (or '-' for a plane), K, x, y and optional A4, A6, ...

use meridian_core::conic::{Error, Point, evaluate};
use std::io::{self, BufRead, Write};

fn number(s: &str) -> io::Result<f64> {
    if s.len() != 16 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "expected 16 hex digits",
        ));
    }
    u64::from_str_radix(s, 16)
        .map(f64::from_bits)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn sample(line: &str) -> io::Result<Result<Point, Error>> {
    let mut fields = line.split_ascii_whitespace();
    let missing = || io::Error::new(io::ErrorKind::InvalidData, "expected radius, K, x and y");
    let radius = match fields.next().ok_or_else(missing)? {
        "-" => None,
        r => Some(number(r)?),
    };
    let k = number(fields.next().ok_or_else(missing)?)?;
    let x = number(fields.next().ok_or_else(missing)?)?;
    let y = number(fields.next().ok_or_else(missing)?)?;
    let coefficients = fields.map(number).collect::<io::Result<Vec<_>>>()?;
    Ok(evaluate(radius, k, &coefficients, [x, y]))
}

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        match sample(&line?)? {
            Ok(point) => {
                let [x, y, z] = point.normal.map(f64::to_bits);
                writeln!(
                    out,
                    "Ok {:016x} {x:016x} {y:016x} {z:016x}",
                    point.sag_m.to_bits()
                )?;
            }
            Err(error) => writeln!(out, "{error:?}")?,
        }
    }
    out.flush()
}
