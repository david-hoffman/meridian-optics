"""I25. Integrate the I03 crown pupil to the actual rear-aperture cut."""

from functools import lru_cache
from math import cos, fsum, hypot, isfinite, pi, radians, sin, sqrt

from achromat_reference import (
    FIELDS,
    SENSOR_Z,
    STOP_R,
    WEIGHTS,
    indices,
    surfaces,
    trace,
)
from common_focus_reference import variance, vertex
from test_launch_disk import gauss


@lru_cache(None)
def rule(n):
    return [(float(u), float(w)) for u, w in gauss(n)]


def crossing(f, a, b):
    left, right = f(a), f(b)
    if not (isfinite(left) and isfinite(right) and left * right < 0):
        raise ArithmeticError("Expected a bracketed rear edge")
    for _ in range(52):
        mid = (a + b) * 0.5
        value = f(mid)
        if not isfinite(value):
            raise ArithmeticError("Nonfinite ray during rear-edge bisection")
        if (value < 0) == (left < 0):
            a = mid
        else:
            b = mid
    return (a + b) * 0.5


def directions(rim, angular, fixed):
    """One full turn. Hold the CPU azimuths fixed to isolate radial bias."""
    if fixed:
        for j in range(angular):
            yield 2 * pi * j / angular, 2 * pi / angular
        return
    # Split at the transition between an unobstructed radius and a
    # clipped radius on this lens. Map the other half by reflection.
    a, b = -pi / 2, pi / 2
    cuts = [a, b]
    if rim(a) * rim(b) < 0:
        cuts.insert(1, crossing(rim, a, b))
    for lo, hi in zip(cuts, cuts[1:]):
        for u, w in rule(angular):
            phi = lo + (hi - lo) * u
            yield phi, (hi - lo) * w
            yield pi - phi, (hi - lo) * w


def integrate(lens, theta, limit, radial, angular, fixed):
    """Integrate the ray hits with launch area element r dr dφ."""

    def hit(r, phi):
        return trace(lens, r * cos(phi), r * sin(phi), theta)

    def excess(r, phi):
        return hypot(*hit(r, phi)[:2]) - limit

    def rim(phi):
        return excess(STOP_R, phi)

    samples = []
    for phi, w_phi in directions(rim, angular, fixed):
        end = STOP_R
        if rim(phi) > 0:
            end = crossing(lambda r: excess(r, phi), 0, STOP_R)
            if not excess(end - 1e-7, phi) < 0 < excess(end + 1e-7, phi):
                raise ArithmeticError(f"Missing physical rear crossing at φ={phi} rad")
        for u, w in rule(radial):
            ray = hit(end * u, phi)
            if not hypot(*ray[:2]) <= limit:
                raise ArithmeticError("Quadrature point missed the rear aperture")
            area = w_phi * w * u * end**2 / (pi * STOP_R**2)
            samples.append((ray, area))
    return samples


def continuum(radial=10, angular=16, limit=4.925, *, fixed=False):
    """Specialized to the I24 clipped or unobstructed crown prescription."""
    if limit not in (4.925, 8.0) or min(radial, angular) < 2:
        raise ValueError("Expected one of the two reference apertures and orders ≥ 2")
    catalog = indices()
    fields, flux, lines = {}, {}, {}
    for angle in (*FIELDS, -6):
        rays = []
        lines[angle] = {}
        for line, glass in catalog.items():
            lens = surfaces([102.674019, -102.674019], glass)
            points = integrate(lens, radians(angle), limit, radial, angular, fixed)
            lines[angle][line] = fsum(w for _, w in points)
            rays.extend(
                (ray, w * WEIGHTS[line] / sum(WEIGHTS.values())) for ray, w in points
            )
        fields[angle] = rays
        flux[angle] = fsum(w for _, w in rays)
    weights = {a: FIELDS[a] * flux[a] for a in FIELDS}
    total = fsum(weights.values())

    def project(offset):
        values = {a: variance(rays, SENSOR_Z + offset) for a, rays in fields.items()}
        for a in (3, 6):
            if abs(values[a] - values[-a]) > 1e-13 or abs(flux[a] - flux[-a]) > 1e-13:
                raise ArithmeticError("Mirrored field mismatch")
        return fsum(weights[a] * values[a] for a in weights) / total

    gap = vertex(98.39, *(project(x) for x in (-1, 0, 1)))
    score = project(gap - 98.39)
    return dict(
        valid_flux=total / sum(FIELDS.values()),
        gap_mm=gap,
        weighted_rms_um=1000 * sqrt(score),
        axis_rms_um=1000 * sqrt(variance(fields[0], 5 + gap)),
        flux=flux,
        lines=lines,
    )


if __name__ == "__main__":
    for radial, angular, limit, fixed in [
        (8, 12, 4.925, False),
        (12, 24, 4.925, False),
        (12, 24, 8.0, False),
        (12, 16, 4.925, True),
        (12, 128, 4.925, True),
    ]:
        result = continuum(radial, angular, limit, fixed=fixed)
        print(
            f"{radial} × {angular} rear={limit} mm fixed={fixed} "
            f"flux={result['valid_flux']:.12f} gap={result['gap_mm']:.9f} mm "
            f"weighted={result['weighted_rms_um']:.6f} µm axial={result['axis_rms_um']:.6f} µm"
        )
