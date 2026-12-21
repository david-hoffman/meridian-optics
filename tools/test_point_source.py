"""I40. Compute the solid angle on the rim plane. Lengths in mm, power in W."""

import csv
from decimal import Decimal as D, localcontext
from io import StringIO
from math import comb
import subprocess
from typing import NamedTuple
import unittest

from test_launch_disk import circle, gauss
from test_wavefront_plane import ROOT, TAU, pupil

HEADER = "object_y_mm,rings,angles,power_w,y_mm,rms_mm,best_gap_mm,best_rms_mm,best_y_mm,equal_area_gap_mm"


def rays(h, rings, angles, equal_area):
    # Independently integrate the incident cone on the plane through
    # the front rim. The equal-area control instead targets the cap.
    azimuths = list(circle(angles))
    for u, weight in gauss(rings):
        r = 5 * u.sqrt()
        dz = 150 - (2500 - r**2 if equal_area else D(2475)).sqrt()
        area = TAU * 25 * weight / (2 * angles)
        for c, s in azimuths:
            x, y = r * c, r * s - h
            distance = (x * x + y * y + dz * dz).sqrt()
            power = area if equal_area else area * dz / distance**3
            incident = (x / distance, y / distance, dz / distance)
            # Join the independent W18 sphere trace at z = -1.
            start_x, start_y = 99 * x / dz, h + 99 * y / dz
            (px, py, pz), (a, b, cz), _ = pupil(D(0), start_x, start_y, incident)
            yield power, px, py, pz, a / cz, b / cz


class Result(NamedTuple):
    power_w: D
    centre_100_mm: D
    rms_100_mm: D
    best_gap_mm: D
    best_rms_mm: D
    best_centre_mm: D


def reference(h, rings, angles, *, equal_area=False):
    bundle = list(rays(h, rings, angles, equal_area))
    power = sum(ray[0] for ray in bundle)

    def spot(gap):
        hits = [
            (w, x + a * (5 + gap - z), y + b * (5 + gap - z))
            for w, x, y, z, a, b in bundle
        ]
        cx = sum(w * x for w, x, _ in hits) / power
        cy = sum(w * y for w, _, y in hits) / power
        variance = sum(w * ((x - cx) ** 2 + (y - cy) ** 2) for w, x, y in hits) / power
        return cy, variance

    # Variance about the moving centroid is quadratic in detector gap.
    # Recover its vertex from independent spot measurements 1 mm apart.
    cy, v = spot(100)
    left, right = spot(99)[1], spot(101)[1]
    curvature = left - 2 * v + right
    assert curvature > 0
    gap = 100 + (left - right) / (2 * curvature)
    assert gap > 0
    best_y, best_v = spot(gap)
    return Result(power, cy, v.sqrt(), gap, best_v.sqrt(), best_y)


def cone_power(h):
    """Second solid-angle calculation in polar coordinates about the source."""
    length = 150 - D(2475).sqrt()
    if h == 0:
        return TAU * (1 - length / (length**2 + 25).sqrt())
    # The source projection is right on the rim. In the inward half-plane,
    # the radial limit of the disk is 10 cos(phi). Expand 1-cos(theta_max)
    # by the binomial theorem and integrate cos(phi)^(2k) over that half-plane.
    assert abs(h) == 5
    q = (10 / length) ** 2 / 16
    return -TAU / 2 * sum(comb(2 * k, k) ** 2 * (-q) ** k for k in range(1, 30))


class PointSource(unittest.TestCase):
    def test_power_and_focus(self):
        output = subprocess.check_output(
            [
                "cargo",
                "run",
                "-q",
                "--offline",
                "--locked",
                "-p",
                "meridian-core",
                "--example",
                "point_source",
            ],
            cwd=ROOT,
            text=True,
        )
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        with localcontext() as ctx:
            ctx.prec = 55
            for h in [0, 5, -5]:
                coarse = reference(h, 16, 32)
                target = reference(h, 32, 64)
                for a, b in zip(coarse, target, strict=True):
                    self.assertLess(abs(a - b), D("1e-36"))
                self.assertLess(abs(target.power_w - cone_power(h)), D("1e-48"))
                area_gap = reference(h, 16, 32, equal_area=True).best_gap_mm
                self.assertLess(
                    abs(area_gap - reference(h, 32, 64, equal_area=True).best_gap_mm),
                    D("1e-36"),
                )
                expected = (*target, area_gap)
                limits = tuple(
                    map(D, ("1.2e-12", "4e-9", "3e-7", "7e-6", "1e-7", "4e-7", "7e-6"))
                )
                previous = None
                for n in [8, 16, 32, 64, 128, 256]:
                    row = tuple(map(D, next(rows)))
                    self.assertTrue(all(value.is_finite() for value in row))
                    self.assertEqual(row[:3], (h, n, n))
                    errors = [
                        abs(a - b) for a, b in zip(row[3:], expected, strict=True)
                    ]
                    for i, error in enumerate(errors):
                        self.assertLess(error, limits[i] * (256 // n) ** 2, (h, n, i))
                        if previous is not None:
                            self.assertLess(
                                error,
                                max(D("1e-14"), D("0.30") * previous[i]),
                                (h, n, i),
                            )
                    previous = errors
                self.assertTrue(
                    D("0.0015") < target.best_gap_mm - area_gap < D("0.0020")
                )
                print(
                    f"I40 object y = {h} mm. Power {target.power_w:.12f} W, best gap {target.best_gap_mm:.9f} mm, equal-area gap {area_gap:.9f} mm."
                )
        self.assertIsNone(next(rows, None))


if __name__ == "__main__":
    unittest.main()
