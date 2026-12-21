"""W19. Signed mode projections of W18 phase over a uniformly lit launch disk."""
import csv
from decimal import Decimal as D, localcontext
from io import StringIO
from math import cos, pi
import subprocess
import unittest

from test_wavefront_plane import ROOT, VACUUM_MM, advance, distance, pupil

HEADER = ("slope,shift_mm,panels,azimuths,piston,tilt_x,tilt_y,defocus,"
          "rms,without_piston,without_tilts,residual")
CASES = ((0, 0), (D("0.05"), 0), (D("-0.05"), 0), (0, D("0.1")))
RULES = ((8, 8), (16, 12), (32, 16), (64, 24), (128, 32))


def gauss(n):
    """One Gauss–Legendre rule on the full squared-radius interval [0,1]."""
    for i in range(1, n+1):
        # Only the Newton starting guess uses binary64.
        x = D(cos(pi*(i-0.25)/(n+0.5)))
        for _ in range(9):
            prev, p = D(1), x
            for j in range(2, n+1):
                prev, p = p, ((2*j-1)*x*p - (j-1)*prev)/j
            derivative = n*(prev-x*p)/(1-x*x)
            x -= p/derivative
        yield (1+x)/2, 1/((1-x*x)*derivative**2)


def circle(n):
    """Equally spaced azimuths by repeated half-angle rotation, n = 16, 32, 64."""
    c = D(0)
    for _ in range(n.bit_length()-3):
        c = ((1+c)/2).sqrt()
    s = (1-c*c).sqrt()
    x, y = D(1), D(0)
    for _ in range(n):
        yield x, y
        x, y = x*c-y*s, y*c+x*s


def reference(slope, shift_mm, order):
    """The phase is evaluated at z=6 mm, the disk coordinates at launch."""
    norm = (1 + D(slope)**2).sqrt()
    incident = (slope/norm, D(0), 1/norm)
    chief, direction, base = pupil(slope, 0, 0, incident)
    focus = 5 + D(2900)/59 + shift_mm
    center = advance(chief, direction, (focus-chief[2])/direction[2])
    radius = distance(chief, center)
    angles = list(circle(2*order))
    coefficients = [D(0)]*4
    energy = D(0)
    for u, weight in gauss(order):
        r = u.sqrt()
        for c, s in angles:
            x, y = r*c, r*s
            hit, _, path = pupil(slope, 5*x, 5*y, incident)
            wave = (5*x*incident[0] + path - base + distance(hit, center) - radius)/VACUUM_MM
            weighted = wave*weight/len(angles)
            energy += weighted*wave
            for j, mode in enumerate((1, 2*x, 2*y, D(3).sqrt()*(2*u-1))):
                coefficients[j] += weighted*mode
    # The four modes are orthonormal for uniform du dθ/(2π).
    rms = [(energy - sum(a*a for a in coefficients[:n])).sqrt() for n in (0, 1, 3, 4)]
    return coefficients + rms


def worst(a, b):
    return max(abs(x-y) for x, y in zip(a, b, strict=True))


class LaunchDisk(unittest.TestCase):
    def test_signed_modes_and_refinement(self):
        output = subprocess.check_output([
            "cargo", "run", "--offline", "--locked", "-q", "-p", "meridian-core",
            "--example", "launch_disk",
        ], cwd=ROOT, text=True)
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        final = []
        with localcontext() as ctx:
            ctx.prec = 60
            for slope, shift in CASES:
                low, mid, high = (reference(slope, shift, n) for n in (8, 16, 32))
                self.assertLess(worst(low, mid), D("1e-14"))
                self.assertLess(worst(mid, high), D("1e-24"))
                previous = None
                for panels, angles in RULES:
                    key = slope, shift, panels, angles
                    row = tuple(map(D, next(rows)))
                    self.assertTrue(all(v.is_finite() for v in row), key)
                    self.assertEqual(row[:4], key)
                    error = worst(row[4:], high)
                    # Two-point composite Gauss gives about 16x improvement per doubling.
                    self.assertLessEqual(error, D("4e-5") if previous is None else previous/8, key)
                    previous = error
                self.assertLessEqual(error, D("1e-8"), key)
                final.append(error)
        self.assertIsNone(next(rows, None))
        print(f"W19 checked {len(final)*len(RULES)} projections. "
              f"Worst final error {max(final):.3e} waves.")


if __name__ == "__main__":
    unittest.main()
