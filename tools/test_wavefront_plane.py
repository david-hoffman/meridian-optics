"""W18. Independent signed phase on the singlet's z = 6 mm plane."""
import csv
from decimal import Decimal as D, localcontext
from io import StringIO
from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
HEADER = "slope,shift_mm,u_mm,v_mm,x_m,y_m,opd_m,waves,radians"
VACUUM_MM = D("0.0005875618")
TAU = D("6.283185307179586476925286766559005768394338798750211641949889")


def dot(a, b):
    return sum(x*y for x, y in zip(a, b))


def advance(p, d, t):
    return tuple(x + t*y for x, y in zip(p, d))


def distance(a, b):
    return sum((x-y)**2 for x, y in zip(a, b)).sqrt()


def pupil(slope, u, v, incident):
    """Return the hit, exit direction and launch-to-plane optical length in mm."""
    p, d = (u - slope, D(v), D(-1)), incident
    n, path = D(1), D(0)
    for center, radius, after in [(50, 50, D("1.5")), (-45, -50, D(1))]:
        # Project the sphere center onto the ray, then select the vertex cap.
        offset = (p[0], p[1], p[2] - center)
        along = -dot(offset, d)
        foot = advance(offset, d, along)
        chord = (radius**2 - dot(foot, foot)).sqrt()
        hit = advance(p, d, along - chord if radius > 0 else along + chord)
        if hit[2] <= p[2] or hit[0]**2 + hit[1]**2 > 100:
            raise ValueError("Expected a forward, clear singlet hit")
        path += n * distance(p, hit)
        # Scale the tangential component by the index ratio and restore unit length.
        normal = (hit[0]/radius, hit[1]/radius, (hit[2]-center)/radius)
        tangent = tuple(t*n/after for t in advance(d, normal, -dot(d, normal)))
        d = advance(tangent, normal, -(1 - dot(tangent, tangent)).sqrt())
        p, n = hit, after
    point = advance(p, d, (6 - p[2])/d[2])
    return point, d, path + n * distance(p, point)


def reference():
    for slope in (D("-0.05"), D(0), D("0.05")):
        norm = (1 + slope**2).sqrt()
        incident = (slope/norm, D(0), 1/norm)
        chief, direction, base = pupil(slope, 0, 0, incident)
        for shift in (D("-0.1"), D(0), D("0.1")):
            z = 5 + D(2900)/59 + shift
            center = advance(chief, direction, (z - chief[2])/direction[2])
            radius = distance(center, chief)
            for u in range(-5, 6):
                for v in range(-5, 6):
                    if u*u + v*v > 25:
                        continue
                    p, _, path = pupil(slope, u, v, incident)
                    # Launch positions differ by (u,v,0). The incident wave is tilted in x.
                    opd = incident[0]*u + (path - base) + (distance(center, p) - radius)
                    waves = opd / VACUUM_MM
                    yield (slope, shift, u, v, p[0]/1000, p[1]/1000, opd/1000, waves, TAU*waves)


class WavefrontPlane(unittest.TestCase):
    def test_signed_phase_against_decimal_trace(self):
        output = subprocess.check_output([
            "cargo", "run", "--offline", "--locked", "-q", "-p", "meridian-core",
            "--example", "wavefront",
        ], cwd=ROOT, text=True)
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        with localcontext() as context:
            context.prec = 60
            errors = []
            for row, expected in zip(rows, reference(), strict=True):
                self.assertEqual(len(row), len(expected))
                actual = tuple(map(D, row))
                self.assertTrue(all(x.is_finite() for x in actual), row)
                self.assertEqual(actual[:4], expected[:4])
                for i in (4, 5):
                    self.assertLessEqual(abs(actual[i] - expected[i]), D("1e-12"), row)
                # Compare each reported phase independently in waves.
                error = max(abs(actual[i] - expected[i])/scale
                            for i, scale in [(6, VACUUM_MM/1000), (7, 1), (8, TAU)])
                self.assertLessEqual(error, D("1e-8"), row)
                errors.append(error)
        self.assertEqual(len(errors), 729)
        print(f"W18 checked {len(errors)} signed samples. Maximum error {max(errors):.3e} waves.")


if __name__ == "__main__":
    unittest.main()
