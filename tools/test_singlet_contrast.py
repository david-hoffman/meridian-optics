"""W25–W26. Continuous radial and disk-overlap integrals in mm, independent of the FFT."""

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


def field(rho, distance, wavelength):
    r = rho * 29 / 30
    for _ in range(3):
        projected, derivative, _ = trace(r)
        r -= (projected - rho) / derivative
    projected, derivative, path = trace(r)
    if abs(projected - rho) > 1e-12 or derivative <= 0:
        raise ArithmeticError("pupil inversion failed")
    amplitude = math.sqrt(r / (rho * derivative))
    opd = path + rho**2 / (math.hypot(distance, rho) + distance)
    return cmath.rect(amplitude, math.tau * opd / wavelength)


def reference(gap, order, wavelength=WAVELENGTH):
    distance = 5 + gap - PUPIL_Z
    return integrate_pupil(
        trace(5)[0],
        distance,
        wavelength,
        order,
        lambda r: field(r, distance, wavelength),
    )


def integrate_pupil(rim, distance, wavelength, order, sample, *, frequency=100.0):
    """Continuous circular pupil from a lossless 5 mm launch disk."""
    rule = [(float(t), float(w)) for t, w in gauss(order)]
    # Integrate in squared exit radius, with the same field magnitude for zero phase.
    terms = [w * sample(rim * math.sqrt(t)) for t, w in rule]
    axis = abs(sum(terms)) ** 2
    density = math.pi * rim**4 * axis / (25 * (wavelength * distance) ** 2) * 1e-6
    relative = axis / sum(map(abs, terms)) ** 2
    # Positive quadrant of two identical disks centered at ±half.
    # Reflection across y conjugates the product. Both reflections preserve its real part.
    if not math.isfinite(frequency) or frequency < 0:
        raise ValueError("Expected a finite radial frequency in cycles/mm")
    half = wavelength * distance * frequency / 2
    if half >= rim:
        return density, relative, 0.0
    limit = math.acos(half / rim)
    integral = 0.0
    for t, wt in rule:
        y = rim * math.sin(t * limit)
        height = rim * math.cos(t * limit)
        width = height - half
        for u, wu in rule:
            x = width * u
            a = sample(math.hypot(x - half, y))
            b = sample(math.hypot(x + half, y))
            integral += wt * wu * limit * height * width * (a * b.conjugate()).real
    return density, relative, 4 * integral / (math.pi * 25)


def example(*args):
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
            "--",
            *args,
        ],
        cwd=ROOT,
        text=True,
    )
    return csv.reader(StringIO(output), strict=True)


class SingletContrast(unittest.TestCase):
    def test_overlap_limit(self):
        def uniform(frequency):
            return integrate_pupil(
                5, 100, 0.001, 16, lambda _: 1.0, frequency=frequency
            )

        self.assertGreater(uniform(99.9)[2], 0.0)
        self.assertEqual(uniform(100.0)[2], 0.0)
        self.assertEqual(uniform(100.1)[2], 0.0)
        for invalid in (-1.0, math.nan, math.inf):
            with self.assertRaises(ValueError):
                uniform(invalid)

    def test_signed_contrast_and_flux(self):
        rows = example()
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


def integrate_band(rule, order):
    # Each entry is a fraction of the wavelength interval, with quadrature weight.
    # The mean detected energy density is two. Normalize before integration.
    density = transfer = 0.0
    for t, weight in rule:
        energy = weight * (0.5 + t)
        center, _, signed = reference(48.75, order, (500 + 230 * t) * 1e-6)
        density += energy * center
        transfer += energy * signed
    return density, transfer


