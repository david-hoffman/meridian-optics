"""W31. Continuous on-axis PSF and signed contrast for two saved lenses."""

import cmath
import csv
from decimal import Decimal as D, localcontext
import json
import math

from test_dispersive_pupil import LINES, radial_map
from test_singlet_contrast import integrate_pupil
from test_wavefront_plane import ROOT


def interpolate(trace, radius, degree):
    """Newton polynomials for launch r² and physical OPD versus exit ρ²."""
    nodes, areas, paths = [], [], []
    for i in range(degree + 1):
        # Chebyshev extrema in squared launch radius, including center and rim.
        r2 = radius**2 * D((1 - math.cos(math.pi * i / degree)) / 2)
        x, opd = trace(r2.sqrt())
        if x < 0 or (nodes and x * x <= nodes[-1]):
            raise ArithmeticError("Expected a regular W30 pupil")
        nodes.append(x * x)
        areas.append(r2)
        paths.append(opd)
    # Form divided differences at the precision of the Decimal ray trace.
    for values in (areas, paths):
        for step in range(1, degree + 1):
            for i in range(degree, step - 1, -1):
                values[i] = (values[i] - values[i - 1]) / (nodes[i] - nodes[i - step])
    coeffs = list(zip(map(float, nodes), map(float, areas), map(float, paths)))[::-1]

    def sample(rho, nm):
        # Differentiate the nested polynomial. Irradiance is d(r²)/d(ρ²).
        _, area, opd = coeffs[0]
        gain = 0.0
        for node, a, b in coeffs[1:]:
            step = rho * rho - node
            gain = gain * step + area
            area = area * step + a
            opd = opd * step + b
        if not gain > 0:
            raise ArithmeticError("Unresolved area derivative")
        return cmath.rect(math.sqrt(gain), math.tau * opd / nm)

    return float(x), sample


def inputs(design):
    path = ROOT / "examples" / f"{design}.json"
    lens = json.loads(path.read_text(encoding="utf-8"), parse_float=D)
    with (ROOT / "data/glass/records.csv").open(
        encoding="utf-8", newline=""
    ) as records:
        catalog = {row["name"]: row for row in csv.DictReader(records)}
    if tuple(w["value"] for w in lens["wavelengths"]) != LINES:
        raise ValueError("Expected F, d, C in order")
    return lens, catalog


def coarse_power(design, lag=8):
    """Sum quadrant irradiance on the coarsest Cartesian pupil before the FFT."""
    lens, catalog = inputs(design)
    with localcontext() as ctx:
        ctx.prec = 60
        for line in LINES:
            _, _, distance, radius, trace = radial_map(lens, catalog, line)
            rim, sample = interpolate(trace, radius, 12)
            pitch = float(line * distance) * 1e-4 / lag  # nm to mm, 100 cycles/mm
            coords = [(i + 0.5) * pitch for i in range(2 * lag)]
            radii = (math.hypot(x, y) for x in coords for y in coords)
            power = math.fsum(
                abs(sample(r, float(line))) ** 2 for r in radii if r <= rim
            )
            yield 4 * pitch**2 * power / (math.pi * float(radius) ** 2)


def cutoffs(design):
    """Incoherent support in cycles/mm from the actual W30 marginal ray."""
    lens, catalog = inputs(design)
    result = []
    with localcontext() as ctx:
        ctx.prec = 60
        for line in LINES:
            _, _, distance, radius, trace = radial_map(lens, catalog, line)
            rim, _ = trace(radius)
            result.append(float(2 * rim / (line * D("1e-6") * distance)))
    return tuple(result)


def continuous(design, degree, order, *, frozen=False, frequency=100.0):
    """Return (center per µm², signed OTF) for F, d, C and their mixture."""
    lens, catalog = inputs(design)
    weights = [float(w["weight"]) for w in lens["wavelengths"]]
    if weights != [1, 2, 1]:
        raise ValueError("Expected the saved 1:2:1 spectrum")
    results = []
    with localcontext() as ctx:
        ctx.prec = 60
        for line in LINES:
            # In the control, freeze geometry and physical OPD, not wavelength.
            _, _, distance, radius, trace = radial_map(
                lens, catalog, LINES[1] if frozen else line
            )
            if radius != 5:
                raise ValueError("Expected a 5 mm launch disk")
            rim, sample = interpolate(trace, radius, degree)
            nm = float(line)
            density, _, signed = integrate_pupil(
                rim,
                float(distance),
                nm * 1e-6,
                order,
                lambda rho: sample(rho, nm),
                frequency=frequency,
            )
            results.append((density, signed))
    mixed = tuple(
        math.fsum(w * v for w, v in zip(weights, values)) / sum(weights)
        for values in zip(*results)
    )
    return (*results, mixed)
