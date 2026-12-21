"""W20. Signed continuation from the singlet's last hit to its virtual exit pupil."""

import csv
from decimal import Decimal as D, localcontext
from io import StringIO
import subprocess
import unittest

from test_wavefront_plane import ROOT, TAU, VACUUM_MM, advance, distance, dot

HEADER = "slope,shift_mm,plane_mm,u_mm,v_mm,z_m,radius_m,x_m,y_m,opd_m,waves,radians"


def rear(launch, direction):
    """Solve the two sphere quadratics in mm and apply vector Snell refraction."""
    p, d, index, path = launch, direction, D(1), D(0)
    for center, radius, after in [(50, 50, D("1.5")), (-45, -50, D(1))]:
        q = p[0], p[1], p[2] - center
        a, b, c = dot(d, d), dot(q, d), dot(q, q) - radius**2
        root = (b * b - a * c).sqrt()
        t = (-b - root if radius > 0 else -b + root) / a
        hit = advance(p, d, t)
        if t <= 0 or hit[0] ** 2 + hit[1] ** 2 > 100:
            raise ValueError("Expected a forward clear hit")
        path += index * distance(p, hit)
        normal = hit[0] / radius, hit[1] / radius, (hit[2] - center) / radius
        cosine = -dot(d, normal)
        ratio = index / after
        transmitted = (1 - ratio**2 * (1 - cosine**2)).sqrt()
        d = advance(tuple(ratio * x for x in d), normal, ratio * cosine - transmitted)
        p, index = hit, after
    return p, d, path


def reference():
    """The result is independent of any intermediate plane in outgoing air."""
    # In reduced angles, B = 5/1.5 mm and D = 1 - B*(1-1.5)/(-50).
    # Image the full 10 mm stop radius, even though the launch disk spans 5 mm.
    b = D(5) / D("1.5")
    d = 1 - b / 100
    z, radius = 5 - b / d, 10 / d
    for slope in (D("-0.05"), D(0), D("0.05")):
        norm = (1 + slope * slope).sqrt()
        incident = slope / norm, D(0), 1 / norm
        hits = {}
        for u in range(-5, 6):
            for v in range(-5, 6):
                if u * u + v * v > 25:
                    continue
                p, outgoing, path = rear((u - slope, D(v), D(-1)), incident)
                # Extrapolate in image-space air. The signed length is negative.
                t = (z - p[2]) / outgoing[2]
                hits[u, v] = advance(p, outgoing, t), path + t
        chief, base = hits[0, 0]
        p, outgoing, _ = rear((-slope, D(0), D(-1)), incident)
        for shift in (D("-0.1"), D(0), D("0.1")):
            focus = 5 + D(2900) / 59 + shift
            center = advance(p, outgoing, (focus - p[2]) / outgoing[2])
            sphere = distance(center, chief)
            for plane in (6, 10):
                for (u, v), (point, path) in hits.items():
                    opd = (
                        incident[0] * u
                        + (path - base)
                        + (distance(center, point) - sphere)
                    )
                    waves = opd / VACUUM_MM
                    yield (
                        slope,
                        shift,
                        plane,
                        u,
                        v,
                        z / 1000,
                        radius / 1000,
                        point[0] / 1000,
                        point[1] / 1000,
                        opd / 1000,
                        waves,
                        TAU * waves,
                    )


class ExitPupil(unittest.TestCase):
    def test_virtual_pupil_from_both_air_planes(self):
        output = subprocess.check_output(
            [
                "cargo",
                "run",
                "--offline",
                "--locked",
                "-q",
                "-p",
                "meridian-core",
                "--example",
                "exit_pupil",
            ],
            cwd=ROOT,
            text=True,
        )
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        with localcontext() as ctx:
            ctx.prec = 70
            errors = []
            for row, target in zip(rows, reference(), strict=True):
                self.assertEqual(len(row), len(target))
                actual = tuple(map(D, row))
                self.assertTrue(all(x.is_finite() for x in actual), row)
                self.assertEqual(actual[:5], target[:5])
                for i in range(5, 9):
                    self.assertLessEqual(abs(actual[i] - target[i]), D("1e-12"), row)
                error = max(
                    abs(actual[i] - target[i]) / scale
                    for i, scale in [(9, VACUUM_MM / 1000), (10, 1), (11, TAU)]
                )
                self.assertLessEqual(error, D("1e-8"), row)
                errors.append(error)
        self.assertEqual(len(errors), 1458)
        print(
            f"W20 checked {len(errors):,} exit pupil samples. "
            f"Maximum phase error {max(errors):.3e} waves."
        )

    def test_axial_rim(self):
        # Independent W18 half-chord trace extended back from z = 6 mm.
        with localcontext() as ctx:
            ctx.prec = 70
            rim = next(r for r in reference() if r[:5] == (0, 0, 6, 5, 0))
            self.assertAlmostEqual(
                rim[7] * 1000, D("5.169506027892900"), delta=D("1e-14")
            )
            self.assertAlmostEqual(rim[10], D("-3.237636073773794"), delta=D("1e-14"))


if __name__ == "__main__":
    unittest.main()
