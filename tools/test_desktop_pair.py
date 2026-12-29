"""I20. Negative controls for the desktop pair export."""
import csv
import json
import math
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from desktop_pair import verify_pair


REPOSITORY = Path(__file__).resolve().parents[1]


def copy_pair(source, parent):
    target = parent / "study export"
    shutil.copytree(source, target)
    return target


def rows(path):
    with path.open(encoding="utf-8", newline="") as stream:
        reader = csv.DictReader(stream)
        return reader.fieldnames, list(reader)


def write_rows(path, fields, values):
    with path.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(values)


def mutate_json(path, change):
    value = json.loads(path.read_bytes())
    change(value)
    path.write_text(json.dumps(value), encoding="utf-8")


def offset_reference_d_centroid(report):
    centroid = report["fields"][3]["lines"][1]["metrics"]["current"]["centroid_m"]
    centroid[1] += 1e-6


def flat_rms(ray_path, field):
    with ray_path.open(encoding="utf-8", newline="") as stream:
        points = [(float(row["sensor_x_m"]), float(row["sensor_y_m"]))
                  for row in csv.DictReader(stream)
                  if row["kind"] == "area" and row["field"] == str(field)]
    cx = math.fsum(x for x, _ in points) / len(points)
    cy = math.fsum(y for _, y in points) / len(points)
    return math.sqrt(math.fsum((x-cx)**2 + (y-cy)**2 for x, y in points) / len(points))


