"""Exact segment contacts on centered conic bases with A4 and A6 terms.

The geometry uses Fractions. Sturm-Tarski queries use integer polynomials,
in ascending powers of t. The empty tuple represents the zero polynomial.
"""

from fractions import Fraction
from math import gcd, isfinite, lcm
from struct import pack, unpack


def _sum(*polys):
    result = [0] * max(map(len, polys))
    for p in polys:
        for i, a in enumerate(p):
            result[i] += a
    return tuple(result)


def _product(p, q):
    result = [0] * (len(p) + len(q) - 1)
    for i, a in enumerate(p):
        for j, b in enumerate(q):
            result[i+j] += a*b
    return tuple(result)


def _scale(p, factor):
    return tuple(a*factor for a in p)


def _derivative(p):
    return tuple(i*p[i] for i in range(1, len(p)))


def _primitive(p):
    """Clear denominators and content with a positive common scale."""
    denom = lcm(*(c.denominator for c in p))
    values = [c.numerator * (denom // c.denominator) for c in p]
    while values and not values[-1]:
        values.pop()
    common = gcd(*values)
    return tuple(c // common for c in values)


def _remainder(p, q):
    """Return a positive multiple of p mod q without rational division."""
    r = list(p)
    lead = abs(q[-1])
    while len(r) >= len(q):
        shift = len(r) - len(q)
        factor = r[-1] if q[-1] > 0 else -r[-1]
        r = [lead*c for c in r]
        for i, c in enumerate(q):
            r[i+shift] -= factor*c
        while r and not r[-1]:
            r.pop()
    return _primitive(r)


def _sign_at(p, t):
    a, b = t.as_integer_ratio()
    value = p[-1]
    power = 1
    for c in reversed(p[:-1]):
        power *= b
        value = value*a + power*c
    return (value > 0) - (value < 0)


def _right_sign(p, t):
    # At a boundary, take the first nonzero Taylor coefficient. This also
    # handles a common factor of every member of a signed remainder chain.
    while not (sign := _sign_at(p, t)):
        p = _derivative(p)
    return sign


def _query(p, g=(1,)):
    """V(left) - V(right) sums sign(g) at distinct roots in (left,right].

    The rational function p' g / p has residue m*g(r) at a root r of
    multiplicity m. The signed Euclidean chain measures its Cauchy index.
    A vanishing g(r) removes the pole. Polynomial parts have no poles.
    """
    chain = [p]
    q = _remainder(_product(_derivative(p), g), p)
    while q:
        chain.append(q)
        q = _scale(_remainder(chain[-2], q), -1)

    def variations(t):
        previous = _right_sign(chain[0], t)
        count = 0
        for h in chain[1:]:
            current = _right_sign(h, t)
            count += current != previous
            previous = current
        return count

    return variations


def _isolate(count):
    """Yield half-open rational intervals, each with one distinct root."""
    zero, one = Fraction(0), Fraction(1)
    pending = [(zero, one, count(zero), count(one))]
    while pending:
        lo, hi, left, right = pending.pop()
        if left - right == 1:
            yield lo, hi
        elif left > right:
            mid = (lo + hi) / 2
            center = count(mid)
            pending.append((mid, hi, center, right))
            pending.append((lo, mid, left, center))


def _enclose(p, count, lo, hi):
    """Find exact or adjacent binary64 bounds by ordered bit-pattern search."""
    def value(bits):
        return unpack('>d', pack('>Q', bits))[0]

    left = count(lo)
    a, b = 0, 0x3ff0000000000000  # +0 and +1
    while b - a > 1:
        mid = (a + b) // 2
        t = value(mid)
        if t <= lo or (t < hi and count(t) == left):
            a = mid
        else:
            b = mid
    upper = value(b)
    # A different root could sit at upper, outside the isolating interval.
    if upper <= hi and _sign_at(p, upper) == 0:
        return upper, upper
    return value(a), upper


def reference(radius_m, k, a4, a6, origin, delta, *, aperture=None):
    """First incident or grazing vertex-sheet contact for 0 < t <= 1.

    Inputs are exact binary64 in vertex-local SI. A plane base has radius
    None. Return (kind, lower, upper) for the dimensionless segment parameter t,
    or ('miss', 0., 0.) when no eligible root exists. An optional circular
    aperture is a positive clear radius in metres. Prefix the contact kind
    with 'clipped-' if the first eligible contact lies strictly outside it.
    """
    if (radius_m is not None and (not isfinite(radius_m) or radius_m == 0)
            or len(origin) != 3 or len(delta) != 3 or delta[2] <= 0
            or not all(map(isfinite, (k, a4, a6, *origin, *delta)))):
        raise ValueError('Expected finite geometry, nonzero radius and forward delta')
    c = Fraction(0) if radius_m is None else 1 / Fraction(radius_m)
    beta_c = (1 + Fraction(k))*c
    if aperture is not None:
        if not isfinite(aperture) or aperture <= 0:
            raise ValueError('Expected positive finite clear radius')
        radius2 = Fraction(aperture)**2
        if beta_c*c*radius2 > 1:
            raise ValueError('Aperture extends outside the conic domain')
    x, y, z = [(Fraction(a), Fraction(d)) for a, d in zip(origin, delta)]
    u = _sum(_product(x, x), _product(y, y))
    poly = _product(_product(u, u), _sum((Fraction(a4),), _scale(u, Fraction(a6))))
    b = _sum(z, _scale(poly, -1))
    # Positive scaling of 2F preserves incidence. On F=0 the sheet factor
    # equals the signed square root of the radicand. Zero includes the rim.
    p = _primitive(_sum(_scale(u, c), _scale(_product(b, b), beta_c), _scale(b, -2)))
    sheet = _primitive(_sum((1,), _scale(b, -beta_c)))
    if not p:
        raise ArithmeticError('Segment contained in the implicit surface')
    if len(p) > 1:
        count = _query(p)
        selected = incidence = None
        for lo, hi in _isolate(count):
            if selected is None:
                selected = _query(p, sheet)
                incidence = _query(p, _derivative(p))
            if selected(lo) - selected(hi) < 0:
                continue
            slope = incidence(lo) - incidence(hi)
            if slope <= 0:
                kind = 'grazing' if slope == 0 else 'incident'
                if aperture is not None:
                    # This interval contains just the chosen root. Query the
                    # exact sign of h² - radius² before enclosing t in floats.
                    excess = _primitive(_sum(u, (-radius2,)))
                    radial = _query(p, excess)
                    if radial(lo) - radial(hi) > 0:
                        kind = 'clipped-' + kind
                return kind, *_enclose(p, count, lo, hi)
    return 'miss', 0., 0.
