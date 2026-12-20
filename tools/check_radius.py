"""D12. Check radial_distance against exact binary64 rounding intervals.

Run with Python 3.9+ and rustc. A temporary copy of the dependency-free
core crate gets a hex adapter so radial_distance can stay crate-private.
"""
import argparse
from collections import Counter
from itertools import islice
import math
from pathlib import Path
from random import Random
import re
import shutil
import struct
import subprocess
import tempfile


SIGN = 1 << 63
UNIT = 1 << 52
INF = 2047 * UNIT
MAX = INF - 1
SOURCE = Path(__file__).resolve().parents[1] / 'crates/meridian-core/src/lib.rs'


def bits(x):
    return int.from_bytes(struct.pack('>d', x), 'big')


def value(word):
    return struct.unpack('>d', word.to_bytes(8, 'big'))[0]


def quanta(word):
    """Nonnegative binary64 in units of 2⁻¹⁰⁷⁴. Extend +∞ to the virtual 2¹⁰²⁴."""
    exp, fraction = divmod(word, UNIT)
    return fraction if not exp else (UNIT + fraction) << (exp - 1)


def correct(x, y, h):
    """Does the exact norm of x,y fall in h's nearest-even rounding interval?"""
    x, y = x & (SIGN - 1), y & (SIGN - 1)
    if max(x, y) > INF:
        return (h & (SIGN - 1)) > INF  # Propagate NaN regardless of payload.
    if max(x, y) == INF:
        return h == INF
    if h == 0 or h > INF:
        return h == x == y == 0  # Includes the required positive zero.

    # Square twice the exact radius and each adjacent midpoint. Odd h loses
    # both ties. The lower edge of infinity owns its tie and has no upper bound.
    q = 4 * (quanta(x)**2 + quanta(y)**2)
    low = (quanta(h - 1) + quanta(h))**2
    if q < low or q == low and h % 2:
        return False
    if h == INF:
        return True
    high = (quanta(h) + quanta(h + 1))**2
    return q < high or q == high and h % 2 == 0


def triple(x):
    return math.nextafter(x, 0.), x, math.nextafter(x, math.inf)


def rotations(x, y):
    for a, b in ((x, y), (y, x)):
        for p, q in ((a, b), (-a, b), (a, -b), (-a, -b)):
            yield bits(p), bits(q)


def midpoints():
    # Odd M just above 2^53 is halfway between adjacent binary64 values.
    # Rotate (M,s) by a 3/4/5 triangle to make the squared norm M²+s².
    exponents = (-1074, -1060, -654, -452, -58, -53, 0, 341, 546, 970)
    for m in range(2**53 + 1, 2**53 + 4096, 2):
        for s in (-1, 0, 1):
            u, rem = divmod(3*m - 4*s, 5)
            if rem:
                continue
            v = (4*m + 3*s) // 5
            for e in exponents:
                yield 'above' if s else 'ties', bits(math.ldexp(u, e)), bits(math.ldexp(v, e))

    # (2p²)² + (2p)² = (2p²+1)² − 1. For integer subnormal quanta,
    # (t²)² + t² = (t² + 1/2)² − 1/4 is as close as possible to a tie.
    for p in range(2**26, 2**26 + 1024):
        for e in exponents:
            yield 'below', bits(math.ldexp(2*p*p, e)), bits(math.ldexp(2*p, e))
    for t in range(2**26 - 4096, 2**26 + 4096):
        yield 'tiny midpoints', t*t, t

    # The integer legs have hypotenuse 2^54−1. At this scale that is
    # halfway from the largest finite float to the next power of two.
    for x in triple(math.ldexp(6081690782099583, 970)):
        for y in triple(math.ldexp(16956756496728720, 970)):
            for u, v in rotations(x, y):
                yield 'overflow tie', u, v


