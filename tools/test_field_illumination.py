"""W27. Boundary and launch-plane integrals for a tilted collimated singlet."""

import csv
from decimal import Decimal as D, localcontext
from io import StringIO
import math
import subprocess
import unittest

from test_exit_pupil import rear
from test_launch_disk import circle, gauss
from test_wavefront_plane import ROOT, advance

HEADER = (
    "slope,rings,area_mm2,area_x_mm,area_y_mm,power_uw,power_x_mm,power_y_mm,"
    "center_gain,right_gain,left_gain,top_gain,skew_gain,x_u,x_v,y_u,y_v"
)


def oracle(slope, order):
    """All distances in mm. Work at high precision in the two sphere quadratics."""
    norm = (1 + slope**2).sqrt()
    direction = slope / norm, D(0), 1 / norm

    def point(u, v):
        p, d, _ = rear((u - slope, v, D(-1)), direction)
        return advance(p, d, (D(45) / 29 - p[2]) / d[2])[:2]

    def differential(u, v):
        step = D("1e-14")
        xp, yp = point(u + step, v)
        xm, ym = point(u - step, v)
        xq, yq = point(u, v + step)
        xr, yr = point(u, v - step)
        return tuple(z / (2 * step) for z in (xp - xm, xq - xr, yp - ym, yq - yr))

    def gain(u, v):
        a, b, c, d = differential(D(u), D(v))
        return 1 / (a * d - b * c)

    # Green's theorem on the rim. No interior Jacobian or polygon areas.
    angles = list(circle(2 * order))
    areas = []
    xs = []
    ys = []
    for co, si in angles:
        u, v = 5 * co, 5 * si
        x, y = point(u, v)
        a, b, c, d = differential(u, v)
        dx, dy = -a * v + b * u, -c * v + d * u
        areas.append(x * dy - y * dx)
        xs.append(x**2 * dy)
        ys.append(-(y**2) * dx)
    area = sum(areas) * D(str(math.pi)) / len(angles)
    # Uniform irradiance in the launch plane. Average mapped positions
    # over equal incident power, independent of the exit area density.
    px = py = D(0)
    for t, weight in gauss(order):
        r = 5 * t.sqrt()
        for co, si in angles:
            x, y = point(r * co, r * si)
            px += x * weight / len(angles)
            py += y * weight / len(angles)
    return [
        float(area),
        float(sum(xs) / sum(areas)),
        float(sum(ys) / sum(areas)),
        25 * math.pi,
        float(px),
        float(py),
        *[float(gain(u, v)) for u, v in [(0, 0), (5, 0), (-5, 0), (0, 5), (3, 4)]],
        *map(float, differential(D(3), D(4))),
    ]


class FieldIllumination(unittest.TestCase):
    def test_flux_and_distinct_centroids(self):
        output = subprocess.check_output(
            [
                "cargo",
                "run",
                "--offline",
                "--locked",
                "--release",
                "-q",
                "-p",
                "meridian-core",
                "--example",
                "field_illumination",
            ],
            cwd=ROOT,
            text=True,
        )
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        for slope in (D("-0.05"), D(0), D("0.05")):
            with localcontext() as ctx:
                ctx.prec = 60
                low, high = (oracle(slope, n) for n in (8, 16))
            for a, b in zip(low, high):
                self.assertAlmostEqual(a, b, delta=1e-12)
            if not slope:
                self.assertAlmostEqual(high[6], (29 / 30) ** 2, delta=1e-14)
            else:
                self.assertGreater(abs(high[1] - high[4]), 0.001)
                # Keep the same (3, 4) point as the field reverses. It is
                # off the symmetry axis, so the skew terms need not mirror.
                self.assertEqual(high[12] > 0, slope > 0)
                self.assertLess(high[13], 0)
            previous = None
            coarse = None
            for rings in (8, 16, 32, 64):
                field, count, *values = map(float, next(rows))
                self.assertEqual((field, count), (float(slope), rings))
                self.assertEqual(len(values), len(high))
                self.assertTrue(all(map(math.isfinite, values)))
                errors = [abs(x - y) for x, y in zip(values, high)]
                scale = (64 / rings) ** 2
                for i in (0, 3):
                    self.assertLess(errors[i], 0.0006 * scale)
                    if previous:
                        self.assertAlmostEqual(
                            errors[i] / previous[i], 0.25, delta=0.01
                        )
                for i in (1, 2, 4, 5):
                    self.assertLess(errors[i], 1e-6 * scale)
                self.assertLess(max(errors[6:]), 1e-9 * scale)
                if previous:
                    self.assertAlmostEqual(
                        max(errors[6:]) / max(previous[6:]), 0.25, delta=0.02
                    )
                if rings == 64:
                    for i in (0, 3):
                        extrapolated = (4 * values[i] - coarse[i]) / 3
                        self.assertAlmostEqual(extrapolated, high[i], delta=1e-8)
                coarse = values
                previous = errors
            print(
                f"W27 slope {slope}. Area {high[0]:.9f} mm², power {values[3]:.9f} µW."
            )
        self.assertIsNone(next(rows, None))


if __name__ == "__main__":
    unittest.main()
