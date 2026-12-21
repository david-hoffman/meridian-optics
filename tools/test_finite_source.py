"""W22. Trace a finite point via conserved transverse optical momentum."""

import csv
from decimal import Decimal as D, localcontext
from io import StringIO
import subprocess
import unittest

from test_wavefront_plane import ROOT, TAU, distance

HEADER = "gap_mm,u_mm,v_mm,z_m,x_m,y_m,opd_m,waves,radians"
IMAGE = D("1.25")
WAVELENGTH = D("0.0005")  # vacuum mm


def arrival(u, v, gap):
    """Work in mm. Both surfaces are planar, with the stop on the first."""
    air = ((u + 3) ** 2 + v * v + 16).sqrt()
    px, py = (u + 3) / air, v / air
    x, y, length = u, v, air
    # The virtual pupil is a signed continuation through the final
    # medium. Do not retrace or refract backwards at the rear face.
    for index, dz in ((D("1.5"), 6), (IMAGE, gap)):
        pz = (index**2 - px**2 - py**2).sqrt()
        x += dz * px / pz
        y += dz * py / pz
        length += dz * index**2 / pz
    return (x, y, D(6) + gap), length


def reference():
    center, _ = arrival(D(0), D(0), 10)
    # Stop at z=0 seen through 6 mm of glass. The exit image is
    # 6 * 1.25/1.5 = 5 mm before the rear face (z=1 mm).
    for detector in (2, 8):
        for i in range(-9, 10):
            for j in range(-9, 10):
                if i * i + j * j > 81:
                    continue
                u, v = D(i) / 2, D(j) / 2
                for gap in (detector, -5):
                    chief, base = arrival(D(0), D(0), gap)
                    point, path = arrival(u, v, gap)
                    opd = (
                        path
                        - base
                        + IMAGE * (distance(center, point) - distance(center, chief))
                    )
                    waves = opd / WAVELENGTH
                    x, y, z = point
                    yield (
                        detector,
                        u,
                        v,
                        z / 1000,
                        x / 1000,
                        y / 1000,
                        opd / 1000,
                        waves,
                        TAU * waves,
                    )


class FiniteSource(unittest.TestCase):
    def test_signed_phase_and_positions(self):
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
                "finite_source",
            ],
            cwd=ROOT,
            text=True,
        )
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        with localcontext() as ctx:
            ctx.prec = 70
            errors = []
            for row, expected in zip(rows, reference(), strict=True):
                actual = tuple(map(D, row))
                self.assertEqual(len(actual), len(expected))
                self.assertTrue(all(x.is_finite() for x in actual), row)
                self.assertEqual(actual[:3], expected[:3])
                for i in range(3, 6):
                    self.assertLessEqual(abs(actual[i] - expected[i]), D("1e-12"), row)
                error = max(
                    abs(actual[i] - expected[i]) / scale
                    for i, scale in [(6, WAVELENGTH / 1000), (7, 1), (8, TAU)]
                )
                self.assertLessEqual(error, D("1e-8"), row)
                errors.append(error)
        self.assertEqual(len(errors), 1012)
        print(
            f"W22 checked {len(errors):,} finite-source samples. Maximum phase error {max(errors):.3e} waves."
        )


if __name__ == "__main__":
    unittest.main()
