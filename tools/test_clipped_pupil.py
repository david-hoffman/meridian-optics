"""W28. Check transmitted power before image normalization, in mm and µW."""

import csv
from decimal import Decimal as D, localcontext
from io import StringIO
import math
import subprocess
import unittest

from test_exit_pupil import rear
from test_launch_disk import gauss
from test_wavefront_plane import ROOT, advance

HEADER = (
    "front_mm,slope,inner_mm,rings,right_mm,left_mm,power_uw,blocked_uw,flux,"
    "launch_x_mm,launch_y_mm,power_x_mm,power_y_mm"
)
CASES = ((4, 0, 0), (5, 0.05, 0), (5, -0.05, 0), (10, 0.05, 0), (4, 0, 4.5))


def chords(radius, shift, slope, order):
    """Two equal disks centered at 0 and −shift. Integrate vertical chords."""
    norm = (1 + slope**2).sqrt()
    direction = slope / norm, D(0), 1 / norm
    rule = list(gauss(order))
    width = radius - abs(shift) / 2
    power = launch = mapped = D(0)
    # The chord switches circles at u = −shift/2. Start at each tip and
    # square the integration parameter to remove the endpoint square root.
    for t, wt in rule:
        depth = width * t**2
        half = (depth * (2 * radius - depth)).sqrt()
        for side in (-1, 1):
            u = -shift / 2 + side * (width - depth)
            for z, wz in rule:
                v = (2 * z - 1) * half
                weight = 4 * width * t * half * wt * wz
                p, d, _ = rear((u - slope, v, D(-1)), direction)
                x = advance(p, d, (D(45) / 29 - p[2]) / d[2])[0]
                power += weight
                launch += weight * u
                mapped += weight * x
    return power, launch / power, mapped / power


class ClippedPupil(unittest.TestCase):
    def test_midpoints_miss_the_crescent(self):
        shift = 0.05 * (50 - math.sqrt(2475))
        # Even the furthest possible point of either outer ring is clear.
        for r in (5 * 63.5 / 64, 5 * math.sqrt(63.5 / 64)):
            self.assertLess(r + shift, 5)
        # Yet the continuous overlap loses over 0.125 µW.
        lost = 50 * math.asin(shift / 10) + shift * math.sqrt(25 - shift**2 / 4)
        self.assertGreater(lost, 0.125)
        # At 128 equal-area rings the first angular midpoint is blocked.
        r = 5 * math.sqrt(127.5 / 128)
        self.assertGreater(
            r**2 + shift**2 + 2 * r * shift * math.cos(math.pi / 2048), 25
        )

    def test_power_and_signed_centers(self):
        command = "cargo run --release --offline --locked -q -p meridian-core --example clipped_pupil"
        output = subprocess.check_output(command.split(), cwd=ROOT, text=True)
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        for front, slope, inner in CASES:
            with self.subTest(case=(front, slope, inner)), localcontext() as ctx:
                ctx.prec = 50
                radius = min(front, 5)
                s = D(str(slope))
                # Project the front rim along the incident rays onto z = 0.
                delta = s * (50 - D(2500 - front**2).sqrt())
                shift = delta if front == 5 else D(0)
                d = float(abs(shift))
                incident = math.pi * (25 - inner**2)
                power = 2 * radius**2 * math.acos(d / (2 * radius)) - d * math.sqrt(
                    radius**2 - d**2 / 4
                )
                if inner:
                    self.assertLess(front, inner)
                else:
                    low, high = (chords(radius, shift, s, n) for n in (12, 20))
                    for a, b in zip(low, high):
                        self.assertLess(abs(a - b), D("1e-12"))
                    self.assertAlmostEqual(float(high[0]), power, delta=1e-12)
                    self.assertAlmostEqual(
                        float(high[1]), -float(shift) / 2, delta=1e-14
                    )
                    if slope:
                        self.assertGreater(
                            float(high[2]) * slope * (-1 if shift else 1), 0
                        )
                previous = None
                for n in (8, 16, 32, 64):
                    row = next(rows)
                    self.assertEqual(len(row), 13)
                    self.assertEqual(
                        tuple(map(float, row[:4])), (front, slope, inner, n)
                    )
                    right, left, passed, blocked, flux = map(float, row[4:9])
                    self.assertAlmostEqual(
                        right, min(5, front - float(delta)), delta=1e-10
                    )
                    self.assertAlmostEqual(
                        left, min(5, front + float(delta)), delta=1e-10
                    )
                    self.assertAlmostEqual(passed + blocked, incident, delta=1e-9)
                    self.assertAlmostEqual(flux, passed / incident, delta=1e-12)
                    self.assertGreaterEqual(min(passed, blocked), 0)
                    self.assertLessEqual(flux, 1)
                    if inner:
                        self.assertEqual((passed, flux), (0, 0))
                        self.assertEqual(row[9:], [""] * 4)
                        continue
                    u, v, x, y = map(float, row[9:])
                    self.assertTrue(all(map(math.isfinite, (u, v, x, y))))
                    self.assertLess(max(abs(v), abs(y)), 1e-10)
                    errors = (
                        abs(passed - power),
                        abs(u - float(high[1])),
                        abs(x - float(high[2])),
                    )
                    for i, error in enumerate(errors):
                        self.assertLess(error, 1e-6 * (64 / n) ** 2)
                        if previous is not None:
                            self.assertLess(error, max(1e-9, previous[i] * 0.4))
                    previous = errors
        self.assertIsNone(next(rows, None))


if __name__ == "__main__":
    unittest.main()
