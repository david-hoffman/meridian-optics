"""Exact W12 and W14 references for pure conics. Coordinates are vertex-local in metres."""

from fractions import Fraction
from math import isfinite, lcm
from struct import pack, unpack


def _integers(*values):
    """Clear rational denominators with one positive factor."""
    scale = lcm(*(x.denominator for x in values))
    return tuple(x.numerator * (scale // x.denominator) for x in values)


def _sign(a, b, d):
    """Sign of a + b sqrt(d) for integers and nonnegative d."""
    if b == 0 or d == 0:
        return (a > 0) - (a < 0)
    if a == 0 or (a > 0) == (b > 0):
        return 1 if b > 0 else -1
    diff = a*a - b*b*d
    return ((diff > 0) - (diff < 0)) * (1 if a > 0 else -1)


def _float(bits):
    return unpack('>d', pack('>Q', bits))[0]


def reference(radius, k, origin, delta):
    """Return (kind, lower, upper) for the incident or tangent root in (0,1].

    The ray is origin + t*delta, with delta_z > 0. No aperture applies.
    Endpoints are equal or adjacent binary64 values. Zero can bound a
    positive subnormal root from below. A miss returns ('miss', 0., 0.).
    """
    return _contact(radius, k, origin, delta, None)


def aperture_reference(radius, k, semi_diameter, origin, delta):
    """Apply a circular aperture at the exact W12 contact, including its rim.

    Clipping preserves both parameter bounds and prefixes the contact kind
    with 'clipped-'. Malformed geometry returns ('invalid', 0., 0.).
    """
    invalid = ('invalid', 0., 0.)
    if semi_diameter is None or not isfinite(semi_diameter) or semi_diameter <= 0:
        return invalid
    try:
        return _contact(radius, k, origin, delta, Fraction(semi_diameter))
    except ValueError:
        return invalid


def _contact(radius, k, origin, delta, aperture):
    inputs = (radius, k, *origin, *delta)
    if (len(origin) != 3 or len(delta) != 3 or radius is None
            or not all(map(isfinite, inputs)) or radius == 0 or delta[2] <= 0):
        raise ValueError('Expected finite inputs, nonzero R and positive delta_z')
    r, k, x, y, z, dx, dy, dz = map(Fraction, inputs)
    s = 1 if r > 0 else -1
    beta = 1 + k
    if aperture is not None and beta*aperture**2 > r*r:
        raise ValueError('The aperture extends outside the real conic domain')
    miss = ('miss', 0., 0.)

    # Scale s*(x^2 + y^2 + beta*z^2 - 2*r*z) to A*t^2 + 2*B*t + C.
    # Its derivative has the incidence sign on the selected sheet.
    A, B, C = _integers(s*(dx*dx + dy*dy + beta*dz*dz),
                        s*(x*dx + y*dy + (beta*z - r)*dz),
                        s*(x*x + y*y + beta*z*z - 2*r*z))
    # Represent the eligible root as (n + m sqrt(D))/q with q > 0.
    if A == 0:
        if B >= 0:  # Outgoing or constant. No such conic contains a line.
            return miss
        n, m, D, q = C, 0, 0, -2*B
        kind = 'incident'
    else:
        D = B*B - A*C
        if D < 0:
            return miss
        # A*t + B = -sqrt(D), independent of the ordering of the two roots.
        m = -1 if A > 0 else 1
        n, q = m*B, abs(A)
        kind = 'grazing' if D == 0 else 'incident'

    def compare(t):
        a, b = t.as_integer_ratio()
        return _sign(n*b - q*a, m*b, D)

    if compare(0.) <= 0 or compare(1.) > 0:
        return miss
    # Vertex sheet requires |R| - s*beta*(z + dz*t) >= 0, rim included.
    u, v = _integers(abs(r) - s*beta*z, -s*beta*dz)
    if _sign(u*q + v*n, v*m, D) < 0:
        return miss

    if aperture is not None:
        # The squared radial excess is a + b*t + c*t^2 up to positive scale.
        # Multiply by q^2 and evaluate at the algebraic root, before rounding.
        a, b, c = _integers(x*x + y*y - aperture**2,
                            2*(x*dx + y*dy), dx*dx + dy*dy)
        constant = a*q*q + b*n*q + c*(n*n + m*m*D)
        radical = m*(b*q + 2*c*n)
        if _sign(constant, radical, D) > 0:
            kind = 'clipped-' + kind

    # Unsigned bit patterns increase monotonically between +0 and +1.
    lo, hi = 0, 0x3ff0000000000000
    while hi - lo > 1:
        mid = (lo + hi) // 2
        if compare(_float(mid)) > 0:
            lo = mid
        else:
            hi = mid
    upper = _float(hi)
    return kind, upper if compare(upper) == 0 else _float(lo), upper
