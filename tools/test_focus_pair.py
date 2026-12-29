"""I38. Replay and damage a fresh two-field export. Use no personal projects."""

import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

import focus_pair
from test_desktop_pair import REPOSITORY, copy_pair, mutate_json, rows, write_rows


class FocusedPair(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        work = tempfile.TemporaryDirectory()
        cls.addClassCleanup(work.cleanup)
        cls.export = Path(work.name) / "Weighted detector"
        subprocess.run(
            [
                "cargo",
                "test",
                "--offline",
                "--locked",
                "-p",
                "meridian-project",
                "--test",
                "study_export",
                "--",
                "--ignored",
                "--exact",
                "export_focused_pair",
            ],
            cwd=REPOSITORY,
            env=dict(os.environ, MERIDIAN_FOCUSED_PAIR=str(cls.export)),
            stdout=subprocess.DEVNULL,
            check=True,
        )

    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.folder = copy_pair(self.export, Path(work.name))
        self.current = self.folder / "current"
        self.marker = self.folder / "study.json"

    def test_replay_preserves_the_export(self):
        before = {f: f.read_bytes() for f in self.folder.rglob("*") if f.is_file()}
        ray, metric, distortion = focus_pair.verify_pair(self.folder)
        self.assertLessEqual(max(ray, metric), 1e-12)
        self.assertLessEqual(distortion, 1e-9)
        self.assertEqual(
            before, {f: f.read_bytes() for f in self.folder.rglob("*") if f.is_file()}
        )

    def test_fan_replay_requires_a_valid_diagram(self):
        mutate_json(
            self.marker,
            lambda data: data.update(format="meridian-study-2", diagram="ray_fan"),
        )
        focus_pair.verify_pair(self.folder)
        mutate_json(self.marker, lambda data: data.update(diagram="unknown"))
        with self.assertRaisesRegex(ValueError, "diagram"):
            focus_pair.verify_pair(self.folder)

    def test_unselected_field_and_line_cannot_keep_a_hit_from_the_saved_plane(self):
        path = self.current / "rays.csv"
        names, current = rows(path)
        _, saved = rows(self.folder / "reference/rays.csv")
        current[17]["sensor_y_m"] = saved[17]["sensor_y_m"]
        write_rows(path, names, current)
        with self.assertRaisesRegex(ValueError, "sensor_y_m"):
            focus_pair.verify_pair(self.folder)

    def test_rejects_a_fan_sign_change_only_in_csv(self):
        path = self.current / "rays.csv"
        names, data = rows(path)
        sample = data[-1]
        sample["fan_y_m"] = str(-float(sample["fan_y_m"]))
        write_rows(path, names, data)
        with self.assertRaisesRegex(ValueError, "fan_y_m"):
            focus_pair.verify_pair(self.folder)

    def test_rejects_missing_or_extra_probes(self):
        path = self.current / "rays.csv"
        names, data = rows(path)
        for changed in (data[:-1], data + data[-1:]):
            write_rows(path, names, changed)
            with self.assertRaisesRegex(ValueError, "missing|Extra"):
                focus_pair.verify_pair(self.folder)

    def test_rejects_stale_centroid_distortion_even_if_table_and_summary_agree(self):
        path = self.folder / "metrics.csv"
        names, data = rows(path)
        old = data[0]["distortion_percent"]
        data[8]["distortion_percent"] = old
        write_rows(path, names, data)
        mutate_json(
            self.current / "summary.json",
            lambda model: model["fields"][0]["combined"].update(
                distortion_percent=float(old)
            ),
        )
        with self.assertRaisesRegex(ValueError, "centroid distortion"):
            focus_pair.verify_pair(self.folder)

    def test_one_corrupted_fan_only_in_the_summary(self):
        def flip(report):
            fan = report["fields"][0]["lines"][1]["fan_y_m"]
            fan[-1] = -fan[-1]

        mutate_json(self.current / "summary.json", flip)
        with self.assertRaisesRegex(ValueError, "fan 20"):
            focus_pair.verify_pair(self.folder)

    def test_rejects_an_internally_consistent_role_exchange(self):
        manifest = json.loads(self.marker.read_bytes())
        inputs = manifest["inputs"]
        inputs["reference"], inputs["current"] = inputs["current"], inputs["reference"]
        self.marker.write_text(json.dumps(manifest), encoding="utf-8")
        temp = self.folder / "swap"
        self.current.rename(temp)
        (self.folder / "reference").rename(self.current)
        temp.rename(self.folder / "reference")
        with self.assertRaisesRegex(ValueError, "reference gap"):
            focus_pair.verify_pair(self.folder)

    def test_rejects_wrong_reference_even_if_the_selected_color_is_right(self):
        def reference(project):
            project["imaging"]["reference_line"] = 2

        mutate_json(self.marker, lambda model: reference(model["inputs"]["current"]))
        mutate_json(self.current / "prescription.json", reference)
        with self.assertRaisesRegex(ValueError, "current project"):
            focus_pair.verify_pair(self.folder)

    def test_rejects_duplicate_manifest_selection_even_if_last_value_is_valid(self):
        original = self.marker.read_text(encoding="utf-8")
        self.marker.write_text('{"line": 0,' + original.lstrip()[1:], encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "duplicate key"):
            focus_pair.verify_pair(self.folder)

    def test_invalid_number_cannot_stand_in_for_a_zero_weight_chief(self):
        path = self.current / "rays.csv"
        names, data = rows(path)
        chief = data[512]
        self.assertEqual(chief["kind"], "chief")
        for value in ("NaN", "Infinity", "1e-999"):
            with self.subTest(value=value):
                chief["weight"] = value
                write_rows(path, names, data)
                with self.assertRaisesRegex(ValueError, "invalid weight"):
                    focus_pair.verify_pair(self.folder)

    def test_rejects_wrong_half_energy_radius_in_both_files(self):
        path = self.folder / "metrics.csv"
        names, data = rows(path)
        # The first line has its own center and a different half-energy radius.
        substitute = data[1]["ee50_m"]
        data[0]["ee50_m"] = substitute
        write_rows(path, names, data)
        mutate_json(
            self.folder / "reference/summary.json",
            lambda model: model["fields"][0]["combined"].update(
                ee50_m=float(substitute)
            ),
        )
        with self.assertRaisesRegex(ValueError, "ee50_m"):
            focus_pair.verify_pair(self.folder)

    def test_reference_line_cannot_replace_the_selected_color(self):
        mutate_json(self.marker, lambda model: model.update(line=0))
        with self.assertRaisesRegex(ValueError, "C selected"):
            focus_pair.verify_pair(self.folder)


if __name__ == "__main__":
    unittest.main()
