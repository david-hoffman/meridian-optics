"""W14. Compare exact clipping, contact type and both binary64 bounds."""
from collections import Counter
from math import inf, ldexp, nextafter
from pathlib import Path
import subprocess

from check_segment import bits, cases
from segment_reference import aperture_reference

ROOT = Path(__file__).resolve().parents[1]


def neighbors(value):
    yield nextafter(value, -inf)
    yield value
    yield nextafter(value, inf)


def boundary_cases():
    # First the W04 tangency and a ray incident at the physical domain edge.
    for clear in (*neighbors(5.), 4.):
        yield 10., 3., clear, 5., 0., -.5, 0., 0., 4.
        yield 10., 3., clear, 8., 0., -.5, -9., 0., 9.
    for clear in neighbors(.75):
        yield 1., -2., clear, 0., 0., -.5, 1., 0., 1.
    for k in neighbors(0.):
        yield 1., k, 1., 2., 0., 0., 0., 0., 1.
    for exponent in (-1074, -1000, -500, 0, 500, 1018):
        def length(x):
            return ldexp(x, exponent)

        for clear in neighbors(length(5.)):
            # One axial hit and a skew ray with an irrational rim parameter.
            for r, p, d in ((13, (3, 4, 0), (0, 0, 2)),
                            (7, (-6, 1, 1), (12, 0, 12))):
                yield length(r), 0., clear, *(length(x) for x in p+d)
        for clear in neighbors(length(3.)):
            for sign in (1, -1):
                start = length(0 if sign > 0 else -2)
                for z in neighbors(start):
                    yield (length(5*sign), 0., clear, length(3+sign), 0., z,
                           length(-3*sign), 0., length(3))

    # A perturbation of either origin or direction can change the side of
    # the aperture without changing either of the two bounds on t=1/3.
    for exponent in range(4, 50):
        e = ldexp(1., -exponent)
        for z in neighbors(-e):
            yield 1., -1., 1., 2., 0., z, -3., 0., 3*(.5+e)
        for dz in neighbors(3*e):
            yield 1., -1., 1., 2., 0., .5-e, -3., 0., dz


def verify(inputs):
    if len(set(inputs)) != len(inputs):
        raise ValueError('Repeated aperture case')
    data = ''.join(' '.join(map(repr, case)) + '\n' for case in inputs)
    rows = subprocess.run(['cargo', 'run', '--offline', '--locked', '--quiet',
                           '--release', '-p', 'meridian-core', '--example', 'aperture_probe'],
                          input=data, text=True, stdout=subprocess.PIPE,
                          cwd=ROOT, check=True).stdout.splitlines()
    if len(rows) != len(inputs):
        raise ValueError('Expected one result per aperture case')
    counts = Counter()
    for i, (case, row) in enumerate(zip(inputs, rows)):
        r, k, clear, *ray = case
        kind, lo, hi = aperture_reference(r, k, clear, ray[:3], ray[3:])
        name, lower, upper = row.split()
        if (name, int(lower, 16), int(upper, 16)) != (kind, bits(lo), bits(hi)):
            raise ValueError(f'Case {i} {case} expected {kind} {lo.hex()} {hi.hex()}, got {row}')
        counts[kind] += 1
    print(f'W14 verified {len(inputs)} cases. {counts["incident"]} incident, '
          f'{counts["grazing"]} grazing, {counts["clipped-incident"]} clipped incident, '
          f'{counts["clipped-grazing"]} clipped grazing, {counts["miss"]} misses, '
          f'{counts["invalid"]} invalid.')


if __name__ == '__main__':
    verify(list(boundary_cases()))
    # Include every W12 control with a radius on the scale of the base.
    verify([(r, k, abs(r), *ray) for r, k, *ray in cases()])
