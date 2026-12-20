"""Exact clearance classifications for plane and paraboloid sheet pairs.

The generator preserves the original binary64 inputs. Classification uses
exact rational arithmetic after those inputs have been converted to Fraction.
"""
from fractions import Fraction as Q
from math import inf, isfinite, isqrt, nextafter


def exact_minimum(left, right):
    """Return classification, location, exact witness, minimum and endpoints."""

    def terms(sheet):
        z, height, radius, a4, a6 = map(Q, sheet)
        assert height > 0
        curvature = Q(1, 2) / radius if radius else Q(0)
        return z, curvature, a4, a6

    d, c, a, b = (y - x for x, y in zip(terms(left), terms(right)))
    assert d > 0
    upper = Q(min(left[1], right[1])) ** 2
    candidates = {Q(0), upper}

    # The axial gap is cubic in u=h² and its derivative is quadratic.
    # For these selected mixed cases, any nonnegative discriminant is a
    # rational square. Verify that property before using the exact roots.
    roots = []
    if not c:
        if b:
            roots.append(-2 * a / (3 * b))
    elif not b:
        if a:
            roots.append(-c / (2 * a))
    else:
        discriminant = a * a - 3 * b * c
        if discriminant >= 0:
            root = Q(isqrt(discriminant.numerator), isqrt(discriminant.denominator))
            assert root * root == discriminant
            roots += [(-a - root) / (3 * b), (-a + root) / (3 * b)]

    for u in roots:
        assert c + 2 * a * u + 3 * b * u * u == 0
        if 0 < u < upper:
            candidates.add(u)

    def gap(u):
        return d + c * u + a * u**2 + b * u**3

    value, u = min((gap(u), u) for u in candidates)
    where = 'axis' if u == 0 else 'rim' if u == upper else 'interior'
    classification = 'clear' if value > 0 else 'touch' if value == 0 else 'cross'
    return classification, where, u, value, d, gap(upper)


def sheet(z, H, R=0, A4=0, A6=0):
    values = tuple(map(float, (z, H, R, A4, A6)))
    assert all(map(isfinite, values))
    return values


