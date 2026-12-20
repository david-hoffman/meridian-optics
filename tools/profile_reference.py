"""W08. Independent point profiles and adversarial controls in SI units."""

from decimal import Decimal, localcontext
from fractions import Fraction
from itertools import product
import math
from random import Random
from typing import NamedTuple, Optional


class Case(NamedTuple):
    family: str
    radius: Optional[float]
    k: float
    x: float
    y: float
    even: tuple = ()  # A4 in m⁻³, A6 in m⁻⁵, …
    scale: float = 1.0  # Uniform length scaling of an original SI case.


def decimal(x):
    return Decimal(x.numerator) / Decimal(x.denominator)


def root(x):
    """Keep perfect squares rational, including exact cancellation at a rim."""
    a, b = math.isqrt(x.numerator), math.isqrt(x.denominator)
    if a*a == x.numerator and b*b == x.denominator:
        return Fraction(a, b)
    return decimal(x).sqrt()


def height(x, y):
    # D12 rounds height once. Verify the rounded root against both
    # exact squared midpoints, independently of the compensated CPU norm.
    u = x*x + y*y
    if not u:
        return Fraction(0)
    h = float(root(u))
    if not math.isfinite(h):
        raise OverflowError
    for step in (-1, 1):
        other = math.nextafter(h, math.inf if step > 0 else 0.)
        adjacent = Fraction(other) if math.isfinite(other) else 2**1024
        midpoint = (Fraction(h) + adjacent) / 2
        delta = u - midpoint*midpoint
        if not delta:
            return Fraction(float(midpoint))  # ties to even
        if step*delta > 0:
            return Fraction(other)
    return Fraction(h)


def profile(case, digits):
    """Return (status, rounded h, (sag, Nx, Ny, Nz)) for a vertex-sheet point."""
    _, radius, k, x, y, even, _ = case
    if radius is not None and (radius == 0 or not math.isfinite(radius)):
        return 'InvalidInput', None, ()
    if not all(map(math.isfinite, (k, x, y, *even))):
        return 'InvalidInput', None, ()
    if radius is None and not any(even):
        # A flat plane needs no transverse norm, even if it would overflow.
        return 'Ok', None, (0., 0., 0., -1.)
    with localcontext() as ctx:
        ctx.prec = digits
        x, y, beta = Fraction(x), Fraction(y), 1 + Fraction(k)
        try:
            h = height(x, y)
        except OverflowError:
            return 'Numerical', None, ()
        if not h:
            return 'Ok', 0., (0., 0., 0., -1.)
        # Direct powers and radial derivatives. No intermediate binary64 powers.
        p = dp = Fraction(0)
        for i, a in enumerate(even):
            j = 4 + 2*i
            p += Fraction(a) * h**j
            dp += j * Fraction(a) * h**(j-1)
        if radius is None:
            sag, slope = decimal(p), decimal(dp)
        else:
            r = Fraction(radius)
            z = beta*h*h/(r*r)
            if z > 1:
                return 'OutsideDomain', float(h), ()
            # Direct root B = R(1-q)/beta. Allow for loss of leading
            # digits in 1-q, leaving the requested precision near the axis.
            if z:
                ctx.prec += max(0, -decimal(abs(z)).adjusted())
            q = root(1-z)
            if isinstance(q, Fraction):
                base = r*(1-q)/beta if beta else h*h/(2*r)
                sag = decimal(base+p)
                slope = decimal(h/(r*q)+dp) if q else None
            else:
                sag = decimal(r/beta)*(1-q)+decimal(p)
                slope = decimal(h/r)/q+decimal(dp)
        # Incident normal from radial and azimuthal tangents. D08 uses
        # original x,y with rounded h. Only an exact rim is horizontal.
        if slope is None:
            sign = 1 if radius > 0 else -1
            a, b, c = decimal(sign*x), decimal(sign*y), Decimal(0)
        else:
            a, b, c = slope*decimal(x/h), slope*decimal(y/h), Decimal(-1)
        length = (a*a + b*b + c*c).sqrt()
        precise = sag, a/length, b/length, c/length
        out = tuple(map(float, precise))
        if any(not math.isfinite(f) or f == 0 and v != 0 for f, v in zip(out, precise)):
            return 'Numerical', float(h), ()
        return 'Ok', float(h), out


