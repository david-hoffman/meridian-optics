"""W31–W33. Compare two saved lenses with continuous diffraction integrals."""

import csv
from io import StringIO
import math
import subprocess
import unittest

from common_focus_reference import reference as geometric_reference
from dispersive_contrast_reference import continuous, cutoffs, sampled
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

    def reference(self, design, frequency, **options):
        fine = continuous(design, 12, 32, frequency=frequency, **options)
        for degree, order in ((8, 32), (12, 24)):
            other = continuous(design, degree, order, frequency=frequency, **options)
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

    def rows(self, option, prefix=""):
        command = (
            "cargo run -q --release --offline --locked -p meridian-project "
            f"--example dispersive_pupil -- {option}"
        )
        output = subprocess.check_output(command.split(), cwd=ROOT, text=True)
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), (prefix + HEADER).split(","))
        return rows

    def check_mixture(self, data):
        for f, d, c, mix in zip(*data, strict=True):
            self.assertLess(abs(mix - (f + 2 * d + c) / 4), 2e-12)

    def test_saved_detector(self):
        rows = self.rows("--cutoffs")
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
                    for entry, (ratio, _, _) in zip(
                        values[100.0][:3], sampled(design, lag), strict=True
                    ):
                        self.assertAlmostEqual(entry[0], ratio, delta=1e-6)
                for data in values.values():
                    self.check_mixture(data)
                blue, _, _, mix = values[187.5]
                self.assertLess(abs(mix[2] - blue[2] / 4), 2e-12)
        self.assertIsNone(next(rows, None))

    def test_common_focus(self):
        name = "achromat"
        geometry = geometric_reference(name)
        keys = ("gap_mm", "axis_rms_um", "weighted_rms_um")
        rows = self.rows("--focus", "plane," + ",".join(keys) + ",")
        for plane in ("saved", "weighted"):
            gap = geometry[plane]["gap_mm"]
            targets = self.reference(name, 100.0, gap_mm=gap)
            for _, dc in continuous(name, 12, 32, frequency=0, gap_mm=gap):
                self.assertAlmostEqual(dc, 1, delta=2e-12)
            for lag in (8, *LIMITS):
                data = []
                for label, target in zip(LABELS, targets, strict=True):
                    row = next(rows)
                    self.assertEqual(row[0], plane)
                    for key, value, tol in zip(
                        keys, row[1:4], (1e-7, 1e-5, 1e-5), strict=True
                    ):
                        self.assertAlmostEqual(
                            float(value), geometry[plane][key], delta=tol
                        )
                    data.append(
                        self.check_row(row[4:], name, lag, label, 100.0, target)
                    )
                self.check_mixture(data)
                # Same half-cell sampling, with independent irradiance, phase
                # and direct correlation. Separate this from rim discretization.
                direct = sampled(name, lag, gap_mm=gap)
                for actual, expected in zip(data[:3], direct, strict=True):
                    for a, b, tol in zip(
                        actual, expected, (1e-6, 1e-8, 1e-7), strict=True
                    ):
                        self.assertLess(abs(a - b), tol, (plane, lag, actual, expected))
        self.assertIsNone(next(rows, None))

    def test_phase_and_field_sampling_controls(self):
        name = "achromat"
        gaps = [
            geometric_reference(name, n, n // 2)["weighted"]["gap_mm"] for n in (32, 64)
        ]
        self.assertLess(abs(gaps[1] - gaps[0]), 1e-6)
        moved = self.reference(name, 100.0, gap_mm=gaps[0])
        fine = self.reference(name, 100.0, gap_mm=gaps[1])
        fixed = self.reference(name, 100.0, gap_mm=gaps[0], retain_saved_phase=True)
        self.assertLess(math.dist(fine[-1], moved[-1]), 2e-7)
        self.assertAlmostEqual(moved[-1][0], 0.000430409300, delta=1e-10)
        self.assertAlmostEqual(moved[-1][1], -0.013148089010, delta=1e-10)
        self.assertAlmostEqual(fixed[-1][1], 0.305055690327, delta=1e-10)
        f, d, c = (abs(t) for _, t in moved[:3])
        self.assertGreater((f + 2 * d + c) / 4, 0.024)
        self.assertGreater(self.reference(name, 125.0, gap_mm=gaps[0])[-1][1], 0.002)

    def test_invalid_focus_controls(self):
        for gap in (0, -1, math.nan, math.inf, "invalid"):
            with self.assertRaises(ValueError):
                continuous("achromat", 12, 32, gap_mm=gap)
        for args in ({}, {"gap_mm": 95.39}, {"gap_mm": 94, "frozen": True}):
            with self.assertRaises(ValueError):
                continuous("achromat", 12, 32, retain_saved_phase=True, **args)
        with self.assertRaises(ValueError):
            sampled("achromat", 8, gap_mm=1)


if __name__ == "__main__":
    unittest.main()
