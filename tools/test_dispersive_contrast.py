"""W31–W32. Compare two saved lenses with continuous diffraction integrals."""

import csv
from io import StringIO
import math
import subprocess
import unittest

from dispersive_contrast_reference import coarse_power, continuous, cutoffs
from test_wavefront_plane import ROOT

HEADER = (
    "design,line,lag,pitch_um,frequency_per_mm,power_ratio,energy,"
    "center_per_um2,otf_re,otf_im,phase_alias_risk"
)
# Absolute bounds on unnormalized power fraction error, center density (µm⁻²)
# and signed OTF. The staircase at the rim prevents monotone convergence.
LIMITS = {
    32: (0.006, 0.00018, 0.004),
    64: (0.0018, 0.000035, 0.002),
    128: (0.001, 0.000016, 0.0005),
    256: (0.00045, 0.000011, 0.00013),
}
# Independent meridional ray and chord calculation. All frequencies in cycles/mm.
CUTOFFS = {
    "crown": (206.280378190, 170.620910924, 152.737265867),
    "achromat": (206.162975527, 170.579443780, 152.719110353),
}
FREQUENCIES = (100.0, 162.5, 187.5, 212.5)
LABELS = ("F", "d", "C", "mix")


class DispersiveContrast(unittest.TestCase):
    def test_support(self):
        for design, expected in CUTOFFS.items():
            dc = continuous(design, 12, 32, frequency=0.0)
            for _, value in dc:
                self.assertAlmostEqual(value, 1.0, delta=2e-12)
            limits = cutoffs(design)
            self.assertEqual(len(limits), len(expected))
            for i, cutoff in enumerate(limits):
                self.assertAlmostEqual(cutoff, expected[i], delta=1e-8)
                inside = continuous(design, 12, 32, frequency=0.999 * cutoff)
                outside = continuous(design, 12, 32, frequency=1.001 * cutoff)
                self.assertGreater(inside[i][1], 3e-5)
                self.assertEqual(outside[i][1], 0.0)

    def reference(self, design, frequency):
        fine = continuous(design, 12, 32, frequency=frequency)
        for degree, order in ((8, 32), (12, 24)):
            other = continuous(design, degree, order, frequency=frequency)
            for a, b in zip(fine, other, strict=True):
                self.assertLess(math.dist(a, b), 1e-10)
        return fine

    def check_row(self, row, design, lag, label, frequency, target):
        self.assertEqual(len(row), 11)
        self.assertEqual(row[:3], [design, label, str(lag)])
        pitch, freq, power, energy, center, re, im = map(float, row[3:-1])
        self.assertAlmostEqual(pitch, 1.25, delta=1e-13)
        self.assertAlmostEqual(freq, frequency, delta=1e-11)
        self.assertAlmostEqual(energy, 1.0, delta=2e-12)
        self.assertLess(abs(im), 2e-12)
        warning = design == "crown" and label in ("F", "mix") and lag == 8
        self.assertEqual(row[-1], str(warning).lower(), row)
        self.assertTrue(0.9 < power < 1.1, row)
        self.assertTrue(0 <= center < 0.1 and abs(re) <= 1, row)
        transfer = complex(re, im)
        if lag in LIMITS:
            errors = (
                abs(power - 1),
                abs(center - target[0]),
                abs(transfer - target[1]),
            )
            for err, tol in zip(errors, LIMITS[lag], strict=True):
                self.assertLess(err, tol, row)
        cutoff = dict(zip(LABELS[:3], CUTOFFS[design], strict=True))
        if frequency >= cutoff.get(label, max(cutoff.values())):
            self.assertEqual(target[1], 0.0)
            self.assertLess(abs(transfer), 2e-12, row)
        elif lag == 256:
            self.assertGreater(re * target[1], 0, row)
        if design == "crown" and label == "F" and frequency in (162.5, 187.5):
            self.assertLess(target[1], 0)
            if lag == 8:
                self.assertGreater(re, 0, row)
        return power, center, transfer

    def test_saved_detector(self):
        command = (
            "cargo run -q --release --offline --locked -p meridian-project "
            "--example dispersive_pupil -- --cutoffs"
        )
        output = subprocess.check_output(command.split(), cwd=ROOT, text=True)
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        for design in CUTOFFS:
            targets = {f: self.reference(design, f) for f in FREQUENCIES}
            fine = targets[100.0]
            frozen = continuous(design, 12, 32, frozen=True)
            if design == "crown":
                self.assertLess(fine[2][1], -0.01)
                self.assertGreater(frozen[2][1], 0.2)
                self.assertGreater(frozen[-1][1], 2 * fine[-1][1])
            else:
                self.assertGreater(frozen[-1][1] - fine[-1][1], 0.002)
            for lag in (8, *LIMITS):
                values = {f: [] for f in FREQUENCIES}
                for i, label in enumerate(LABELS):
                    for freq in FREQUENCIES:
                        entry = self.check_row(
                            next(rows), design, lag, label, freq, targets[freq][i]
                        )
                        values[freq].append(entry)
                if lag == 8:
                    for entry, ratio in zip(
                        values[100.0][:3], coarse_power(design), strict=True
                    ):
                        self.assertAlmostEqual(entry[0], ratio, delta=1e-6)
                for data in values.values():
                    for f, d, c, mix in zip(*data, strict=True):
                        self.assertLess(abs(mix - (f + 2 * d + c) / 4), 2e-12)
                blue, _, _, mix = values[187.5]
                self.assertLess(abs(mix[2] - blue[2] / 4), 2e-12)
        self.assertIsNone(next(rows, None))


if __name__ == "__main__":
    unittest.main()