def pins():
    largest = math.nextafter(math.inf, 0.)
    yield Case('flat', None, 0., largest, largest)
    yield Case('range', largest, 0., largest, largest)
    # A one-step change in rounded h separates the conic miss from its rim.
    for r in (.0625, math.nextafter(.0625, math.inf)):
        yield Case('D12', r, 3., .01875, .025000000000000005)
    yield Case('ellipsoid', .005, -.64, .003, .004)
    yield Case('wide', .005, -.64, .006, 0.)
    yield Case('axial-poly', .02, -1., .003, .004, (1e5, -8e8))
    yield Case('skew', -.03, .5, .0031288812198142424, .003922671268111455, (3000., -1e7))
    yield Case('paraboloid', -.02, -1., .003, .004)
    yield Case('hyperboloid', -.004, -2., -.006, .008)
    yield Case('bump', None, 0., .002, 0., (2.5e8, -6.25e13))
    yield Case('bump-peak', None, 0., .0016329931618554521, 0., (2.5e8, -6.25e13))
    yield Case('rim-poly', .01, 3., .005, 0., (1e6,))
    yield Case('tiny-k-in', 2.**-7, -2.**-54, 2.**-7, 0.)
    yield Case('tiny-k-out', 2.**-7, 2.**-54, 2.**-7, 0.)
    yield Case('flat', 1e9, 2., .001, 0.)
    yield Case('range', None, 0., 2.**-200, 0., (0., 2.**1000))
    yield Case('range', None, 0., 2.**180, 0., (0., 2.**-1000))
    yield Case('range', None, 0., 1., 0., (2.**900,))
    yield Case('range', 1., -2., 2.**600, 0.)
    yield Case('degree-eight', None, 0., .001, 0., (0., 0., 1e20))
    # Test rounding to the least subnormal on both transverse axes.
    for a4 in (9/64, .15):
        for tiny in (-math.ulp(0.), math.ulp(0.)):
            yield Case('range', None, 0., tiny, 1., (a4,))
            yield Case('range', None, 0., 1., tiny, (a4,))
    yield Case('D08', 2.**-6, 3., 2.**-7, 2.**-37)


def neighbors(v):
    return math.nextafter(v, -math.inf), v, math.nextafter(v, math.inf)


def stationary():
    """W10. Cancel base sag B and its derivative at u = h² = 1 m² before scaling."""
    shapes = ((7., 47.), (1., -2.), (2., 0.), (1., -1.), (1., -.01),
              (1., -2.**-34), (4., 1.), (2., -3.720973920347427),
              (1.625, .125), (11., 5.), (64., 2.), (1.5, 1.125))
    for radius, k in shapes:
        # A4 u² = u B' − 3B, A6 u³ = 2B − u B'. Compute only the
        # coefficient centers here. profile() solves the rounded cases.
        with localcontext() as ctx:
            ctx.prec = 160
            r = Decimal(radius)
            w = (r*r - (1 + Decimal(k))).sqrt()
            b, db = 1 / (r + w), 1 / (2*w)
            a4, a6 = float(db - 3*b), float(2*b - db)
        for sign, exponent in product((-1, 1), (-160, -8, 0, 12, 160)):
            h = 2.**exponent
            directions = ((h, 0.), (0., -h), (.6*h, .8*h), (-.8*h, .6*h))
            fourth = neighbors(math.ldexp(sign*a4, -3*exponent))
            sixth = neighbors(math.ldexp(sign*a6, -5*exponent))
            for (x, y), a, c in product(directions, fourth, sixth):
                yield Case('stationary', sign*radius*h, k, x, y, (a, c), h)


