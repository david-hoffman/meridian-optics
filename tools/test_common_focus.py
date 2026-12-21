"""I24. Compare the common sensor fit to signed-angle skew-ray projections."""

import csv
from io import StringIO
import subprocess
import unittest

from common_focus_reference import partly_clipped, reference, vertex
from test_wavefront_plane import ROOT


class CommonFocus(unittest.TestCase):
    def test_all_fields_share_one_flat_plane(self):
        command = (
            "cargo run -q --release --offline --locked -p meridian-project "
            "--example common_focus"
        )
        raw = subprocess.check_output(command.split(), cwd=ROOT, text=True)
        rows = csv.DictReader(StringIO(raw), strict=True)
        self.assertEqual(
            rows.fieldnames,
            "design,rings,plane,gap_mm,axis_rms_um,weighted_rms_um,valid_flux".split(
                ","
            ),
        )
        for name in ("crown", "achromat", "clipped"):
            optima = []
            for n in (32,) if name == "clipped" else (16, 32, 64):
                case = (
                    partly_clipped()
                    if name == "clipped"
                    else reference(name, n, n // 2)
                )
                for plane in ("saved", "paraxial_d", "on_axis", "weighted"):
                    row = next(rows)
                    self.assertEqual(
                        (row["design"], row["rings"], row["plane"]),
                        (name, str(n), plane),
                    )
                    self.assertAlmostEqual(
                        float(row["valid_flux"]), case.get("valid_flux", 1), delta=1e-13
                    )
                    for key, tol in (
                        ("gap_mm", 1e-7),
                        ("weighted_rms_um", 1e-5),
                        ("axis_rms_um", 1e-5),
                    ):
                        self.assertAlmostEqual(
                            float(row[key]),
                            case[plane][key],
                            delta=tol,
                            msg=f"{name} {n} {plane} {key}",
                        )
                    if plane == "weighted":
                        optima.append(row)
                        for key in ("mean_gap", "pooled"):
                            self.assertGreater(
                                abs(float(row["gap_mm"]) - case[key]["gap_mm"]), 1e-3
                            )
            if len(optima) == 3:
                for key, bound in (
                    ("gap_mm", 6e-5),
                    ("weighted_rms_um", 0.001),
                    ("axis_rms_um", 0.0002),
                ):
                    a, b, c = (float(row[key]) for row in optima)
                    self.assertLess(abs(c - b), min(bound, 0.3 * abs(b - a)))
        self.assertIsNone(next(rows, None))

    def test_unavailable_plane(self):
        for planes in ((1.0, 1.0, 1.0), (0.5, 1.0, 2.0)):
            with self.assertRaises(ArithmeticError):
                vertex(0.1, *planes)
