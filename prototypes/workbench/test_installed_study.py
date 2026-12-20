"""I19. Offline positive and mutation controls for the installed study audit."""
import csv
from decimal import Decimal as D
import json
import math
from pathlib import Path
import tempfile
import unittest

from verify_installed_study import _reference, verify_study


GAP = "48"


def project():
    example = Path(__file__).resolve().parents[2] / "examples/singlet.json"
    value = json.loads(example.read_bytes())
    value["schema"]["minor"] = 1
    value["object"]["kind"] = "infinite_fields"
    value["imaging"] = {"fields": [{"angle_deg": 0, "weight": 1}], "reference_line": 0}
    value["surfaces"][1]["gap"] = float(GAP)
    return value


def fixture(folder):
    source = project()
    role = folder / "current"
    role.mkdir(parents=True)
    rays = _reference(GAP)
    hits = [(float(ray[3]), float(ray[4])) for ray in rays if ray[0] == "area"]
    cx = math.fsum(x for x, _ in hits) / len(hits)
    cy = math.fsum(y for _, y in hits) / len(hits)
    rms = math.sqrt(math.fsum((x-cx)**2 + (y-cy)**2 for x, y in hits) / len(hits))

    with (role / "prescription.json").open("w", encoding="utf-8") as stream:
        json.dump(source, stream, separators=(",", ":"))
    ray_fields = ("field", "line", "kind", "ray_id", "weight", "target_x_m", "target_y_m",
                  "status", "failed_surface", "sensor_x_m", "sensor_y_m", "fan_y_m")
    with (role / "rays.csv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=ray_fields, lineterminator="\n")
        writer.writeheader()
        for ray_id, (kind, tx, ty, sx, sy) in enumerate(rays):
            writer.writerow({
                "field": 0, "line": 0, "kind": kind, "ray_id": ray_id,
                "weight": str(D(1) / 2048 if kind == "area" else D(0)),
                "target_x_m": str(tx), "target_y_m": str(ty), "status": "transmitted",
                "failed_surface": "", "sensor_x_m": str(sx), "sensor_y_m": str(sy),
                "fan_y_m": str(sy) if kind == "fan" else "",
            })

    metrics = {"transmitted": 2048, "current": {"rms_radius_m": rms}}
    summary = {
        "format": "meridian-imaging-1", "backend": "cpu", "precision": "f64",
        "sampling": source["analysis"], "reference_line": 0,
        "wavelengths_m": [{"value": 587.5618e-9, "weight": 1}],
        "project": source["name"], "detector_gap_m": 0.048, "sensor_z_m": 0.053,
        "rms_radius_m": rms,
        "fields": [{"angle_deg": 0, "weight": 1, "combined": metrics,
                    "lines": [{"metrics": metrics, "status_counts": {"transmitted": 2048}}]}],
    }
    (role / "summary.json").write_text(json.dumps(summary), encoding="utf-8")
    columns = ("role", "field", "angle_deg", "field_weight", "spectrum", "line",
               "wavelength_m", "line_weight", "detector_z_m", "status", "area_count",
               "transmitted_count", "unresolved_count", "rms_radius_m")
    with (folder / "metrics.csv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=columns, lineterminator="\n")
        writer.writeheader()
        for spectrum, line in (("all", ""), ("line", "0")):
            writer.writerow({"role": "current", "field": 0, "spectrum": spectrum, "line": line,
                             "angle_deg": 0, "field_weight": 1, "line_weight": 1 if line else "",
                             "wavelength_m": 587.5618e-9 if line else "",
                             "detector_z_m": 0.053, "status": "resolved", "area_count": 2048,
                             "transmitted_count": 2048, "unresolved_count": 0,
                             "rms_radius_m": rms})
    manifest = {
        "format": "meridian-study-1", "index_base": 0, "field": 0, "line": None,
        "current": "current/summary.json", "reference": None, "metrics": "metrics.csv",
        "inputs": {"current": source, "reference": None},
        "selection_scope": "display only, all fields and wavelengths exported",
        "distortion_percent": "centroid distortion in metrics.csv, reference chief in summary fields",
        "counts": "unweighted area samples, excluding chief and fan rays",
        "delta_y_m": "line centroid y minus combined centroid y in the same field and project",
    }
    (folder / "study.json").write_text(json.dumps(manifest), encoding="utf-8")
    return source


def edit_json(path, change):
    value = json.loads(path.read_bytes())
    change(value)
    path.write_text(json.dumps(value), encoding="utf-8")


def edit_csv(path, row_index, column, value):
    with path.open(encoding="utf-8", newline="") as stream:
        reader = csv.DictReader(stream)
        fields, rows = reader.fieldnames, list(reader)
    rows[row_index][column] = value
    with path.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


class InstalledStudy(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.folder = Path(self.temporary.name) / "Installed study"
        self.project = fixture(self.folder)

    def tearDown(self):
        self.temporary.cleanup()

    def test_positive_independent_coordinates_and_report(self):
        error = verify_study(self.folder, self.project, GAP)
        self.assertLessEqual(error, 1e-12)
        with (self.folder / "current/rays.csv").open(encoding="utf-8", newline="") as stream:
            rays = {int(row["ray_id"]): row for row in csv.DictReader(stream)}
        self.assertAlmostEqual(float(rays[2047]["sensor_x_m"]), 33.5044546862474523e-6, delta=1e-12)
        self.assertAlmostEqual(float(rays[2047]["sensor_y_m"]), -13.8779995309584958e-6, delta=1e-12)
        self.assertAlmostEqual(float(rays[2069]["sensor_y_m"]), 36.02536612509532e-6, delta=1e-12)
        with (self.folder / "current/summary.json").open(encoding="utf-8") as stream:
            summary = json.load(stream)
        self.assertAlmostEqual(summary["rms_radius_m"], 45.824611764670856436e-6, delta=1e-15)

    def test_rejects_manifest_and_input_mismatch(self):
        path = self.folder / "study.json"
        original = path.read_bytes()
        for change in (
                lambda m: m.update(field=1),
                lambda m: m.update(field=False),
                lambda m: m.pop("counts"),
                lambda m: m.update(extra="unsupported"),
                lambda m: m["inputs"]["current"].update(name="Stale project"),
                lambda m: m.update(current="reference/summary.json")):
            with self.subTest(change=change):
                path.write_bytes(original)
                edit_json(path, change)
                with self.assertRaises(ValueError):
                    verify_study(self.folder, self.project, GAP)

    def test_rejects_wrong_project_gap_and_stale_ray_coordinates(self):
        changed = json.loads(json.dumps(self.project))
        changed["surfaces"][1]["gap"] = 49.152542372881356
        (self.folder / "current/prescription.json").write_text(json.dumps(changed), encoding="utf-8")
        edit_json(self.folder / "study.json", lambda manifest: manifest["inputs"].update(current=changed))
        with self.assertRaises(ValueError):
            verify_study(self.folder, changed, GAP)
        with self.assertRaisesRegex(ValueError, "coordinate"):
            verify_study(self.folder, changed, "49.152542372881356")

    def test_rejects_duplicate_ray_id_and_wrong_weight(self):
        path = self.folder / "current/rays.csv"
        original = path.read_bytes()
        edit_csv(path, 1, "ray_id", "0")
        with self.assertRaises(ValueError):
            verify_study(self.folder, self.project, GAP)
        path.write_bytes(original)
        edit_csv(path, 1, "weight", "0.5")
        with self.assertRaises(ValueError):
            verify_study(self.folder, self.project, GAP)

    def test_rejects_mismatched_summary_and_metrics(self):
        summary = self.folder / "current/summary.json"
        original = summary.read_bytes()
        for change in (
                lambda value: value.update(detector_gap_m=0.049152542372881356),
                lambda value: value.update(rms_radius_m=0.0),
                lambda value: value.update(precision="f32"),
                lambda value: value["sampling"].update(rings=127),
                lambda value: value["fields"][0].update(angle_deg=False),
                lambda value: value["wavelengths_m"][0].update(value=486.13e-9)):
            with self.subTest(change=change):
                summary.write_bytes(original)
                edit_json(summary, change)
                with self.assertRaises(ValueError):
                    verify_study(self.folder, self.project, GAP)
        summary.write_bytes(original)

        metrics = self.folder / "metrics.csv"
        original = metrics.read_bytes()
        for column in ("rms_radius_m", "wavelength_m", "line_weight"):
            with self.subTest(column=column):
                metrics.write_bytes(original)
                edit_csv(metrics, 1, column, "0")
                with self.assertRaises(ValueError):
                    verify_study(self.folder, self.project, GAP)


if __name__ == "__main__":
    unittest.main()
