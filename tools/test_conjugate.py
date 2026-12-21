"""I39. Independent surface vergences and meridional rays. All lengths in mm."""

import csv
from decimal import Decimal as D, localcontext
from io import StringIO
import subprocess
import unittest

from test_wavefront_plane import ROOT, pupil

HEADER = "object_distance_mm,image_gap_mm,magnification,object_y_mm,ideal_y_mm,stop_y_mm,ray_y_mm"


def reference():
    for distance in (D(100), D(50), D(25)):
        # Reduced vergence is index divided by signed distance to the image.
        # The first refraction gives zero vergence at 100 mm. The gap
        # formula also works for that parallel intermediate bundle.
        front = -1 / distance + D("0.01")
        rear = front / (1 - 5 * front / D("1.5")) + D("0.01")
        gap = 1 / rear
        gain = -3000 / (59 * distance - 2900)
        for stop in (D(-5), D(0), D(5)):
            # Aim at the actual front cap, not y=stop on the vertex plane.
            z = 50 - (2500 - stop**2).sqrt()
            slope = (stop - 1) / (distance + z)
            norm = (1 + slope**2).sqrt()
            incident = (D(0), slope / norm, 1 / norm)
            # Join the independent W18 tracer at z=-1. It intersects the
            # two caps, refracts the tangential component and exits at z=6.
            y = 1 + (distance - 1) * slope
            point, direction, _ = pupil(D(0), D(0), y, incident)
            at_image = point[1] + (gap - 1) * direction[1] / direction[2]
            yield distance, gap, gain, D(1), gain, stop, at_image


class FiniteConjugate(unittest.TestCase):
    def test_paraxial_and_finite_aperture_images(self):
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
                "conjugate",
            ],
            cwd=ROOT,
            text=True,
        )
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        with localcontext() as ctx:
            ctx.prec = 60
            errors = []
            for row, expected in zip(rows, reference(), strict=True):
                actual = tuple(map(D, row))
                self.assertEqual(len(actual), len(expected))
                self.assertTrue(all(x.is_finite() for x in actual), row)
                for i in (0, 3, 5):
                    self.assertEqual(actual[i], expected[i])
                for i in (1, 2, 4):
                    self.assertLessEqual(
                        abs(actual[i] / expected[i] - 1), D("1e-12"), row
                    )
                errors.append(abs(actual[6] - expected[6]))
                self.assertLessEqual(errors[-1], D("1e-10"), row)
            self.assertEqual(len(errors), 9)
            print(
                f"I39 checked nine finite rays. Largest height error {max(errors):.3e} mm."
            )


if __name__ == "__main__":
    unittest.main()
