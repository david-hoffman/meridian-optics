"""W15. Compare clipping at the W13 contact with an exact sign query."""
from collections import Counter
from math import inf, ldexp, nextafter

from asphere_reference import reference
from check_asphere import bits, fixtures, hard_cases, probe, skew_cases


def neighbors(x):
    yield nextafter(x, -inf)
    yield x
    yield nextafter(x, inf)


def boundaries():
    # Reverse the W04 profile. The first contact clips and a later one clears.
    yield None, 0., -.25, 1/16, 0., 2., -7/16, 0., -2., .5, 1.
    # A different root at exactly t=1/2 meets the aperture. The chosen
    # contact is strictly inside the adjacent bracket and outside the
    # aperture. Exercise both the upper and lower endpoint coincidences.
    yield None, 0., -2., 1., 3., 0., -5+2.**-50, -4., 0., 8-2.**-49, 1.
    yield None, 0., 1.625, -1., .5, 0., .375+2.**-54, 1., 0., .5-2.**-53, 1.
    for a in neighbors(5.):
        # Nonzero A4 and A6 cancel on the circle with u=25. The positive
        # sphere has an irrational contact at x=-sqrt(24), y=1, z=x+7.
        yield 7., 0., -25/65536, 1/65536, -6., 1., 1., 12., 0., 12., a
    for a in neighbors(1.):
        # Repeated surface root at x=1, t=1/2. Then a simple surface
        # contact at a repeated *cylinder* root at t=1/3.
        yield None, 0., 1., 0., 0., 0., -3., 2., 0., 8., a
        for z in neighbors(0.):
            yield None, 0., 1., 0., -1., 1., z, 3., 0., 3., a
        # Subnormal parameter, with a cylinder crossing at the open start.
        for dx in (-1., 0., 1.):
            yield None, 0., 1., -1., 1., 0., nextafter(0., -1.), dx, 0., 8., a
    # Both distinct intersections with a tiny cylinder lie strictly
    # inside the contact bracket. No endpoint is inside the aperture.
    for a in (ldexp(1., -80), ldexp(1., -1074)):
        yield None, 0., 1., 1., -1., 0., -1., 3., 0., 3., a
    for power in (-90, 0, 90):
        length = ldexp(1., power)
        for radius, coefficient in ((None, .5), (1.25, .25), (-1.25, .75)):
            r = None if radius is None else length * radius
            a4 = ldexp(coefficient, -3 * power)
            a6 = ldexp(coefficient, -5 * power)
            for shift in (3, 10, 25, 48):
                e = ldexp(length, -shift)
                for z in neighbors(e):
                    yield (r, 0., a4, a6, 2*length, 0., z,
                           -3*length, 0., 3*(length-e), length)
                for dz in neighbors(3*e):
                    yield (r, 0., a4, a6, 2*length, 0., length-e,
                           -3*length, 0., dz, length)


def verify(cases, budgets):
    if len(set(cases)) != len(cases):
        raise ValueError('Repeated aperture case')
    bare = [row[:-1] for row in cases]
    ordinary = probe(bare, budgets)
    annotated = probe(cases, budgets)
    difficult = set(hard_cases())
    exact = []
    for r, k, a4, a6, x, y, z, dx, dy, dz, a in cases:
        kind, lo, hi = reference(r, k, a4, a6, (x, y, z), (dx, dy, dz), aperture=a)
        exact.append((kind, bits(lo), bits(hi), 0))
    for limit in budgets:
        counts = Counter()
        for i, expected in enumerate(exact):
            before, after = next(ordinary), next(annotated)
            kind, lo, hi, used = after
            if (kind.removeprefix('clipped-'), lo, hi, used) != before:
                raise ValueError(f'Aperture changed the search at {limit} splits for {cases[i]}')
            if kind == 'unresolved':
                if before != after or limit == 256 and bare[i] not in difficult:
                    raise ValueError(f'Unexpected pending interval for {cases[i]}')
            elif after != expected:
                raise ValueError(f'{cases[i]} returned {after}, expected {expected}')
            counts[kind] += 1
        print(f'W15 at {limit} splits checked {len(cases)} apertures. '
              f'{counts["incident"]} incident, {counts["grazing"]} grazing, '
              f'{counts["clipped-incident"]} clipped incident, '
              f'{counts["clipped-grazing"]} clipped grazing, '
              f'{counts["miss"]} misses, {counts["unresolved"]} unresolved.')


if __name__ == '__main__':
    verify(list(boundaries()), (0, 256))
    # W13 uses K <= 3. Half the absolute base radius is in the domain.
    launches = [*fixtures(), *hard_cases(), *skew_cases()]
    verify([(*row, abs(row[0])/2 if row[0] is not None else 1.)
            for row in launches], (16, 256))
