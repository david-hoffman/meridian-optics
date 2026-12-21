"""W25. Continuous radial and disk-overlap integrals in mm, independent of the FFT."""

import cmath
import csv
from io import StringIO
import math
import subprocess
import unittest

from test_launch_disk import gauss
from test_wavefront_plane import ROOT

PUPIL_Z = 45 / 29
WAVELENGTH = 0.0005875618
GAPS = (2900 / 59, 48.62540776710226, 48.75)
HEADER = "gap_mm,lag,power_ratio,center_per_um2,relative_center,otf_re_100_per_mm,otf_im_100_per_mm,phase_alias_risk"


def trace(radius):
    """Angular Snell and the chord to the rear cap. Differentiate with a complex step."""
    r = complex(radius, 1e-20)
    front = r * r / (50 + cmath.sqrt(2500 - r * r))
    angle = cmath.asin(r / 75) - cmath.asin(r / 50)
    impact = r * cmath.cos(angle) - (45 + front) * cmath.sin(angle)
    normal = angle + cmath.asin(impact / 50)
    outgoing = normal - cmath.asin(1.5 * impact / 50)
    glass = (
        cmath.sqrt(2500 - impact**2)
        - r * cmath.sin(angle)
        - (45 + front) * cmath.cos(angle)
    )
    x = 50 * cmath.sin(normal)
    rear = 5 - x * x / (50 + 50 * cmath.cos(normal))
    rho = x + (PUPIL_Z - rear) * cmath.tan(outgoing)
    path = (
        front
        + 1.5 * (glass - 5)
        + (PUPIL_Z - rear) / cmath.cos(outgoing)
        - (PUPIL_Z - 5)
    )
    return rho.real, rho.imag / 1e-20, path.real


def field(rho, distance):
    r = rho * 29 / 30
    for _ in range(3):
        projected, derivative, _ = trace(r)
        r -= (projected - rho) / derivative
    projected, derivative, path = trace(r)
    if abs(projected - rho) > 1e-12 or derivative <= 0:
        raise ArithmeticError("pupil inversion failed")
    amplitude = math.sqrt(r / (rho * derivative))
    opd = path + rho**2 / (math.hypot(distance, rho) + distance)
    return cmath.rect(amplitude, math.tau * opd / WAVELENGTH)


def reference(gap, order):
    rule = [(float(t), float(w)) for t, w in gauss(order)]
    distance = 5 + gap - PUPIL_Z
    rim = trace(5)[0]
    # Integrate in squared exit radius, with the same field magnitude for zero phase.
    terms = [w * field(rim * math.sqrt(t), distance) for t, w in rule]
    axis = abs(sum(terms)) ** 2
    density = math.pi * rim**4 * axis / (25 * (WAVELENGTH * distance) ** 2) * 1e-6
    relative = axis / sum(map(abs, terms)) ** 2
    # Positive quadrant of two identical disks centered at ±half.
    # Reflection across y conjugates the product. Both reflections preserve its real part.
    half = WAVELENGTH * distance * 100 / 2
    limit = math.acos(half / rim)
    integral = 0.0
    for t, wt in rule:
        y = rim * math.sin(t * limit)
        height = rim * math.cos(t * limit)
        width = height - half
        for u, wu in rule:
            x = width * u
            a = field(math.hypot(x - half, y), distance)
            b = field(math.hypot(x + half, y), distance)
            integral += wt * wu * limit * height * width * (a * b.conjugate()).real
    return density, relative, 4 * integral / (math.pi * 25)


class SingletContrast(unittest.TestCase):
    def test_signed_contrast_and_flux(self):
        output = subprocess.check_output(
            [
                "cargo",
                "run",
                "--locked",
                "--offline",
                "--release",
                "-q",
                "-p",
                "meridian-core",
                "--example",
                "singlet_contrast",
            ],
            cwd=ROOT,
            text=True,
        )
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        worst = 0.0
        for gap in GAPS:
            low, high = (reference(gap, order) for order in (24, 32))
            for a, b in zip(low, high):
                self.assertAlmostEqual(a, b, delta=1e-9)
            for lag, tol in [
                (8, None),
                (32, 0.002),
                (64, 0.001),
                (128, 0.0003),
                (256, 0.0001),
            ]:
                row = next(rows)
                self.assertEqual(len(row), 8)
                values = list(map(float, row[:-1]))
                self.assertTrue(all(map(math.isfinite, values)), row)
                actual, index, flux, density, relative, re, im = values
                self.assertAlmostEqual(actual, gap, delta=1e-12)
                self.assertEqual(index, lag)
                self.assertLess(abs(im), 1e-12)
                self.assertEqual(row[-1], str(lag == 8 and gap == GAPS[0]).lower())
                if tol is None:
                    # Preserve a counterexample to trusting the phase warning alone.
                    if gap == 48.75:
                        self.assertLess(high[2], 0)
                        self.assertGreater(re, 0)
                    continue
                self.assertLess(abs(flux - 1.0), tol)
                for value, expected in zip((density, relative, re), high):
                    self.assertLess(
                        abs(value - expected), tol, (gap, lag, value, expected)
                    )
                self.assertLess(abs(density - high[0]), tol * 0.05)
                if lag == 256:
                    worst = max(worst, abs(re - high[2]))
        self.assertIsNone(next(rows, None))
        print(
            f"W25 checked three singlet gaps. Maximum final signed OTF error {worst:.3e}."
        )


if __name__ == "__main__":
    unittest.main()
