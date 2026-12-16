"""Build the standalone imaging study from two complete, fixed-example CPU bundles."""
import argparse
import csv
import json
import math
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ("crown", "achromat")
TEMPLATE = ROOT / "tools/comparison.html"
OUTPUT = ROOT / "Comparison.html"
UM = 1_000_000
SAMPLES = 32 * 16


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read_lens(name, directory):
    """Only the original, fully transmitted fixtures have the labels used by this page."""
    project = read_json(ROOT / f"examples/{name}.json")
    require(read_json(directory / "prescription.json") == project, f"Mismatched {name} prescription")
    report = read_json(directory / "summary.json")
    require(report["backend"] == "cpu" and report["precision"] == "f64", "Expected CPU f64")
    require(report["format"] == "meridian-imaging-1" and report["project"] == project["name"]
            and report["reference_line"] == 1 and report["temperature_k"] == 293
            and report["air_index"] == 1 and abs(report["sensor_z_m"] - 0.10339) < 1e-12
            and abs(report["first_order"][1]["focal"]["efl_m"] - 0.1) < 1e-8,
            "Incompatible imaging report")
    fields = report["fields"]
    require([(f["angle_deg"], f["weight"]) for f in fields] == [(-3, 1), (0, 2), (3, 1), (6, 1)],
            "Expected the four reference fields")
    wavelengths = [(round(w["value"] * 1e9, 5), w["weight"]) for w in report["wavelengths_m"]]
    require(wavelengths == [(486.1327, 1), (587.5618, 2), (656.2725, 1)], "Expected F, d and C")
    require(project["units"]["length"] == "mm" and project["object"]["beam_diameter"] == 10
            and abs(sum(s["gap"] for s in project["surfaces"]) - 103.39) < 1e-9
            and project["analysis"] == {"sampling": "equal_area", "rings": 32, "azimuths": 16},
            "Unexpected geometry or pupil sampling")
    glasses = [s["medium"]["name"] for s in project["surfaces"] if s["medium"]["kind"] == "glass"]
    require(glasses == (["N-BK7"] if name == "crown" else ["N-BK7", "N-F2"]), "Unexpected glasses")
    with (directory / "rays.csv").open(encoding="utf-8", newline="") as file:
        rows = csv.DictReader(file)
        data = [read_field(i, field, rows) for i, field in enumerate(fields)]
        require(next(rows, None) is None, "Extra rays after final field")
    return {
        "fields": data, "gap": report["detector_gap_m"] * UM,
        "color": report["axial_color_m"] * UM, "score": report["rms_radius_m"] * UM,
    }


def read_field(field_id, field, rows):
    require(len(field["lines"]) == 3 and field["valid_flux"] == 1, "Incomplete spectrum or lost rays")
    origin = field["combined"]["current"]["centroid_m"]

    def metrics(source):
        # Display lengths are micrometres. Keep metrics from the Rust engine.
        current = source["current"]
        return {
            "center": [v * UM for v in current["centroid_m"]],
            "rms": current["rms_radius_m"] * UM,
            "ee50": source["ee50_m"] * UM, "ee80": source["ee80_m"] * UM,
            "tangential": source["tangential_gap_m"] * UM,
            "sagittal": source["sagittal_gap_m"] * UM,
            "distortion": source["distortion_percent"],
        }

    lines = []
    for line_id, line in enumerate(field["lines"]):
        label = f"field {field_id}, wavelength {line_id}"
        points, fan = [], []
        for ray_id in range(SAMPLES + 22):
            row = next(rows, None)
            kind = "area" if ray_id < SAMPLES else "chief" if ray_id == SAMPLES else "fan"
            require(row and row["status"] == "transmitted" and row["kind"] == kind
                    and (int(row["field"]), int(row["line"]), int(row["ray_id"])) ==
                    (field_id, line_id, ray_id), f"Unexpected {kind} ray {ray_id} at {label}")
            require(float(row["weight"]) == (1 / SAMPLES if kind == "area" else 0),
                    f"Unexpected ray weight at {label}")
            if kind == "area":
                # Display offsets only. Do not recompute spot statistics from rounded data.
                points.append([round((float(row[key]) - c) * UM, 6)
                               for key, c in zip(("sensor_x_m", "sensor_y_m"), origin)])
            elif kind == "fan":
                departure = float(row["fan_y_m"])
                require(abs(line["fan_y_m"][len(fan)] - departure) <= 1e-12
                        and abs(float(row["target_y_m"]) - (len(fan) - 10) * 0.0005) <= 1e-12,
                        f"Inconsistent fan at {label}")
                fan.append(departure * UM)
        item = metrics(line["metrics"])
        dx, dy = [v - c * UM for v, c in zip(item["center"], origin)]
        rms = math.sqrt(math.fsum((x-dx)**2 + (y-dy)**2 for x, y in points) / SAMPLES)
        require(abs(rms - item["rms"]) <= 1e-6, f"Inconsistent intercepts at {label}")
        lines.append(dict(item, points=points, fan=fan))
    return {"combined": metrics(field["combined"]), "lines": lines}


def data_for(bundles):
    if bundles:
        return [read_lens(name, path) for name, path in zip(EXAMPLES, bundles)]
    with tempfile.TemporaryDirectory() as temp:
        paths = [Path(temp) / name for name in EXAMPLES]
        for name, path in zip(EXAMPLES, paths):
            subprocess.run(["cargo", "run", "--quiet", "--locked", "-p", "meridian-cli", "--",
                            "analyze", f"examples/{name}.json", "--out", path], cwd=ROOT,
                           check=True, stdout=subprocess.DEVNULL)
        return data_for(paths)


def equivalent(a, b, tolerance=1.01e-6):
    """Allow a picometre of platform variation after display rounding."""
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(
            equivalent(v, b[k], 1e-9 if k == "distortion" else tolerance) for k, v in a.items()
        )
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(equivalent(x, y, tolerance) for x, y in zip(a, b))
    if isinstance(a, float) and type(b) in (float, int):
        return abs(a - b) <= tolerance
    return a == b


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundles", nargs="*", type=Path, help="Existing crown and achromat directories")
    parser.add_argument("--check", action="store_true", help="Compare the template and data numerically")
    args = parser.parse_args()
    if len(args.bundles) not in (0, 2):
        parser.error("supply both bundle directories or neither")
    data = data_for(args.bundles)
    encoded = json.dumps(data, allow_nan=False, separators=(",", ":"))
    start, end = TEMPLATE.read_text(encoding="utf-8").split("/*DATA*/")
    if args.check:
        page = OUTPUT.read_text(encoding="utf-8")
        if not (page.startswith(start) and page.endswith(end)
                and equivalent(data, json.loads(page[len(start):-len(end)]))):
            raise SystemExit("Stale Comparison.html. Run python3 tools/comparison.py")
        print("Comparison template and exported CPU data verified.")
    else:
        OUTPUT.write_text(start + encoded + end, encoding="utf-8")


if __name__ == "__main__":
    main()
