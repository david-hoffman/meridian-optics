"""I26. Independently trace every field and color at each displayed detector plane."""

import json
from math import radians, tan
import unittest
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

import achromat_reference as optics
import comparison
from common_focus_reference import reference

# Fixed I03 prescriptions in mm, independent of the export and project readers.
RADII = {
    "crown": (102.674019, -102.674019),
    "achromat": (45.721293, -41.931312, -544.625022),
}
PLANES = ("saved", "paraxial_d", "on_axis", "weighted")


class ComparisonPlanes(unittest.TestCase):
    def test_exported_planes(self):
        start, end = comparison.TEMPLATE.read_text(encoding="utf-8").split("/*DATA*/")
        page = comparison.OUTPUT.read_text(encoding="utf-8")
        self.assertTrue(page.startswith(start) and page.endswith(end))
        data = json.loads(page[len(start) : -len(end)])
        self.assertIsInstance(data, dict)
        self.assertEqual(set(data.keys()), set(PLANES))
        for plane in PLANES:
            self.assertEqual(len(data[plane]), 2)
        for i, name in enumerate(RADII):
            self.check_lens(name, {plane: data[plane][i] for plane in PLANES})

    def um(self, actual, expected):
        # Displayed spot offsets are rounded to six decimals in micrometres.
        self.assertAlmostEqual(actual, expected, delta=1.01e-6)

    def check_metrics(self, actual, rays, gap, ideal):
        expected = optics.metrics(rays, optics.SENSOR_Z - gap, ideal)
        self.um(actual["center"][0], 0)
        self.um(actual["center"][1], 1000 * expected["centroid_y_mm"])
        self.um(actual["rms"], expected["rms_um"])
        self.um(actual["ee50"], expected["r50_um"])
        self.um(actual["ee80"], expected["r80_um"])
        for key in ("tangential", "sagittal"):
            self.um(actual[key], 1000 * expected[key + "_gap_mm"])
        if ideal:
            self.assertAlmostEqual(
                actual["distortion"], expected["centroid_distortion_pct"], delta=1e-9
            )
        else:
            self.assertIsNone(actual["distortion"])
        return expected["centroid_y_mm"]

    def check_lens(self, name, planes):
        focus = reference(name)
        lenses = [
            optics.surfaces(RADII[name], glass) for glass in optics.indices().values()
        ]
        efl = optics.paraxial(lenses[1])[0]
        color = optics.paraxial(lenses[0])[1] - optics.paraxial(lenses[2])[1]
        rear = lenses[1][-1][0]
        for plane, exported in planes.items():
            with self.subTest(lens=name, plane=plane):
                self.um(exported["gap"], 1000 * focus[plane]["gap_mm"])
                self.um(exported["color"], 1000 * color)
                self.um(exported["score"], focus[plane]["weighted_rms_um"])
                self.assertEqual(len(exported["fields"]), 4)

        for i, angle in enumerate((-3, 0, 3, 6)):
            theta = radians(angle)
            ideal = efl * tan(theta)
            area = [list(optics.sample(lens, theta, 32, 16)) for lens in lenses]
            fans = [
                [optics.trace(lens, 0, j / 2, theta) for j in range(-10, 11)]
                for lens in lenses
            ]
            for plane, exported in planes.items():
                field = exported["fields"][i]
                gap = focus[plane]["gap_mm"]
                detector = rear + gap
                # Translate coordinates so optics.metrics can use its fixed sensor.
                shift = optics.SENSOR_Z - detector
                lines = [
                    [((x, y, z + shift, u, v), w) for x, y, z, u, v in rays]
                    for rays, w in zip(area, (1, 2, 1), strict=True)
                ]
                with self.subTest(lens=name, plane=plane, field=angle):
                    combined = [pair for line in lines for pair in line]
                    cy = self.check_metrics(field["combined"], combined, gap, ideal)
                    self.assertEqual(len(field["lines"]), 3)
                    for j, line in enumerate(field["lines"]):
                        with self.subTest(line="FdC"[j]):
                            self.check_metrics(line, lines[j], gap, ideal)
                            # Spot offsets use the combined centroid. Signed fan
                            # departures use the same color's chief at this plane.
                            for point, ray in zip(line["points"], area[j], strict=True):
                                x, y = optics.intercept(ray, detector)
                                self.um(point[0], 1000 * x)
                                self.um(point[1], 1000 * (y - cy))
                            chief = optics.intercept(fans[j][10], detector)[1]
                            for value, ray in zip(line["fan"], fans[j], strict=True):
                                self.um(
                                    value,
                                    1000 * (optics.intercept(ray, detector)[1] - chief),
                                )