def pairs():
    # W04 polynomial bump in metres: these pairs share the same three sheets.
    left = sheet(0, .002, 0, 2.5e8, -6.25e13)
    middle = sheet(.00025, .00075)
    right = sheet(.0005, .002)
    for label, first, second in [('L-M', left, middle),
                                 ('M-R', middle, right),
                                 ('L-R', left, right)]:
        yield 'W04-' + label, 'ordinary', first, second
    yield 'W04-detector-clear', 'ordinary', left, sheet(.000625, .002)

    # Power-of-two scaling keeps normalized dyadic lengths and coefficients
    # exact through the translated vertex and polynomial construction.
    for e in (-190, -80, -10, 0, 40, 90, 190):
        scale = 2.0**e
        tier = 'extreme' if abs(e) > 170 else 'ordinary'
        for zoff in (-4, 0, 16):
            def scaled_sheet(z, H, a, b):
                return sheet((zoff + z) * scale, H * scale, 0,
                             a / (scale**3), b / (scale**5))

            shapes = [
                ('well', -3, 2, .75, 1.25), ('above', -3, 2, 1.25, 1.25),
                ('ridge', 3, -2, .5, 1.25), ('ridge_rim', 3, -2, .5, 1.5),
                ('narrow', -3, 2, .75, .5), ('shoulder', -3, 2, .25, .875),
                ('flat', 0, 0, .25, 1), ('quartic', -1, 0, .875, 1),
                ('sextic', 0, -1, 1.125, 1), ('opposed', -1, 1, .125, 1),
                ('both_negative', -1, -1, 1.5, 1),
                ('both_positive', 1, 1, .25, 1),
            ]
            for name, a, b, d, H in shapes:
                # Four decompositions of one gap, with both aperture orderings.
                decompositions = [(0, 0), (-a, -b), (-a / 2, -b / 2), (.5, -.125)]
                for j, (a0, b0) in enumerate(decompositions):
                    if a == b == 0 and j in (1, 2):
                        continue
                    first_height = H if j % 2 else H + .25
                    second_height = H + .25 if j % 2 else H
                    yield (f'{name}.e{e}.z{zoff}.p{j}', tier,
                           scaled_sheet(0, first_height, a0, b0),
                           scaled_sheet(d, second_height, a + a0, b + b0))

    # Include exact tangencies and their neighboring representable vertices.
    # The second family first reaches its zero gap at h=1/2.
    for e in (-100, -10, 0, 80):
        scale = 2.0**e
        for k, step in [(-1, 0.), (0, None), (1, inf)]:
            def vary(value):
                return value if step is None else nextafter(value, step)

            for side in (0, 1):
                left = sheet(0, 1.25 * scale, 0, 3 / scale**3, -2 / scale**5)
                right = (sheet(vary(scale), 1.25 * scale) if side == 0 else
                         sheet(vary(scale), 1.25 * scale, 0, -3 / scale**3,
                               2 / scale**5))
                yield (f'tangent.e{e}.ulp{k}.side{side}', 'boundary',
                       left if side == 0 else sheet(0, 1.25 * scale), right)
                height = vary(.5 * scale)
                yield (f'narrow-rim.e{e}.ulp{k}.side{side}', 'boundary',
                       sheet(0, height if side == 0 else 1.25 * scale,
                             0, 3 / scale**3, -2 / scale**5),
                       sheet(5 * scale / 32, 1.25 * scale if side == 0 else height))
                # Non-dyadic critical u: classify the actual binary64 vertex gap.
                distance = vary(float(Q(4, 27)) * scale)
                yield (f'nondyadic.e{e}.ulp{k}.side{side}', 'boundary',
                       sheet(0, scale, 0, 1 / scale**3, -1 / scale**5)
                       if side == 0 else sheet(0, scale),
                       sheet(distance, scale) if side == 0 else
                       sheet(distance, scale, 0, -1 / scale**3, 1 / scale**5))

    # Pure paraboloids and mixed bases, including two positive derivative roots.
    for e in (-40, -10, 0, 40):
        scale = 2.0**e
        for j, (r1, r2) in enumerate([(.5, 0), (0, -.5), (1, -1),
                                      (-1, 1), (1, 1), (-.25, 0)]):
            for d in (.75, 1., 1.25):
                tier = 'boundary' if j < 3 and d == 1 else 'ordinary'
                yield (f'parabola.e{e}.r{j}.d{d}', tier,
                       sheet(0, scale, r1 * scale),
                       sheet(d * scale, 1.5 * scale, r2 * scale))
        for sign, d0 in [(1, 1 / 8), (-1, 11 / 128)]:
            for offset in (-1 / 32, 0, 1 / 32):
                tier = 'boundary' if offset == 0 else 'ordinary'
                yield (f'two-turns.e{e}.sign{sign}.off{offset}', tier,
                       sheet(0, 1.125 * scale, -sign * scale),
                       sheet((d0 + offset) * scale, 1.25 * scale,
                             sign * 2 * scale, -sign * 1.875 / scale**3,
                             sign / scale**5))
        for d in (.75, 1., 1.25):
            tier = 'boundary' if d == 1 else 'ordinary'
            yield (f'quartic-turn.e{e}.d{d}', tier,
                   sheet(0, 1.5 * scale, .25 * scale),
                   sheet(d * scale, 1.5 * scale, 0, 1 / scale**3))

    # Tiny terms expose binary64 cancellation in coefficient and vertex
    # subtraction even when their exact rational minimum remains nonzero.
    for sign in (-1, 1):
        for k in (60, 100, 500, 1074):
            q = sign * 2.0**(-k)
            yield (f'coefficient-tail.{sign}.{k}', 'boundary',
                   sheet(0, 1, 0, 1), sheet(1, 1, 0, q))
            yield (f'vertex-tail.{sign}.{k}', 'boundary',
                   sheet(-q, 1, 0, 1), sheet(1, 1))
    for sign in (-1, 1):
        z = sign * 2.0**50
        for d in (.75, 1., 1.25):
            yield (f'translated.{sign}.{d}', 'boundary',
                   sheet(z, 1.25, 0, 3, -2), sheet(z + d, 1.25))

    # The exact gaps stay finite although naive squares or powers overflow,
    # underflow, or lose a subnormal difference.
    for d in (.75, 1., 1.25):
        height = 2.0**(-256)
        yield (f'coefficient-overflow.{d}', 'extreme',
               sheet(0, height, 0, 2.0**1023),
               sheet(d, height, 0, -2.0**1023))
        for e in (-500, 500):
            height = 2.0**e
            yield (f'power-overflow-or-underflow.{e}.{d}', 'extreme',
                   sheet(0, height, 0, 2.0**(-2 * e)),
                   sheet(d * 2.0**(2 * e), height))
        height = 2.0**(-518)
        yield (f'subnormal-gap.{d}', 'extreme', sheet(0, height, 0, 2.0**1000),
               sheet(d * 2.0**(-1072), height))

    # H²/(2R) can remain finite when H² itself is not representable.
    for e in (-600, 600):
        height = 2.0**e
        for d in (.375, .5, .625):
            yield (f'parabola-scale.{e}.{d}', 'extreme',
                   sheet(0, height, height), sheet(d * height, height))
