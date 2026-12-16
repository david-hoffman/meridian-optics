"""Original 100 mm lenses and independent I03 geometric traces. See docs/achromat.md."""
import argparse
import csv
from decimal import Decimal, localcontext
import json
from math import asin, cos, fsum, hypot, radians, sin, sqrt, tan, tau
from pathlib import Path

DATA = Path(__file__).resolve().parents[1] / 'data/glass/records.csv'
LINES = {'F': '0.4861327', 'd': '0.5875618', 'C': '0.6562725'}  # micrometres
WEIGHTS = {'F': 1, 'd': 2, 'C': 1}
FIELDS = {-3: 1, 0: 2, 3: 1, 6: 1}
SENSOR_Z = 103.39
STOP_R = 5


def indices():
    """Evaluate I01 formula 2 from its exact decimal coefficients."""
    with DATA.open(encoding='utf-8', newline='') as data:
        rows = {row['name']: row for row in csv.DictReader(data)}

    def n(name, wavelength):
        row = rows[name]
        if row['formula'] != '2' or row['offset'] != '0':
            raise ValueError('unexpected dispersion model')
        w2 = Decimal(wavelength)**2
        terms = (Decimal(row[f'b{i}']) / (1 - Decimal(row[f'c{i}_um2']) / w2)
                 for i in (1, 2, 3))
        return float((1 + sum(terms)).sqrt())

    with localcontext() as ctx:
        ctx.prec = 60
        return {line: (n('N-BK7', w), n('N-F2', w)) for line, w in LINES.items()}


def surfaces(radii, glass):
    # The first refracting vertex is 1 mm past the stop in incident air.
    crown, flint = glass
    first = (1, radii[0], crown)
    if len(radii) == 2:
        return first, (5, radii[1], 1)
    return first, (5, radii[1], flint), (8, radii[2], 1)


def paraxial(lens):
    """Infinite object. Return signed EFL and BFL in image-space air."""
    y, z, u, n = 1, 0, 0, 1
    for vertex, radius, after in lens:
        y += (vertex - z) * u / n
        u -= y * (after - n) / radius
        z, n = vertex, after
    return -1 / u, -y / u


def marginal(lens):
    """Optical-axis crossing from the rear vertex via signed meridional angles."""
    y, z, u, n = STOP_R, 0, 0, 1
    for vertex, radius, after in lens:
        distance = y*cos(u) + (vertex + radius - z)*sin(u)
        normal = u - asin(distance / radius)
        z = vertex + 2*radius*sin(normal / 2)**2
        y = -radius*sin(normal)
        u = normal + asin(n*sin(u - normal) / after)
        n = after
    return z - lens[-1][0] - y / tan(u)


def determinant(columns):
    (a, d, g), (b, e, h), (c, f, i) = columns
    return a*(e*i - f*h) + b*(f*g - d*i) + c*(d*h - e*g)


def design(glasses):
    """Recreate this particular doublet by solving three equations in curvature."""
    def residual(curvatures):
        radii = [1 / c for c in curvatures]
        f, d, c = (surfaces(radii, glasses[line]) for line in ('F', 'd', 'C'))
        efl, bfl = paraxial(d)
        return efl - 100, paraxial(f)[1] - paraxial(c)[1], marginal(d) - bfl

    step = 1e-7
    curvatures = [1/60, -1/35, -1/144]
    for _ in range(10):
        errors = residual(curvatures)
        if max(map(abs, errors)) < 1e-11:
            return [round(1 / k, 6) for k in curvatures]
        jac = []
        for i in range(3):
            plus, minus = curvatures.copy(), curvatures.copy()
            plus[i] += step
            minus[i] -= step
            jac.append([(p - m) / (2*step) for p, m in zip(residual(plus), residual(minus))])
        # Cramer's rule for this small, fixed system.
        det = determinant(jac)
        curvatures = [k - determinant(jac[:i] + [errors] + jac[i+1:]) / det
                      for i, k in enumerate(curvatures)]
    raise ArithmeticError('doublet solve did not converge')


def trace(lens, x, y, theta):
    """Skew line through (x, y) on the stop. Bend in the plane of incidence."""
    p = x, y, 0
    direction = 0, sin(theta), cos(theta)
    n = 1
    for vertex, radius, after in lens:
        # Project the vector toward the center onto and across the incident line.
        center = -p[0], -p[1], vertex + radius - p[2]
        along = fsum(c*d for c, d in zip(center, direction))
        across = tuple(c - along*d for c, d in zip(center, direction))
        b = hypot(*across)
        incidence = asin(b / radius)
        distance = along - radius*cos(incidence)
        p = tuple(q + distance*d for q, d in zip(p, direction))
        if distance <= 0 or hypot(p[0], p[1]) > 8:
            raise ArithmeticError('reference outside forward clear aperture')
        if b:
            turn = incidence - asin((n / after)*sin(incidence))
            c, s = cos(turn), sin(turn) / b
            turned = tuple(c*d + s*a for d, a in zip(direction, across))
            norm = hypot(*turned)
            direction = tuple(v/norm for v in turned)
        n = after
    return (p[0], p[1], p[2], direction[0] / direction[2], direction[1] / direction[2])


def intercept(ray, image_z):
    x, y, z, qx, qy = ray
    return x + (image_z - z)*qx, y + (image_z - z)*qy