class PlaneBundles(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.folder = TemporaryDirectory()
        cls.addClassCleanup(cls.folder.cleanup)
        cls.path = Path(cls.folder.name)
        subprocess.run(
            [
                "cargo",
                "run",
                "--quiet",
                "--locked",
                "--offline",
                "-p",
                "meridian-project",
                "--example",
                "common_focus",
                "--",
                "--export-planes",
                cls.path,
            ],
            cwd=comparison.ROOT,
            check=True,
        )
        cls.expected = reference("crown")["weighted"]

    def test_correct_plane_and_wrong_criterion(self):
        def read(name):
            return comparison.read_lens(
                "crown", self.path / name, self.expected, saved=False
            )

        good = read("weighted-crown")
        self.assertAlmostEqual(good["gap"], self.expected["gap_mm"] * 1000, delta=1e-6)
        with self.assertRaisesRegex(ValueError, "detector plane"):
            read("on_axis-crown")
        with self.assertRaisesRegex(ValueError, "detector plane"):
            read("weighted-achromat")

    def test_mixed_trace_or_metric(self):
        for name, error in [
            ("summary.json", "Incompatible imaging report"),
            ("rays.csv", "Inconsistent"),
        ]:
            with self.subTest(name=name), TemporaryDirectory() as tmp:
                target = Path(tmp) / "trial"
                shutil.copytree(self.path / "weighted-crown", target)
                shutil.copyfile(self.path / "paraxial_d-crown" / name, target / name)
                with self.assertRaisesRegex(ValueError, error):
                    comparison.read_lens("crown", target, self.expected, saved=False)

    def test_area_and_fan_use_the_same_plane(self):
        # Keep a valid gap label and substitute an off-axis combined RMS,
        # or retain a fan departure but substitute the chief coordinate.
        for item in ("combined", "chief"):
            with self.subTest(item=item), TemporaryDirectory() as tmp:
                target = Path(tmp) / "trial"
                shutil.copytree(self.path / "weighted-crown", target)
                path = target / "summary.json"
                report = comparison.read_json(path)
                stale = comparison.read_json(
                    self.path / "on_axis-crown" / "summary.json"
                )
                current = report["fields"][3]
                other = stale["fields"][3]
                if item == "combined":
                    current["combined"]["current"]["rms_radius_m"] = other["combined"][
                        "current"
                    ]["rms_radius_m"]
                else:
                    current["lines"][0]["chief_m"] = other["lines"][0]["chief_m"]
                path.write_text(json.dumps(report), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "Inconsistent"):
                    comparison.read_lens("crown", target, self.expected, saved=False)

    def test_individual_field_cannot_claim_another_gap(self):
        with TemporaryDirectory() as tmp:
            target = Path(tmp) / "trial"
            shutil.copytree(self.path / "weighted-crown", target)
            path = target / "summary.json"
            report = comparison.read_json(path)
            report["fields"][2]["lines"][0]["metrics"]["current"]["gap_m"] += 1e-5
            path.write_text(json.dumps(report), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Mixed detector gaps"):
                comparison.read_lens("crown", target, self.expected, saved=False)


if __name__ == "__main__":
    unittest.main()