def transitions():
    # sqrt and trig only seed inputs. Every answer uses exact integer checks.
    rng = Random(12010)
    for exp in range(2047):
        for frac in (0, 1, 2, 3, UNIT//2, UNIT//2 + 1, UNIT - 2, UNIT - 1, rng.getrandbits(52)):
            x = exp*UNIT + frac
            m = frac + UNIT if exp else frac
            if not m:
                continue
            # In local units x=m, y²=m+1/4 puts the norm at m+1/2.
            target = math.ldexp(math.sqrt(m + .25), max(0, exp - 1) - 1074)
            for y in triple(target):
                yield 'gap threshold', x, bits(y)
                yield 'reversed', bits(y) | SIGN, x

    # At a power of two the downward step is half the upward step.
    # Aim for the last midpoint before it, in the smaller units.
    for exp in range(2, 2047):
        for gap in (1, 2, 3, 4, 9, 100, 4096):
            m = 2*UNIT - gap
            four_y2 = (2*gap - 1) * (4*m + 2*gap - 1)
            target = math.ldexp(math.sqrt(four_y2) * .5, exp - 2 - 1074)
            for y in triple(target):
                yield 'binade', exp*UNIT - gap, bits(y)


def samples():
    for x, y in ((.01875, .025000000000000005),
                 (-.0021018576628560257, -.0008706179501327818),
                 (.002217641669591221, .0009185772560283979),
                 (2.**-7, 2.**-37), (.003, .004)):
        for e in (-900, 0, 900):
            for u, v in rotations(math.ldexp(x, e), math.ldexp(y, e)):
                yield 'pins', u, v
    yield from midpoints()
    special = [0, 1, 2, 3, 4, UNIT//2, UNIT - 1, UNIT, UNIT + 1, 2*UNIT - 1,
               2*UNIT, 1023*UNIT, MAX - 1, MAX, INF, INF + 1, INF + UNIT//2]
    for x in special:
        for y in special:
            for mask in (0, SIGN):
                yield 'special', x | mask, y | mask

    rng = Random(12009)
    for e in range(1, 2047):
        for gap in (0, 1, 2, 3, 12, 25, 26, 27, 28, 29, 32, 52, 53, 54, 511, 1073, 2045):
            x = e*UNIT + rng.getrandbits(52)
            y = max(0, e - gap)*UNIT + rng.getrandbits(52)
            yield 'gaps', x, y
    for _ in range(12288):
        x, y = rng.randrange(INF), rng.randrange(INF)
        yield 'random', x | (rng.getrandbits(1) << 63), y | (rng.getrandbits(1) << 63)
    for _ in range(4096):
        x, y = rng.randrange(2*UNIT), rng.randrange(2*UNIT)
        yield 'tiny', x, y
        yield 'large', MAX - x, MAX - y

    radii = [value(1), value(UNIT - 1), value(UNIT), value(UNIT + 1),
             *triple(1e-120), .0009375, .002275034340400162, .005, 1.,
             *triple(1e120), 1e308, value(MAX)]
    for r in radii:
        for i in range(719):
            t = math.tau*i/719
            yield 'angles', bits(r*math.cos(t)), bits(r*math.sin(t))
    yield from transitions()


ADAPTER = r"""
fn main() {
    use std::io::{BufRead, Write};
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace()
            .map(|s| f64::from_bits(u64::from_str_radix(s, 16).unwrap()));
        let h = radial_distance(words.next().unwrap(), words.next().unwrap());
        writeln!(out, "{:016x}", h.to_bits()).unwrap();
    }
}
"""


def check(program):
    total, errors = 0, Counter()
    stream = samples()
    while rows := list(islice(stream, 8192)):
        inputs = ''.join(f'{x:016x} {y:016x}\n' for _, x, y in rows)
        lines = subprocess.check_output([program], input=inputs, encoding='ascii').splitlines()
        if len(lines) != len(rows):
            raise ValueError('wrong response count')
        for (group, x, y), line in zip(rows, lines):
            if not re.fullmatch('[0-9a-f]{16}', line):
                raise ValueError('malformed radius')
            if not correct(x, y, int(line, 16)):
                if not errors[group]:
                    print(f'{group} mismatch at x={x:016x} y={y:016x} h={line}')
                errors[group] += 1
        total += len(rows)
    print(f'{total} checks, {sum(errors.values())} errors')
    if total != 251745 or errors:
        raise SystemExit(1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, default=SOURCE, help='path to meridian-core/src/lib.rs')
    args = parser.parse_args()
    # Enumerate before creating the temporary directory. Preserve nested
    # Rust module paths when adding the private adapter.
    sources = sorted(args.source.parent.rglob('*.rs'))
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder).resolve()
        for path in sources:
            target = root / path.relative_to(args.source.parent)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, target)
        lib = root / args.source.name
        with lib.open('a', encoding='utf8') as output:
            output.write(ADAPTER)
        program = root / 'probe'
        # Use the checkout's toolchain override when invoking rustc.
        subprocess.run(['rustc', '--edition=2024', '-O', lib, '-o', program],
                       cwd=Path(__file__).resolve().parents[1], check=True)
        check(program)


if __name__ == '__main__':
    main()