def sample(lens, theta, rings, angles):
    for i in range(rings):
        r = STOP_R * sqrt((i + 0.5) / rings)
        for j in range(angles):
            phase = tau * j / angles
            yield trace(lens, r*cos(phase), r*sin(phase), theta)


def metrics(weighted_rays, rear_z, ideal):
    """Use the same physical detector and population weights across all colors."""
    total = sum(w for _, w in weighted_rays)

    def project(z):
        points = [(intercept(ray, z), w) for ray, w in weighted_rays]
        means = [fsum(p[k]*w for p, w in points) / total for k in (0, 1)]
        variance = [fsum(w*(p[k] - means[k])**2 for p, w in points) / total for k in (0, 1)]
        return points, means, (*variance, sum(variance))

    points, center, current = project(SENSOR_Z)
    radii = sorted((hypot(x - center[0], y - center[1]), w) for (x, y), w in points)

    def encircled(fraction):
        count = 0
        for radius, weight in radii:
            count += weight
            if count >= fraction * total:
                return radius
        raise ArithmeticError('incomplete spot')

    # Three independent projections yield the vertex of each quadratic variance.
    lower = project(SENSOR_Z - 1)[2]
    upper = project(SENSOR_Z + 1)[2]
    best = [SENSOR_Z + (a - c) / (2 * (a - 2*b + c))
            for a, b, c in zip(lower, current, upper)]
    distortion = 100 * (center[1] / ideal - 1) if ideal else None
    return dict(centroid_y_mm=center[1], centroid_distortion_pct=distortion,
                rms_um=1000*sqrt(current[2]),
                best_gap_mm=best[2] - rear_z, best_rms_um=1000*sqrt(project(best[2])[2][2]),
                tangential_gap_mm=best[1] - rear_z, sagittal_gap_mm=best[0] - rear_z,
                r50_um=1000*encircled(0.5), r80_um=1000*encircled(0.8))


def compare(radii, glasses, rings, angles):
    lenses = {line: surfaces(radii, glass) for line, glass in glasses.items()}
    rear_z = lenses['d'][-1][0]
    lines = {}
    for line, lens in lenses.items():
        efl, bfl = paraxial(lens)
        crossing = marginal(lens)
        _, y, z, _, slope = trace(lens, 0, STOP_R, 0)
        if abs(crossing - (z - rear_z - y/slope)) > 1e-9:
            raise ArithmeticError('meridional and skew ray crossings disagree')
        lines[line] = dict(efl_mm=efl, bfl_mm=bfl, marginal_gap_mm=crossing)

    fields = []
    for degrees, field_weight in FIELDS.items():
        theta = radians(degrees)
        ideal = lines['d']['efl_mm'] * tan(theta)
        bundle = []
        per_line = {}
        for line, lens in lenses.items():
            rays = [(ray, WEIGHTS[line]) for ray in sample(lens, theta, rings, angles)]
            bundle.extend(rays)
            heights = [intercept(trace(lens, 0, STOP_R*i/10, theta), SENSOR_Z)[1]
                       for i in range(-10, 11)]
            chief = heights[10]
            per_line[line] = dict(**metrics(rays, rear_z, ideal), chief_y_mm=chief,
                                  fan_um=[1000*(y - chief) for y in heights])
        distortion = 100 * (per_line['d']['chief_y_mm'] / ideal - 1) if ideal else None
        fields.append(dict(angle_deg=degrees, weight=field_weight, lines=per_line,
                           polychromatic=metrics(bundle, rear_z, ideal), distortion_pct=distortion))
    variance = fsum(f['weight'] * f['polychromatic']['rms_um']**2 for f in fields)
    return dict(radii_mm=radii, lines=lines, detector_gap_mm=SENSOR_Z - rear_z,
                axial_f_minus_c_mm=lines['F']['bfl_mm'] - lines['C']['bfl_mm'],
                weighted_field_rms_um=sqrt(variance / sum(FIELDS.values())), fields=fields)


def reference_v1(rings=32, angles=16):
    """Return the signed I03 comparison in JSON-compatible values, documented in docs/achromat.md."""
    glasses = indices()
    n = glasses['d'][0]
    radius = round(100*(n - 1)*(1 + sqrt(1 - 4/n/100)), 6)
    return dict(format='meridian-achromat-reference-1',
                indices_bk7_f2={k: list(v) for k, v in glasses.items()}, rings=rings, azimuths=angles,
                sensor_z_mm=SENSOR_Z, wavelength_weights=WEIGHTS,
                singlet=compare([radius, -radius], glasses, rings, angles),
                achromat=compare(design(glasses), glasses, rings, angles))


def convergence():
    """Double both quadrature dimensions twice. Check smooth weighted RMS only."""
    runs = [reference_v1(n, n//2) for n in (32, 64, 128)]
    for name in ('singlet', 'achromat'):
        a, b, c = [run[name]['weighted_field_rms_um'] for run in runs]
        if not (0.23 < abs((c - b) / (b - a)) < 0.27 and abs(c - a) < 0.002):
            raise ArithmeticError(f'{name} weighted RMS failed refinement')
    return [{'rings': run['rings'], 'azimuths': run['azimuths'],
             'singlet_rms_um': run['singlet']['weighted_field_rms_um'],
             'achromat_rms_um': run['achromat']['weighted_field_rms_um']} for run in runs]


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--convergence', action='store_true', help='refine pupil quadrature')
    result = convergence() if parser.parse_args().convergence else reference_v1()
    print(json.dumps(result, indent=2, allow_nan=False))
