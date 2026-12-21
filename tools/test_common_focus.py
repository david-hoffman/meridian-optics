"""I24. Compare the common sensor fit to signed-angle skew-ray projections."""

import csv
from io import StringIO
import json
from math import fsum, radians, sqrt, tan
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from achromat_reference import (
    SENSOR_Z,
    design,
    indices,
    intercept,
    paraxial,
    sample,
    surfaces,
    trace,
)
from common_focus_reference import partly_clipped, reference, variance, vertex
from test_wavefront_plane import ROOT


def mixed_achromat(fields):
    """Trace the 2, 1, 3 spectrum on the original 32 × 16 grid."""
    glass = indices()
    radii = design(glass)
    lenses = {key: surfaces(radii, g) for key, g in glass.items()}
    colors = {"F": 2, "d": 1, "C": 3}
    rays = {
        angle: [
            (ray, colors[key])
            for key, lens in lenses.items()
            for ray in sample(lens, radians(angle), 32, 16)
        ]
        for angle in fields
    }
    return lenses, colors, rays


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

    def test_file_focus_without_an_axial_field(self):
        # I29. Recompute the doublet and the two skew bundles independently.
        fields = {-3: 1, 6: 3}
        lenses, colors, rays = mixed_achromat(fields)
        for bundle in rays.values():
            self.assertEqual(len(bundle), 1536)

        def score(z):
            parts = (w * variance(rays[a], z) for a, w in fields.items())
            return fsum(parts) / sum(fields.values())

        # I32. These are also the native worker fixtures. The field RMS alone
        # cannot establish either the direction or the paraxial reference.
        for angle, y_mm in [(-3, -5.235142511198), (6, 10.496334378688)]:
            bundle = rays[angle]
            sy = fsum(w * intercept(ray, SENSOR_Z)[1] for ray, w in bundle)
            self.assertAlmostEqual(sy / fsum(w for _, w in bundle), y_mm, delta=1e-9)
        ideal = paraxial(lenses["F"])[0] * tan(radians(6))
        self.assertAlmostEqual(ideal, 10.516395345, delta=1e-9)
        self.assertAlmostEqual(1000 * sqrt(score(SENSOR_Z)), 50.35654914117, delta=1e-8)
        equal = fsum(variance(bundle, SENSOR_Z) for bundle in rays.values()) / 2
        self.assertAlmostEqual(1000 * sqrt(equal), 41.96035687517, delta=1e-8)

        rear = lenses["F"][-1][0]
        gaps = {
            "rms": vertex(SENSOR_Z - rear, *(score(SENSOR_Z + k) for k in (-1, 0, 1))),
            "paraxial": paraxial(lenses["F"])[1],
        }
        source = json.loads(
            (ROOT / "examples/achromat.json").read_text(encoding="utf-8")
        )
        source["imaging"]["reference_line"] = 0
        source["imaging"]["fields"] = [
            dict(angle_deg=a, weight=w) for a, w in fields.items()
        ]
        for line, w in zip(source["wavelengths"], colors.values(), strict=True):
            line["weight"] = w
        with TemporaryDirectory() as folder:
            path = Path(folder) / "two-fields.json"
            path.write_text(json.dumps(source), encoding="utf-8")
            for criterion, gap in gaps.items():
                cmd = (
                    "cargo run -q --release --offline --locked -p meridian-cli -- focus"
                )
                text = subprocess.check_output(
                    [*cmd.split(), path, "--criterion", criterion], cwd=ROOT, text=True
                )
                proposed = next(
                    s for s in text.splitlines() if s.startswith("Proposed")
                )
                self.assertAlmostEqual(float(proposed.split()[3]), gap, delta=1e-9)
                self.assertAlmostEqual(
                    float(proposed.split()[-2]),
                    1000 * sqrt(score(rear + gap)),
                    delta=1e-8,
                )
                for a, weight in fields.items():
                    start = f"Field {a:+}° · weight {weight} ·"
                    row = next(s for s in text.splitlines() if s.startswith(start))
                    for column, z in [(-5, SENSOR_Z), (-2, rear + gap)]:
                        self.assertAlmostEqual(
                            float(row.split()[column]),
                            1000 * sqrt(variance(rays[a], z)),
                            delta=1e-8,
                        )
            self.assertEqual(list(Path(folder).iterdir()), [path])

    def test_spectral_reference_and_weight_edits(self):
        # I33. Keep the stock four fields. Independently project all 6144
        # rays to the same plane with different spectral contributions.
        fields = {-3: 1, 0: 2, 3: 1, 6: 1}
        lenses, _, rays = mixed_achromat(fields)
        variance_sum = fsum(w * variance(rays[a], SENSOR_Z) for a, w in fields.items())
        rms = 1000 * sqrt(variance_sum / sum(fields.values()))
        self.assertAlmostEqual(rms, 27.328197059995, delta=1e-8)
        sy = fsum(w * intercept(ray, SENSOR_Z)[1] for ray, w in rays[6])
        centroid = sy / fsum(w for _, w in rays[6])
        for ref, expected, reference_chief in [
            ("F", -0.190758956146, -0.061792215436),
            ("d", -0.134048912005, -0.012498911899),
        ]:
            ideal = paraxial(lenses[ref])[0] * tan(radians(6))
            self.assertAlmostEqual(100 * (centroid / ideal - 1), expected, delta=1e-9)
            chief = intercept(trace(lenses[ref], 0, 0, radians(6)), SENSOR_Z)[1]
            self.assertAlmostEqual(
                100 * (chief / ideal - 1), reference_chief, delta=1e-9
            )
        color = paraxial(lenses["F"])[1] - paraxial(lenses["C"])[1]
        self.assertAlmostEqual(color, -2.05779532324e-8, delta=1e-12)

    def test_unavailable_plane(self):
        for planes in ((1.0, 1.0, 1.0), (0.5, 1.0, 2.0)):
            with self.assertRaises(ArithmeticError):
                vertex(0.1, *planes)
