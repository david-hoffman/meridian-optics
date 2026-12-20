"""G06. Check the twelve archived Vulkan launches independently of the GPU.

Regenerate binary64 inputs. Trace the full spheres in Decimal, then compare
the terminal hits and outcomes. This fixture does not predict which inputs
a different device or shader will defer.
"""

import csv
from decimal import Decimal as D, localcontext
from fractions import Fraction
from math import cos, inf, nextafter, radians, sin, sqrt, tan, tau
from pathlib import Path
import re


HERE = Path(__file__).resolve().parent
IDS = (934118, 934170, 950480, 950576, 951503, 951601,
       954572, 954676, 955595, 955701, 1036441, 1036647)
ROW = re.compile(r'G06 launch=(\d+) id=(\d+) reason=rim guard=S10 cpu=(\S+) '
                 r'hit_m=Some\(\[([^\]]+)\]\)')


def candidates(x):
    lo, hi = nextafter(x, -inf), nextafter(x, inf)
    return x, lo, hi, nextafter(lo, -inf), nextafter(hi, inf)


def launch(index):
    # Ring-major equal-area disk. Compare exact squared distances to
    # squared rounding midpoints before applying the incident field.
    ring, azimuth = divmod(index, 1024)
    rho = 0.005 * sqrt((ring + 0.5) / 1024)
    angle = tau * azimuth / 1024
    lo, hi = [((Fraction(rho) + Fraction(nextafter(rho, t))) / 2)**2 for t in (0., inf)]
    even = int(rho.hex().split('p')[0][-1], 16) % 2 == 0
    slope = tan(radians(3.))
    for x in candidates(rho * cos(angle)):
        for y in candidates(rho * sin(angle)):
            squared = Fraction(x)**2 + Fraction(y)**2
            if lo < squared < hi or (even and squared in (lo, hi)):
                return (D(x), D(y - 0.001 * slope), D(-0.001)), (D(0), D(slope), D(1))
    raise ValueError(f'Unresolved launch {index}')


def prescription():
    indices = {}
    wavelength = 587.5618e-9 * 1e6
    u = wavelength * wavelength
    with (HERE.parents[1] / 'data/glass/records.csv').open(encoding='utf-8') as stream:
        for glass in csv.DictReader(stream):
            n2 = 1.
            for j in range(1, 4):
                n2 += float(glass[f'b{j}']) * u / (u - float(glass[f'c{j}_um2']))
            indices[glass['name']] = sqrt(n2)
    yield D(0), None, D(0.005), D(1)
    for group in range(3):
        for z, r, n in [(1, 45.721293, indices['N-BK7']),
                        (5, -41.931312, indices['N-F2']), (8, -544.625022, 1.)]:
            aperture = 0.004 if (group, z) == (2, 8) else 0.008
            yield D((z + 12 * group) * 0.001), D(r * 0.001), D(aperture), D(n)


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def unit(v):
    length = dot(v, v).sqrt()
    return tuple(x / length for x in v)


def trace(index, surfaces, precision, *, inputs=None):
    with localcontext() as ctx:
        ctx.prec = precision
        p, direction = launch(index) if inputs is None else inputs
        d, incident = unit(direction), D(1)
        for number, (z, r, aperture, after) in enumerate(surfaces, 1):
            if r is None:
                t = (z - p[2]) / d[2]
                p = tuple(x + t * v for x, v in zip(p, d))
                normal = (D(0), D(0), D(-1))
            else:
                offset = (p[0], p[1], p[2] - (z + r))
                a, b, c = dot(d, d), dot(d, offset), dot(offset, offset) - r*r
                root = (b*b - a*c).sqrt()
                hits = []
                for t in ((-b - root)/a, (-b + root)/a):
                    hit = tuple(x + t * v for x, v in zip(p, d))
                    n = unit((hit[0]/r, hit[1]/r, (hit[2] - z - r)/r))
                    if t > 0 and n[2] <= 0 and dot(n, d) < 0:
                        hits.append((hit, n))
                (p, normal), = hits
            margin = (p[0]**2 + p[1]**2).sqrt() - aperture
            if margin > 0:
                return p, margin, f'Clipped@S{number}'
            # Tangential optical momentum stays constant across the interface.
            q = tuple(incident * v for v in d)
            c = dot(q, normal)
            alpha = -c - (after*after - incident*incident + c*c).sqrt()
            d = unit(tuple(v + alpha * n for v, n in zip(q, normal)))
            if d[2] <= 0 or dot(d, normal) >= 0:
                raise ValueError(f'Wrong outgoing branch at S{number}')
            incident = after
        return p, margin, 'transmitted'


def verify(path):
    surfaces = list(prescription())
    expected = [trace(i, surfaces, 100) for i in IDS]
    for i, (point, _, status) in zip(IDS, expected):
        low, _, other = trace(i, surfaces, 70)
        if status != other or max(abs(x-y) for x, y in zip(point, low)) > D('1e-65'):
            raise ValueError(f'Unstable reference for {i}')

    header, *rows, summary = path.read_text(encoding='utf-8').splitlines()
    if (not header.startswith('G06 three_doublets_d_3deg_v1 n=1048576 adapter=AdapterInfo { ')
            or not header.endswith('backend: Vulkan }') or len(rows) != len(IDS)
            or sum(status == 'transmitted' for _, _, status in expected) != 6
            or summary != 'G06 checked=12 transmitted=6 failed=6 printed=12'):
        raise ValueError('Expected the archived 12-row Vulkan replay')
    errors = []
    for i, (point, margin, status), row in zip(IDS, expected, rows):
        match = ROW.fullmatch(row)
        if not match or match.group(1, 2, 3) != (str(i), str(i), status):
            raise ValueError(f'Wrong ID, guard or outcome for {i}')
        measured = [D(float(x)) for x in match[4].split(', ')]
        if len(measured) != 3 or not all(x.is_finite() for x in measured):
            raise ValueError(f'Invalid terminal hit for {i}')
        errors.extend(abs(x - y) for x, y in zip(point, measured))
        print(f'{i}  {margin * D("1e9"):+.6f} nm  {status}')
    if max(errors) > D('1e-16'):
        raise ValueError('Terminal position exceeds the 1e-16 m component tolerance')
    print(f'Checked {len(IDS)} CPU results, max coordinate difference {max(errors):.4e} m')


if __name__ == '__main__':
    verify(HERE / 'g06-vulkan.txt')