class DesktopPair(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temporary = tempfile.TemporaryDirectory(prefix="meridian-i20-pair-")
        cls.addClassCleanup(cls.temporary.cleanup)
        cls.export = Path(cls.temporary.name) / "desktop pair"
        env = dict(os.environ, MERIDIAN_DESKTOP_PAIR=str(cls.export))
        subprocess.run([
            "cargo", "test", "--offline", "--locked", "-p", "meridian-project",
            "--test", "study_export", "--", "--ignored", "--exact", "export_desktop_pair",
        ], cwd=REPOSITORY, env=env, stdout=subprocess.DEVNULL, check=True)

    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.folder = copy_pair(self.export, Path(self.temporary.name))

    def test_exported_pair_is_valid_and_uses_exact_outputs(self):
        self.assertIsNone(verify_pair(self.folder))

    def test_replay_requires_a_diagram_only_for_version_two(self):
        marker = self.folder / "study.json"
        mutate_json(marker, lambda data: data.update(diagram="ray_fan"))
        with self.assertRaisesRegex(ValueError, "diagram"):
            verify_pair(self.folder)
        mutate_json(marker, lambda data: data.update(format="meridian-study-2"))
        verify_pair(self.folder)
        mutate_json(marker, lambda data: data.pop("diagram"))
        with self.assertRaisesRegex(ValueError, "diagram"):
            verify_pair(self.folder)

    def test_rejects_duplicate_ray_id_in_unselected_d_line(self):
        path = self.folder / "current/rays.csv"
        fields, data = rows(path)
        selected = [row for row in data if (row["field"], row["line"], row["ray_id"])
                    == ("3", "1", "284")]
        self.assertEqual(len(selected), 1)
        selected[0]["ray_id"] = "283"
        write_rows(path, fields, data)
        with self.assertRaisesRegex(ValueError, "ray_id"):
            verify_pair(self.folder)

    def test_rejects_changed_sensor_coordinate_on_unselected_d_line(self):
        path = self.folder / "current/rays.csv"
        fields, data = rows(path)
        selected = [row for row in data if (row["field"], row["line"], row["ray_id"])
                    == ("3", "1", "284")]
        self.assertEqual(len(selected), 1)
        selected[0]["sensor_y_m"] = str(float(selected[0]["sensor_y_m"]) + 1e-6)
        write_rows(path, fields, data)
        with self.assertRaisesRegex(ValueError, "sensor_y_m"):
            verify_pair(self.folder)

    def test_rejects_flat_weight_rms_in_unselected_reference_metric(self):
        path = self.folder / "metrics.csv"
        fields, data = rows(path)
        row = next(item for item in data if (item["role"], item["field"], item["spectrum"], item["line"])
                   == ("reference", "1", "all", ""))
        actual = float(row["rms_radius_m"])
        row["rms_radius_m"] = str(flat_rms(self.folder / "reference/rays.csv", 1))
        self.assertAlmostEqual(actual, 20.8555763020e-6, delta=1e-12)
        self.assertAlmostEqual(float(row["rms_radius_m"]), 24.0027134665e-6, delta=1e-12)
        write_rows(path, fields, data)
        with self.assertRaisesRegex(ValueError, "metrics.csv rms_radius_m"):
            verify_pair(self.folder)

    def test_rejects_changed_quantiles_and_signed_shift_on_an_unselected_line(self):
        path = self.folder / "metrics.csv"
        for column in ("ee50_m", "ee80_m", "delta_y_m"):
            with self.subTest(column=column):
                fields, data = rows(self.export / "metrics.csv")
                row = next(item for item in data if (item["role"], item["field"], item["line"])
                           == ("current", "2", "2"))
                row[column] = str(float(row[column]) + 1e-6)
                write_rows(path, fields, data)
                with self.assertRaisesRegex(ValueError, column):
                    verify_pair(self.folder)

    def change_result(self, index, line, change):
        """Apply the same mistake to a single table row and its JSON counterpart."""
        path = self.folder / "current/summary.json"
        report = json.loads((self.export / "current/summary.json").read_bytes())
        field = report["fields"][index]
        result = field["combined"] if line is None else field["lines"][line]["metrics"]
        fields, data = rows(self.export / "metrics.csv")
        selected = ("current", str(index), "" if line is None else str(line))
        row = next(r for r in data if (r["role"], r["field"], r["line"]) == selected)
        replacements = change(field, result)
        result.update(replacements)
        row.update(replacements)
        write_rows(self.folder / "metrics.csv", fields, data)
        path.write_text(json.dumps(report), encoding="utf-8")

    def test_rejects_coherent_focus_axis_swap(self):
        def swap(field, result):
            return dict(tangential_gap_m=result["sagittal_gap_m"],
                        sagittal_gap_m=result["tangential_gap_m"])

        for line in (None, 1):
            with self.subTest(line=line):
                self.change_result(3, line, swap)
                with self.assertRaisesRegex(ValueError, "tangential_gap_m"):
                    verify_pair(self.folder)

    def test_rejects_chief_distortion_in_both_centroid_reports(self):
        for index, line in ((2, None), (3, 1)):
            with self.subTest(index=index, line=line):
                self.change_result(index, line, lambda f, r: dict(distortion_percent=f["distortion_percent"]))
                with self.assertRaisesRegex(ValueError, "centroid distortion_percent"):
                    verify_pair(self.folder)

    def test_rejects_centroid_in_place_of_chief_distortion(self):
        def substitute(report):
            field = report["fields"][0]
            field["distortion_percent"] = field["combined"]["distortion_percent"]

        mutate_json(self.folder / "current/summary.json", substitute)
        with self.assertRaisesRegex(ValueError, "chief distortion_percent"):
            verify_pair(self.folder)

    def test_rejects_zero_in_place_of_absent_distortion(self):
        self.change_result(1, None, lambda f, r: dict(distortion_percent=0.0))
        with self.assertRaisesRegex(ValueError, "distortion_percent"):
            verify_pair(self.folder)

    def test_rejects_wrong_ideal_height_and_best_focus_in_an_unselected_field(self):
        path = self.folder / "current/summary.json"
        original = path.read_bytes()
        for name in ("ideal_y_m", "best gap_m", "best rms_radius_m"):
            with self.subTest(name=name):
                report = json.loads(original)
                field = report["fields"][2]
                if name == "ideal_y_m":
                    field["ideal_y_m"] *= -1
                elif name == "best gap_m":
                    field["combined"]["best"]["gap_m"] += 1e-3
                else:
                    field["lines"][2]["metrics"]["best"]["rms_radius_m"] += 1e-6
                path.write_text(json.dumps(report), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, name):
                    verify_pair(self.folder)

    def test_rejects_summary_centroid_offset_and_combined_metric_mismatch(self):
        path = self.folder / "reference/summary.json"
        original = path.read_bytes()
        mutate_json(path, offset_reference_d_centroid)
        with self.assertRaisesRegex(ValueError, "summary.json centroid_y_m"):
            verify_pair(self.folder)

        path.write_bytes(original)
        mutate_json(path, lambda report: report["fields"][3]["combined"]["current"].update(rms_radius_m=0.0))
        with self.assertRaisesRegex(ValueError, "summary.json rms_radius_m"):
            verify_pair(self.folder)

    def test_rejects_missing_and_corrupt_manifest(self):
        manifest = self.folder / "study.json"
        original = manifest.read_bytes()
        manifest.unlink()
        with self.assertRaises(ValueError):
            verify_pair(self.folder)
        manifest.write_text("{broken", encoding="utf-8")
        with self.assertRaises(ValueError):
            verify_pair(self.folder)
        manifest.write_bytes(original)
        mutate_json(manifest, lambda value: value["inputs"].update(reference=None))
        with self.assertRaises(ValueError):
            verify_pair(self.folder)


if __name__ == "__main__":
    unittest.main()
