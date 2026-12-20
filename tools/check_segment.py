"""W12. Verify signed conic contact and both endpoints against exact radicals."""
import argparse
from collections import Counter
from math import inf, ldexp, nextafter
from pathlib import Path
from random import Random
from struct import pack
import subprocess

from segment_reference import reference

ROOT = Path(__file__).resolve().parents[1]


def cases():
    # All coordinate values are integral multiples of the scale even at the
    # least subnormal. Include two sheets, rim, linear and constant equations.
    for exponent in (-1074, -1022, -500, 0, 500, 1018):
        for r, k, p, d in (
            (-5, 0, (3, 0, -12), (0, 0, 16)),
            (5, 0, (3, 0, -12), (0, 0, 16)),
            (20, 3, (16, 0, -1), (-6, 0, 6)),
            (20, 3, (10, 0, -1), (0, 0, 6)),
            (2, -2, (0, 0, -2), (2, 0, 2)),
            (2, -2, (0, 0, -1), (2, 0, 2)),
            (8, -1, (0, 0, -3), (0, 16, 16)),
            (8, -1, (0, 0, -4), (0, 16, 16)),
            (8, -1, (0, 0, -5), (0, 16, 16)),
        ):
            yield (ldexp(r, exponent), float(k), *(ldexp(v, exponent) for v in p + d))

    # A non-dyadic sheet boundary, tiny changes to beta and parameter underflow.
    for z in (nextafter(-0.5, -inf), -0.5, nextafter(-0.5, inf)):
        yield 10., 3., 8., 0., z, -9., 0., 9.
    for k in (-2.**-100, 0., 2.**-100):
        yield 1., k, 1., 0., 0., 0., 0., 2.
    yield 1., -1., 0., 0., -ldexp(1., -1074), 0., 0., 2.

    # A rational sphere contact with incident-facing normal (+/-3,0,-4)/5.
    # Perturb a direction component and K on either side of exact tangency.
    for r in (-5., 5.):
        for e in (-960, -12, 0, 23, 960):
            for t in (0., 0.125, 0.5, 1.):
                for dy in (-2., 0., 1.):
                    dx = 4. if r > 0 else -4.
                    p = (3. - t*dx, -t*dy, r/5 - t*3)
                    for vx in (nextafter(dx, -inf), dx, nextafter(dx, inf)):
                        for k in (-2.**-100, 0., 2.**-100):
                            yield (ldexp(r, e), k, *(ldexp(v, e) for v in (*p, vx, dy, 3.)))

    # Exercise both ordinary skew lines and widely separated binary exponents.
    rng = Random(12004)
    for mixed in (False, True):
        for _ in range(1024):
            def component():
                m = rng.getrandbits(52) | (1 << 52)
                e = rng.randrange(-1074, 1024) if mixed else 0
                return ldexp(m if rng.getrandbits(1) else -m, e - 52)

            r, k, x, y, z, dx, dy, dz = (component() for _ in range(8))
            yield r, k, x, y, -abs(z), dx, dy, 2*abs(dz) if not mixed else abs(dz)


def stress_cases():
    """Independent sweep of large exponent ranges and perturbed rim heights."""
    rng = Random(319056)

    def value():
        e = rng.randint(-1074, 1023)
        return ldexp(rng.uniform(1, 1.99999) * rng.choice((-1, 1)), e)

    for _ in range(7500):
        yield value(), value(), value(), value(), value(), value(), value(), abs(value())
    for _ in range(2200):
        r = rng.choice((-1., 1.)) * rng.randint(1, 48)
        root_beta = rng.choice((1., 2., 4., 8.))
        h, z = abs(r)/root_beta, r/(root_beta*root_beta)
        t = rng.choice((0.125, 0.25, 0.5, 1.))
        dx = (-1. if r > 0 else 1.) * rng.randint(1, 200)
        dz, dy = rng.randint(1, 200), rng.randint(-96, 96)
        start = z - dz*t
        for origin in (nextafter(start, -inf), start, nextafter(start, inf)):
            yield r, root_beta**2 - 1, h - dx*t, -dy*t, origin, dx, dy, dz


def check(inputs, rows):
    if len(inputs) != len(rows):
        raise ValueError(f'Expected {len(inputs)} results, received {len(rows)}')
    counts = Counter()
    for index, (case, row) in enumerate(zip(inputs, rows)):
        r, k, *line = case
        kind, lo, hi = reference(r, k, line[:3], line[3:])
        name, lower, upper = row.split()
        if (name, int(lower, 16), int(upper, 16)) != (kind, bits(lo), bits(hi)):
            raise ValueError(f'Case {index} {case} expected {kind} {lo.hex()} {hi.hex()}, got {row}')
        counts[kind] += 1
        counts['adjacent'] += lo != hi
    return counts


def bits(x):
    return int.from_bytes(pack('>d', x), 'big')


def verify(inputs, expected):
    if len(set(inputs)) != len(inputs):
        raise ValueError('Repeated segment in corpus')
    data = ''.join(' '.join(map(repr, case)) + '\n' for case in inputs)
    probe = subprocess.run(['cargo', 'run', '--quiet', '--locked', '--offline', '--release',
                            '-p', 'meridian-core', '--example', 'segment_probe'],
                           input=data, text=True, stdout=subprocess.PIPE, cwd=ROOT, check=True)
    counts = check(inputs, probe.stdout.splitlines())
    if counts != expected:
        raise ValueError(f'Unexpected segment corpus: {counts}')
    print(f'W12 checked {len(inputs)} segments. {counts["incident"]} incident, '
          f'{counts["grazing"]} grazing, {counts["miss"]} misses. '
          f'{counts["adjacent"]} adjacent brackets.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--stress', action='store_true', help='also vary the launch at 2,200 rims')
    options = parser.parse_args()
    verify(list(cases()), Counter(incident=891, grazing=103, miss=2195, adjacent=861))
    if options.stress:
        verify(list(stress_cases()), Counter(incident=4777, miss=9323, adjacent=2577))
