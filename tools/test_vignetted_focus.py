"""I25. Compare two independent continuous pupils and the sampled CPU job."""

import csv
from io import StringIO
from math import isfinite
import subprocess
import unittest

from test_wavefront_plane import ROOT
from vignetted_chords import BK7, case, check_cuts
from vignetted_focus import continuum, crossing


class VignettedFocus(unittest.TestCase):
    def test_boundary_and_spectral_throughput(self):
        with self.assertRaises(ArithmeticError):
            crossing(lambda x: 1 + x * x, -1, 1)
        with self.assertRaises(ArithmeticError):
            crossing(lambda x: float("nan"), 0, 1)
        # Horizontal chords use vector Snell refraction and the physical rim
        # plane. Polar sectors use signed angles and the actual sphere hits.
        coarse, fine = continuum(8, 12), continuum(12, 24)
        for order in (12, 24):
            fields, (flux, gap, rms, axis, *_) = case(order)
            for reference in [coarse, fine]:
                for key, target, tol in [
                    ("valid_flux", flux, 1e-12),
                    ("gap_mm", gap, 1e-9),
                    ("weighted_rms_um", rms, 1e-8),
                    ("axis_rms_um", axis, 1e-8),
                ]:
                    self.assertAlmostEqual(reference[key], target, delta=tol, msg=key)
                for angle, field in fields.items():
                    self.assertAlmostEqual(
                        reference["flux"][angle], field["flux"], delta=1e-12
                    )
                    for line, value in zip(
                        ("F", "d", "C"), field["lines"], strict=True
                    ):
                        self.assertAlmostEqual(
                            reference["lines"][angle][line], value, delta=1e-12
                        )
        clear = continuum(12, 24, 8.0)
        self.assertAlmostEqual(clear["valid_flux"], 1.0, delta=1e-13)
        self.assertAlmostEqual(clear["gap_mm"], 97.843943483, delta=1e-8)
        self.assertAlmostEqual(clear["weighted_rms_um"], 29.214904871, delta=1e-8)

    def test_radial_refinement_alone_keeps_an_angular_error(self):
        # Integrate up to the physical edge at each CPU azimuth. Increasing
        # radial order cannot remove the residual azimuthal quadrature bias.
        target = continuum()
        coarse = continuum(8, 16, fixed=True)
        fine = continuum(12, 16, fixed=True)
        dense = continuum(12, 128, fixed=True)
        for key, precision, floor in [
            ("valid_flux", 1e-12, 1e-5),
            ("gap_mm", 1e-9, 2e-6),
            ("weighted_rms_um", 1e-8, 2e-4),
        ]:
            self.assertAlmostEqual(coarse[key], fine[key], delta=precision)
            self.assertGreater(abs(fine[key] - target[key]), floor)
            self.assertLess(abs(dense[key] - target[key]), floor)

    def test_physical_rear_edge(self):
        # The reflected -6° field is diagnostic only. Across five fields
        # these probes check 18 clipped spans and 99 chords per span.
        spans = {
            angle: [check_cuts(angle, n) for n in BK7] for angle in (-6, -3, 0, 3, 6)
        }
        self.assertEqual(
            sum(
                clip for line in spans.values() for pair in line for _, _, clip in pair
            ),
            18,
        )
        for pair in spans[0]:
            cut = pair[1][0]
            # The last annulus centre at 64 rings misses the entire loss.
            self.assertLess(5 * (1 - 0.5 / 64) ** 0.5, cut)
            self.assertGreater(5 * (1 - 0.5 / 128) ** 0.5, cut)
            self.assertLess(cut, 5.0)

    def test_cpu_grid_bias(self):
        command = (
            "cargo run -q --release --locked --offline -p meridian-project "
            "--example common_focus -- --aperture"
        )
        raw = subprocess.check_output(command.split(), cwd=ROOT, text=True)
        rows = csv.DictReader(StringIO(raw), strict=True)
        self.assertEqual(
            rows.fieldnames,
            (
                "rings,azimuths,minus3_flux,axis_flux,plus3_flux,plus6_flux,"
                "valid_flux,gap_mm,weighted_rms_um,axis_rms_um"
            ).split(","),
        )
        target = continuum()
        # Limits are absolute. A midpoint ring can miss a thin obscuration
        # altogether. Clipping errors can change sign under refinement.
        for rings, angles, max_flux, max_gap, max_rms in [
            (32, 16, 0.0025, 0.0016, 0.015),
            (32, 128, 0.0025, 0.0016, 0.015),
            (64, 16, 0.0025, 0.0016, 0.015),
            (128, 16, 0.0012, 0.001, 0.010),
            (256, 16, 0.0006, 0.0005, 0.005),
            (64, 32, 0.0025, 0.0016, 0.015),
            (128, 64, 0.0012, 0.001, 0.010),
            (256, 128, 0.0006, 0.0005, 0.005),
            (512, 128, 0.0004, 0.0002, 0.004),
        ]:
            row = {key: float(x) for key, x in next(rows).items()}
            self.assertTrue(all(map(isfinite, row.values())))
            self.assertEqual((row["rings"], row["azimuths"]), (rings, angles))
            self.assertEqual(row["minus3_flux"], row["plus3_flux"])
            actual = (
                2 * row["plus3_flux"] + 2 * row["axis_flux"] + row["plus6_flux"]
            ) / 5
            self.assertAlmostEqual(row["valid_flux"], actual, delta=1e-13)
            expected_survivors = {32: 32, 64: 64, 128: 127, 256: 255, 512: 509}[rings]
            self.assertEqual(row["axis_flux"], expected_survivors / rings)
            if rings <= 64:
                self.assertGreater(row["axis_flux"] - target["flux"][0], 0.005)
            for key, tol in [
                ("valid_flux", max_flux),
                ("gap_mm", max_gap),
                ("weighted_rms_um", max_rms),
                ("axis_rms_um", max_rms),
            ]:
                self.assertAlmostEqual(
                    row[key], target[key], delta=tol, msg=f"{rings} × {angles} {key}"
                )
        self.assertIsNone(next(rows, None))