def sampled_pupil(rim, distance, wavelength, lag, sample):
    """100 cycles/mm, in air. Return sampled power in mm², density in µm⁻² and OTF."""
    if type(lag) is not int or lag <= 0:
        raise ValueError("Expected a positive integer lag")
    pitch = wavelength * distance * 100 / lag
    if 2 * lag * pitch < rim:
        raise ValueError("Pupil does not fit on the sampled grid")
    power = 0.0
    axis = 0j
    overlap = 0j
    # Sample a quadrant and reflect about x=0. The other half in y
    # contributes the same power and correlation, and doubles the field.
    for j in range(2 * lag):
        half = []
        for i in range(2 * lag):
            rho = math.hypot(i + 0.5, j + 0.5) * pitch
            half.append(sample(rho) if rho <= rim else 0j)
        row = half[::-1] + half
        axis += sum(row)
        power += sum(abs(z) ** 2 for z in row)
        overlap += sum(a * b.conjugate() for a, b in zip(row, row[lag:]))
    if not power > 0:
        raise ValueError("Unresolved sampled pupil")
    density = 2 * abs(axis * pitch / (wavelength * distance)) ** 2 / power * 1e-6
    return 2 * power * pitch**2, density, overlap.real / power


def sampled_pair():
    """Two midpoint bins at L=64. Direct finite sums without an FFT or radial table."""
    lag = 64
    distance = 5 + 48.75 - PUPIL_Z
    rim = trace(5)[0]
    density = transfer = 0.0
    for wavelength, energy in [(0.0005575, 3 / 8), (0.0006725, 5 / 8)]:
        _, center, signed = sampled_pupil(
            rim,
            distance,
            wavelength,
            lag,
            lambda rho, w=wavelength: field(rho, distance, w),
        )
        density += energy * center
        transfer += energy * signed
    return density, transfer


class BroadBand(unittest.TestCase):
    def test_refine_spectrum_and_pupil_separately(self):
        def continuous(n, order):
            return integrate_band([(float(t), float(w)) for t, w in gauss(n)], order)

        band = continuous(16, 32)
        for a, b in zip(band, continuous(12, 24)):
            self.assertAlmostEqual(a, b, delta=1e-10)
        self.assertGreater(band[1], 0)
        # Isolate the spectral error by integrating each midpoint over
        # a continuous pupil. Halving the step should quarter both errors.
        discrete = {}
        for count in (1, 2, 4, 8, 16, 32):
            rule = [((i + 0.5) / count, 1 / count) for i in range(count)]
            discrete[count] = integrate_band(rule, 24)
            if count >= 8:
                for a, b, target in zip(discrete[count], discrete[count // 2], band):
                    ratio = (a - target) / (b - target)
                    self.assertAlmostEqual(ratio, 0.25, delta=0.01)
        self.assertLess(discrete[1][1], 0)
        self.assertGreater(discrete[2][1], 0)
        self.assertLess(abs(discrete[32][0] - band[0]), 6e-7)
        self.assertLess(abs(discrete[32][1] - band[1]), 6e-6)

        rows = example("--band")
        self.assertEqual(
            next(rows),
            [
                "lines",
                "lag",
                "center_per_um2",
                "otf_re_100_per_mm",
                "otf_im_100_per_mm",
                "phase_alias_risk",
            ],
        )
        for count, lag in [
            (1, 128),
            (2, 64),
            (2, 128),
            (2, 256),
            (4, 128),
            (8, 128),
            (16, 128),
            (32, 128),
        ]:
            n, index, center, re, im, alias = next(rows)
            self.assertEqual((int(n), int(index)), (count, lag))
            self.assertEqual(alias, "false")
            density, transfer, imaginary = map(float, (center, re, im))
            self.assertLess(abs(imaginary), 1e-12)
            # Compare to the same discrete spectrum, not the continuum band.
            d, h = discrete[count]
            self.assertLess(abs(density - d), 3e-5, (count, lag))
            self.assertLess(abs(transfer - h), 4e-4, (count, lag))
            if count == 2:
                self.assertEqual(transfer < 0, lag == 64)
                if lag == 64:
                    direct_density, direct_transfer = sampled_pair()
                    self.assertAlmostEqual(density, direct_density, delta=1e-8)
                    self.assertAlmostEqual(transfer, direct_transfer, delta=1e-8)
                if lag == 256:
                    self.assertLess(abs(transfer - h), 4e-5)
            if count == 32:
                self.assertLess(abs(density - d), 3e-6)
                self.assertLess(abs(transfer - h), 1e-5)
                self.assertLess(abs(transfer - band[1]), 2e-5)
        self.assertIsNone(next(rows, None))
        print(
            f"W26 continuous band. Center {band[0]:.10f} µm⁻², signed OTF {band[1]:+.10f}."
        )


if __name__ == "__main__":
    unittest.main()
