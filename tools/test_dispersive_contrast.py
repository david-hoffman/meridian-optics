"""W31. Check both saved lenses against continuous scalar diffraction integrals."""

import csv
from io import StringIO
import math
import subprocess
import unittest

from dispersive_contrast_reference import coarse_power, continuous
from test_wavefront_plane import ROOT

HEADER = (
    "design,line,lag,pitch_um,frequency_per_mm,power_ratio,energy,"
    "center_per_um2,otf_re,otf_im,phase_alias_risk"
)
# Absolute bounds on unnormalized power fraction error, center density (µm⁻²)
# and real OTF. The staircase at the rim prevents monotone convergence.
LIMITS = {
    32: (0.006, 0.00018, 0.004),
    64: (0.0018, 0.000035, 0.002),
    128: (0.001, 0.000016, 0.0005),
    256: (0.00045, 0.000011, 0.00013),
}


class DispersiveContrast(unittest.TestCase):
    def test_saved_detector(self):
        command = (
            "cargo run -q --release --offline --locked -p meridian-project "
            "--example dispersive_pupil -- --contrast"
        )
        output = subprocess.check_output(command.split(), cwd=ROOT, text=True)
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        for design in ("crown", "achromat"):
            fine = continuous(design, 12, 32)
            for degree, order in ((8, 32), (12, 24)):
                for a, b in zip(fine, continuous(design, degree, order), strict=True):
                    self.assertLess(math.dist(a, b), 1e-10)
            frozen = continuous(design, 12, 32, frozen=True)
            if design == "crown":
                self.assertLess(fine[2][1], -0.01)
                self.assertGreater(frozen[2][1], 0.2)
                self.assertGreater(frozen[-1][1], 2 * fine[-1][1])
            else:
                self.assertGreater(frozen[-1][1] - fine[-1][1], 0.002)
            for lag in (8, *LIMITS):
                values = []
                for label, target in zip(("F", "d", "C", "mix"), fine, strict=True):
                    row = next(rows)
                    self.assertEqual(len(row), 11)
                    self.assertEqual(row[:3], [design, label, str(lag)])
                    pitch, freq, power, energy, center, re, im = map(float, row[3:-1])
                    self.assertAlmostEqual(pitch, 1.25, delta=1e-13)
                    self.assertAlmostEqual(freq, 100.0, delta=1e-11)
                    self.assertAlmostEqual(energy, 1.0, delta=2e-12)
                    self.assertLess(abs(im), 2e-12)
                    warning = design == "crown" and label in ("F", "mix") and lag == 8
                    self.assertEqual(row[-1], str(warning).lower(), row)
                    self.assertTrue(0.9 < power < 1.1, row)
                    self.assertTrue(0 <= center < 0.1 and abs(re) <= 1, row)
                    if lag in LIMITS:
                        errors = (
                            abs(power - 1),
                            abs(center - target[0]),
                            abs(re - target[1]),
                        )
                        for err, tol in zip(errors, LIMITS[lag], strict=True):
                            self.assertLess(err, tol, row)
                    values.append((power, center, re))
                if lag == 8:
                    for entry, ratio in zip(
                        values[:3], coarse_power(design), strict=True
                    ):
                        self.assertAlmostEqual(entry[0], ratio, delta=1e-6)
                for f, d, c, mix in zip(*values, strict=True):
                    self.assertAlmostEqual(mix, (f + 2 * d + c) / 4, delta=2e-12)
        self.assertIsNone(next(rows, None))


if __name__ == "__main__":
    unittest.main()
