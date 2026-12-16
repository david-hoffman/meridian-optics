"""W04. Independent centered conic reference for W01. Decimal lengths in mm, no project input."""
from decimal import Decimal as D, localcontext
import json
from typing import NamedTuple, Optional


class Face(NamedTuple):
    radius: Optional[D]
    k: D
    a4: D = D(0)
    a6: D = D(0)


def dot(a, b):
    return sum(x*y for x, y in zip(a, b))


def unit(v):
    length = dot(v, v).sqrt()
    return tuple(t/length for t in v)


def point(p, d, t):
    return tuple(a + t*b for a, b in zip(p, d))


def sag(s, x, y):
    # Direct root form is fine at this precision on the selected fixtures.
    u = x*x + y*y
    r = s.radius
    if r is None:
        base = D(0)
    elif s.k == -1:
        base = u / (2*r)
    else:
        q = (1 - (1+s.k)*u/(r*r)).sqrt()
        base = r*(1-q)/(1+s.k)
    return base + s.a4*u*u + s.a6*u**3


def implicit(s, p):
    """Twice the residual F, signed sheet check and gradient of F."""
    x, y, z = p
    u = x*x + y*y
    c = 1/s.radius if s.radius is not None else D(0)
    b = z - u*u*(s.a4 + u*s.a6)
    sheet = 1 - (1+s.k)*c*b
    scale = c + 2*sheet*u*(2*s.a4 + 3*u*s.a6)
    return c*u + (1+s.k)*c*b*b - 2*b, sheet, (scale*x, scale*y, -sheet)


def incident_root(s, p, d, lo, hi):
    """Bracket selected by hand for a unique, simple incident root."""
    if not implicit(s, point(p, d, lo))[0] > 0 > implicit(s, point(p, d, hi))[0]:
        raise ArithmeticError("Root is not bracketed on the incident side")
    for _ in range(240):
        mid = (hi + lo)/2
        if implicit(s, point(p, d, mid))[0] > 0:
            lo = mid
        else:
            hi = mid
    return (hi + lo)/2


def near(a, b, tol=D('1e-62')):
    if abs(a-b) > tol:
        raise ArithmeticError((a, b, tol))


def examine(s, p, d, t, after, image_z):
    x, y, z = hit = point(p, d, t)
    residual, branch, grad = implicit(s, hit)
    near(residual, D(0))
    near(z, sag(s, x, y))
    if branch <= 0 or dot(d, grad) >= 0:
        raise ArithmeticError("Expected a forward incident crossing on the vertex sheet")

    # Check the implicit normal with numerical derivatives of the explicit sag.
    h = D('1e-22')
    dx = (sag(s, x+h, y) - sag(s, x-h, y)) / (2*h)
    dy = (sag(s, x, y+h) - sag(s, x, y-h)) / (2*h)
    n = unit(grad)
    for a, b in zip(n, unit((dx, dy, D(-1)))):
        near(a, b, D('1e-38'))

    # For incident air, n_after*d_out = d_in + alpha*N by tangential continuity.
    # Fix alpha by the norm and require motion into the transmitted medium.
    v = unit(d)
    vn = dot(v, n)
    alpha = -vn - (vn*vn + after*after - 1).sqrt()
    out = tuple((a + alpha*b)/after for a, b in zip(v, n))
    near(dot(out, out), 1)
    if dot(n, out) >= 0 or out[2] <= 0:
        raise ArithmeticError("Expected forward transmission")
    sensor = point(hit, out, (image_z-z)/out[2])
    return dict(t_mm=t, hit_mm=hit, incident_normal=n, transmitted=out,
                detector_z_mm=image_z, detector_xy_mm=sensor[:2])


def calculate():
    with localcontext() as ctx:
        ctx.prec = 80
        p = tuple(map(D, (3, 4, -1)))
        axial = tuple(map(D, (0, 0, 1)))
        ellipsoid = Face(D(5), -D(16)/25)
        exact = examine(ellipsoid, p, axial, D(34)/9, D('1.25'), D(25))
        for n, value in zip(exact['incident_normal'], (3, 4, -4)):
            near(n*D(41).sqrt(), value)
        for v, value in zip(exact['transmitted'], (-27, -36, 200)):
            near(v*205, value)
        for i in range(61):
            h = D(i)/10
            z = sag(ellipsoid, D(0), h)
            distance = ((25-z)**2 + h*h).sqrt()
            near(z + D('1.25')*distance, D('31.25'))
            result = examine(ellipsoid, (D(0), h, D(-1)), axial, z+1, D('1.25'), D(25))
            near(result['detector_xy_mm'][1], 0)

        asphere = Face(D(20), D(-1), D('1e-4'), D('-8e-7'))
        poly = examine(asphere, p, axial, D('1.675'), D('1.5'), D(30))
        oblate = Face(D(-30), D('0.5'), D('3e-6'), D('-1e-8'))
        p2 = tuple(map(D, (3, 4, -3)))
        d2 = tuple(map(D, ('0.05', '-0.03', 1)))
        t = incident_root(oblate, p2, d2, D(2), D(3))
        skew = examine(oblate, p2, d2, t, D('1.5'), D(30))

        # Tangent and double intersection, including the sign of the derivative.
        parabola = Face(D(1), D(-1))
        for z0, t, sign in [('-0.5', '1', 0), ('-0.375', '0.5', -1), ('-0.375', '1.5', 1)]:
            v = tuple(map(D, (0, 1, 1)))
            q = point((D(0), D(0), D(z0)), v, D(t))
            f, _, grad = implicit(parabola, q)
            near(f, 0)
            near(dot(grad, v), D(sign)/2)

        # Local mirror thought experiment only. No reflected tracing in W01.
        mirror = Face(D(-20), D(-1))
        q = point(p, axial, D('0.375'))
        f, _, grad = implicit(mirror, q)
        near(f, 0)
        n = unit(grad)
        reflected = point(axial, n, -2*dot(axial, n))
        for a, b in zip(point(q, reflected, D('10.625')), (0, 0, -10)):
            near(a, b)

        # An interior reversal invalidates a center-and-rim clearance test.
        bump = Face(None, D(0), D('0.25'), D('-0.0625'))
        for u, height in [(0, 0), (2, D('0.5')), (D(8)/3, D(16)/27), (4, 0)]:
            near(sag(bump, D(0), D(u).sqrt()), height)

        # In the same bump two distinct positive roots enter from the incident side.
        p3 = tuple(map(D, ('0', '0', '-0.0625')))
        d3 = tuple(map(D, ('0', '1', '0.25')))
        first = incident_root(bump, p3, d3, D(0), D('0.5'))
        last = incident_root(bump, p3, d3, D('1.5'), D(2))
        for t, sign in [(first, -1), (D(1), 1), (last, -1)]:
            f, _, grad = implicit(bump, point(p3, d3, t))
            near(f, 0)
            if dot(grad, d3)*sign <= 0:
                raise ArithmeticError("Wrong crossing direction on the polynomial surface")

        return dict(format='centered-conic-study-1', exact=exact, polynomial=poly, skew=skew,
                    bump_intersections_y_mm=[first, D(1), last])


if __name__ == '__main__':
    print(json.dumps(calculate(), default=lambda x: format(x, '.28g'), indent=2))