def cases():
    # W09. A fourth-order term almost cancels the conic. Scale all
    # lengths together. A4 has units m^-3 and K is dimensionless.
    for exponent in (0, -100, 80):
        scale = 2.**exponent
        h = 7.648238549872457e28 * scale
        r = 1.1704325305809515e29 * scale
        a = math.ldexp(-5.912570111536066e-88, -3*exponent)
        for sign in (1, -1):
            for x, y in ((-h, 0.), (0., h)):
                for a4 in (a, math.nextafter(a, -math.inf), math.nextafter(a, math.inf)):
                    yield Case('opposed', sign*r, -3.720973920347427, x, y, (sign*a4,), scale)
    yield from pins()
    for i in range(61):
        h = i/10000
        for x, y in ((h, 0.), (.6*h, .8*h), (-.8*h, .6*h), (-.6*h, -.8*h), (.8*h, -.6*h)):
            yield Case('focus', .005, -.64, x, y)
    for i in range(1, 101):
        for r in (-i*.001, i*.001):
            for k, rim in ((0., abs(r)), (3., abs(r)/2)):
                for h in neighbors(rim):
                    yield Case('rim', r, k, h, 0., (0., -0.))
    # D09 nearest-radius examples and a point just outside in exact x²+y².
    for x, y, rho in ((-.0021018576628560257, -.0008706179501327818, .002275034340400162),
                      (.002217641669591221, .0009185772560283979, .00240035804620894),
                      (2.**-7, 2.**-37, 2.**-7)):
        for scale in (2.**-900, 1., 2.**900):
            for a, b in ((x,y), (y,-x), (-x,-y), (-y,x)):
                for k in (0., 3.):
                    for r in neighbors(rho if k == 0 else 2*rho):
                        yield Case('D08', r*scale, k, a*scale, b*scale, scale=scale)
    ratios = [(j, 1) for j in range(2, 18)] + [(1, 2), (3, 4), (5, 4), (7, 8), (9, 16)]
    for r, h in ratios:
        for sign in (-1, 1):
            for k in neighbors((r/h)**2 - 1.):
                yield Case('K-rim', sign*r/1024., k, h/1024., 0.)
    for k in (-1+2.**-53, -1., -1-2.**-52, -1+2.**-52):
        for h in neighbors(2.**19):
            yield Case('parabolic', 2.**-7, k, h, 0.)
    for case in pins():
        if case.family in ('axial-poly', 'skew', 'ellipsoid', 'bump-peak'):
            for e in (-190, -90, 90, 190):
                scale = 2.**e
                even = tuple(math.ldexp(a, -(3+2*j)*e) for j, a in enumerate(case.even))
                r = None if case.radius is None else case.radius*scale
                yield Case('scale', r, case.k, case.x*scale, case.y*scale, even, scale)

    for args in [(None, -.9, 12., -4.), (None, 0., 0., -0., (1e220,)),
                 (-.01, 3., -.005, 0., (1e6,)),
                 (2.**-600, -2., 2.**-600, 0.), (2.**600, -2., 2.**600, 0.),
                 (2.**-1074, -2., 1., 0.), (2.**-900, -1., 2.**-50, 0.),
                 (None, 0., .5, 0., (2.**900, 0., -2.**904)),
                 (None, 0., 1., 0., (2.**900, 1., -2.**900)),
                 (1., -1., 1., 0., (-.25,)), (2.**100, -.5, 1., 0., (-2.**-101,)),
                 (2.**-7, -2.**-1074, 2.**-7, 0.), (2.**-7, 2.**-1074, 2.**-7, 0.),
                 (.02, -1., 2.**600, 0.), (None, 0., 2.**600, 0., (1.,)),
                 (None, 0., 2.**-600, 0., (1.,))]:
        yield Case('range', *args)
    rng = Random(156)
    def draw():
        return 2*rng.random()-1
    for i in range(400):
        r = (1 if i % 2 else -1)*(.003+.1*rng.random())
        x, y = abs(r)*draw(), abs(r)*draw()
        even = tuple(.3*draw()/abs(r)**(3+2*j) for j in range(i % 4))
        yield Case('mixed', r if i % 9 else None, 3.*draw(), x, y, even)
    for r in (0., -0., math.inf, -math.inf, math.nan):
        yield Case('invalid', r, 0., 0., 0.)
    for v in (math.inf, -math.inf, math.nan):
        for j in range(4):
            args = [0., .001, .002, 1.]
            args[j] = v
            yield Case('invalid', .01, *args[:3], (0., args[3]))
    yield from adversarial()
    yield from cancellation()


def adversarial():
    rng = Random(89002)
    for _ in range(200):
        h = .0001+.05*rng.random()
        r = h*(.15+2.5*rng.random())
        critical = float((Fraction(r)/Fraction(h))**2-1)
        for k in neighbors(critical):
            yield Case('critical', r, k, h, 0.)
    for order in (4, 6, 8, 10, 14, 20):
        for p in (-200, -100, -65, -12, 5, 65, 100, 200):
            for slope_power in (-600, -50, 0, 50, 600):
                e = slope_power-(order-1)*p
                if -1074 <= e <= 1023:
                    even = (0.,)*(order//2-2) + (2.**e,)
                    yield Case('range', None, 0., 2.**p, 0., even)
    for e in (-1000, -680, -320, -180, -64, -5, 0, 5, 64, 180, 320, 680, 1000):
        for k in (-1., -2., -1.25, 0., 1.):
            for p in (-800, -180, -65, -1, 0, 1, 65, 180, 800):
                yield Case('range', 2.**e, k, 2.**p, 0.)

    for e in (20, 40, 50, 54, 60, 80, 150, 500, 900):
        c = 2.**e
        for terms in ((c, 1., -c), (1., -c, c), (c, -c, 1.), (c, 1., -c/2), (c, -2*c, c)):
            yield Case('sum', None, 0., 1., 0., terms)


def cancellation():
    rng = Random(89004)
    for _ in range(300):
        e = rng.choice((30, 50, 53, 62, 80, 120, 180, 200, 250, 512, 900))
        c = math.ldexp(1+rng.random(), e)
        for terms in ((c,.25,-c), (c,.5,-math.nextafter(c,0.)), (1.,-c,c),
                      (-c,c,.5), (c,0.,-c,-c,0.,c)):
            yield Case('sum', None, 0., 1., 0., terms)

    # h^4 (1-h²)^n vanishes to high order at unit height.
    for n in range(2, 18):
        terms = tuple(float((-1)**j*math.comb(n,j)) for j in range(n+1))
        for h in (math.nextafter(1., math.inf), 1., math.nextafter(1., 0.), 1+2.**-25):
            yield Case('repeated-root', None, 0., h, 0., terms)

    # Cancel the first one, two or three terms of the conic series at h=1.
    for e in (1, 4, 8, 16, 22, 30, 40, 60, 70, 100, 120):
        for k in (0., -.5, .5, 1.):
            terms = (-.5/2.**e, -(1+k)/8*2.**(-3*e), -(1+k)**2/16*2.**(-5*e))
            for n in (1, 2, 3):
                yield Case('series', 2.**e, k, 1., 0., terms[:n])
