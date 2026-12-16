"""Reproduce I02 reference data. See docs/field-validation.md for the derivation."""
from decimal import Decimal as D, localcontext
import json

# All lengths below are in millimetres. Vector order is (y, z).
AIR = D(1)
GLASS = D('1.5')
FRONT_R = D(50)
REAR_R = D(-75)
REAR_Z = D(24)
STOP_Z = D(18)
STOP_R = D(3)
CLEAR_R = D(12)
LAUNCH_Z = D(-1)
OBJECT = D(-10), D(-100)
SLOPE = D('0.1')
LIMIT = D('1e-36')


def cap(y, radius, vertex):
    """z(y) and its signed derivative on the vertex cap."""
    root = (radius**2 - y**2).sqrt().copy_sign(radius)
    return vertex + radius - root, y / root


def direction(y, z):
    length = (y*y + z*z).sqrt()
    return y / length, z / length


def solve(residual):
    lo, hi = -CLEAR_R, CLEAR_R
    if not residual(lo) < 0 < residual(hi):
        raise ArithmeticError('root outside reference bracket')
    for _ in range(160):
        mid = (lo + hi) / 2
        value = residual(mid)
        if value == 0:
            return mid
        if value < 0:
            lo = mid
        else:
            hi = mid
    if abs(residual(mid)) > LIMIT:
        raise ArithmeticError('unresolved reference root')
    return mid


def reference(finite, target, slope=SLOPE):
    """Find the front hit by Fermat stationarity, then follow the known line."""
    y0, z0 = OBJECT

    def at_front(y):
        z, dz = cap(y, FRONT_R, D(0))
        ray = direction(y - y0, z - z0) if finite else direction(slope, D(1))
        glass = direction(target - y, STOP_Z - z)
        return z, dz, ray, glass

    def stationarity(y):
        _, dz, (dy, dz_in), (gy, gz) = at_front(y)
        return AIR * (dy + dz*dz_in) - GLASS * (gy + dz*gz)

    y = solve(stationarity)
    z, _, incident, glass = at_front(y)
    gy, gz = glass
    launch = OBJECT if finite else (y + (LAUNCH_Z - z)*slope, LAUNCH_Z)

    def line_error(h):
        rear_z, _ = cap(h, REAR_R, REAR_Z)
        return (h - target)*gz - (rear_z - STOP_Z)*gy

    rear_y = solve(line_error)
    rear_z, dz = cap(rear_y, REAR_R, REAR_Z)
    # Resolve the outgoing unit vector in the local tangent/normal frame.
    ty, tz = direction(D(1), dz)
    tangent = GLASS / AIR * (gy*ty + gz*tz)
    normal = (1 - tangent**2).sqrt()
    outgoing = tangent*ty - normal*tz, tangent*tz + normal*ty
    return dict(launch_mm=launch, incident=incident, front_mm=(y, z),
                glass=glass, stop_mm=(target, STOP_Z), rear_mm=(rear_y, rear_z),
                outgoing=outgoing, clipped_at_3mm=abs(y) > 3)


def pupil_limit(epsilon):
    """Image the same small stop height with two rays on each side."""
    rays = [reference(False, STOP_R*epsilon, slope) for slope in (D(0), epsilon)]

    def intersection(point, vector):
        def line(ray):
            y, z = ray[point]
            dy, dz = ray[vector]
            slope = dy / dz
            return y - z*slope, slope
        (b1, m1), (b2, m2) = map(line, rays)
        z = (b1 - b2) / (m2 - m1)
        return z, (b1 + m1*z) / epsilon

    return (*intersection('launch_mm', 'incident'), *intersection('rear_mm', 'outgoing'))


def fixtures():
    with localcontext() as ctx:
        ctx.prec = 60
        entrance = D(150)/11, D(75)/22
        exit_pupil = REAR_Z - D(300)/73, D(225)/73
        errors = {}
        previous = None
        for epsilon in map(D, ('1e-2', '1e-3', '1e-4', '1e-5', '1e-6')):
            apparent = pupil_limit(epsilon)
            error = max(abs(a - b) for a, b in zip(apparent, entrance + exit_pupil))
            if previous is not None and not D('0.009') < error / previous < D('0.011'):
                raise ArithmeticError('expected quadratic pupil convergence')
            errors[str(epsilon)] = previous = error
        if error > D('1e-9'):
            raise ArithmeticError('apparent pupil check exceeds 1e-9 mm')
        return {
            'entrance_z_radius_mm': entrance,
            'exit_z_radius_mm': exit_pupil,
            'pupil_max_error_mm_by_epsilon': errors,
            'rays': {name: [reference(finite, t) for t in (-STOP_R, D(0), STOP_R)]
                     for name, finite in (('infinite', False), ('finite', True))},
        }


if __name__ == '__main__':
    print(json.dumps(fixtures(), default=float, indent=2))
