"""I20, I22 and I38. Compare study rows against independent detector projections."""
from collections import defaultdict
import csv
from io import StringIO
import json
from math import fsum, hypot, isfinite, radians, sqrt, tan
from pathlib import Path

DISTORTION = 1e-9
FIELDS = ((-3, 1), (0, 2), (3, 1), (6, 1))
LINES = ((486.1327 * 1e-9, 1), (587.5618 * 1e-9, 2), (656.2725 * 1e-9, 1))
ROLES = (("reference", "crown", "Crown singlet · 100 mm", 0.005, 0.10339),
         ("current", "achromat", "Cemented achromat · 100 mm", 0.008, 0.10339))
COLORS = ("F", "d", "C")
HEADER = ("role,field,angle_deg,field_weight,spectrum,line,wavelength_m,line_weight,"
          "detector_z_m,status,area_count,transmitted_count,unresolved_count,valid_flux,"
          "unresolved_flux,centroid_x_m,centroid_y_m,delta_y_m,rms_radius_m,ee50_m,ee80_m,"
          "distortion_percent,tangential_gap_m,sagittal_gap_m")


def _require(condition, label):
    if not condition:
        raise ValueError(f"Invalid pair metrics for {label}")


def _number(value):
    _require(type(value) in (float, int) and isfinite(value), "finite number")
    return value


def _unique(pairs):
    obj = dict(pairs)
    _require(len(obj) == len(pairs), "duplicate summary key")
    return obj


def _real(text):
    value = _number(float(text))
    if value == 0 and text.lower().partition("e")[0].strip("-0."):
        raise ValueError("Underflowed number in pair metrics")
    return value


def _area(reference):
    groups = defaultdict(list)
    for row in csv.DictReader(StringIO(reference.decode("ascii")), strict=True):
        case = row["case"]
        if case not in ("crown", "achromat") or row["kind"] != "area":
            continue
        i, j = int(row["field"]), int(row["line"])
        points = groups[case, i, j]
        _require(row["status"] == "transmitted" and row["ray_id"] == str(len(points))
                 and float(row["weight"]) == 1/512, "reference area")
        x, y = (_real(row[key]) for key in ("sensor_x_m", "sensor_y_m"))
        points.append((x, y, LINES[j][1]))
    _require(len(groups) == 24 and all(len(g) == 512 for g in groups.values()), "area counts")
    return groups


def _spot(points):
    # Equal area within a line. Across lines use integer F,d,C multiplicities
    # and center all the hits jointly before computing any radius.
    total = sum(w for x, y, w in points)
    cx = fsum(w*x for x, y, w in points)/total
    cy = fsum(w*y for x, y, w in points)/total
    radii = sorted(hypot(x-cx, y-cy) for x, y, w in points for _ in range(w))
    rms = sqrt(fsum(r*r for r in radii)/total)
    return cx, cy, rms, radii[(total-1)//2], radii[(4*total-1)//5]


def check_projection(folder, groups, projected, *, roles, fields, spectrum, reference):
    """Check a fixed two-role recipe. Only the observed data come from the folder."""
    with (folder / "metrics.csv").open(encoding="ascii", newline="") as stream:
        reader = csv.DictReader(stream, strict=True)
        _require(reader.fieldnames == HEADER.split(","), "table header")
        rows = list(reader)
    count = len(roles) * len(fields) * (1 + len(spectrum))
    _require(len(rows) == count and all(None not in r and None not in r.values() for r in rows),
             "table dimensions")
    errors = []
    distortion_errors = []

    def length(quantity, actual, expected):
        error = abs(_number(actual) - expected)
        _require(error <= 1e-12, f"{label} {quantity}, discrepancy {error:g} m")
        errors.append(error)

    def distortion(source, actual, expected):
        name = f"{label} {source} distortion_percent"
        if expected is None:
            _require(actual is None, name)
            return
        error = abs(_number(actual) - expected)
        _require(error <= DISTORTION, f"{name}, discrepancy {error:g} percentage points")
        distortion_errors.append(error)

    for role, case, title, rear, detector in roles:
        label = role
        lens = projected[case]
        report = json.loads((folder / role / "summary.json").read_bytes(),
                            object_pairs_hook=_unique, parse_float=_real, parse_constant=_real)
        _require(report["format"] == "meridian-imaging-1" and report["project"] == title
                 and report["backend"] == "cpu" and report["precision"] == "f64"
                 and report["sensor"] == "detector" and _number(report["reference_line"]) == reference
                 and report["sampling"] == dict(sampling="equal_area", rings=32, azimuths=16)
                 and len(report["fields"]) == len(fields) and len(report["wavelengths_m"]) == 3, role)
        for wave, (value, weight) in zip(report["wavelengths_m"], spectrum):
            _require((_number(wave["value"]), _number(wave["weight"])) == (value, weight), role)
        length("sensor_z_m", report["sensor_z_m"], detector)
        length("rear_vertex_z_m", report["rear_vertex_z_m"], rear)
        length("detector_gap_m", report["detector_gap_m"], detector-rear)
        variance = []
        for i, (angle, weight) in enumerate(fields):
            label = f"{role} field {i}"
            field = report["fields"][i]
            trace = lens["fields"][i]
            _require((trace["angle_deg"], trace["weight"]) == (angle, weight), label)
            _require((_number(field["angle_deg"]), _number(field["weight"])) == (angle, weight)
                     and len(field["lines"]) == 3, label)
            ideal = lens["lines"][COLORS[reference]]["efl_mm"] * tan(radians(angle)) * 1e-3
            length("ideal_y_m", field["ideal_y_m"], ideal)
            distortion(f"{COLORS[reference]}-line chief", field["distortion_percent"], trace["distortion_pct"])
            lines = [groups[case, i, j] for j in range(3)]
            combined = _spot([p for line in lines for p in line])
            variance.append(weight*combined[2]**2)
            for j in (None, 0, 1, 2):
                label = f"{role} field {i} line {j}"
                row = rows.pop(0)
                def cell(name):
                    return _number(json.loads(row[name], parse_float=_real))

                _require(row["role"] == role and row["field"] == str(i)
                         and (cell("angle_deg"), cell("field_weight")) == (angle, weight), label)
                if j is None:
                    _require(row["spectrum"] == "all" and row["line"] == row["wavelength_m"]
                             == row["line_weight"] == row["delta_y_m"] == "", label)
                    stats, result, n, expected = field, field["combined"], 1536, combined
                    projection = trace["polychromatic"]
                else:
                    stats = field["lines"][j]
                    projection = trace["lines"][COLORS[j]]
                    _require(row["spectrum"] == "line" and row["line"] == str(j)
                             and (cell("wavelength_m"), cell("line_weight")) == spectrum[j]
                             and stats["status_counts"] == {"transmitted": 512}
                             and stats["chief_status"] == "transmitted"
                             and stats["failures_by_surface"] == {}, label)
                    chief_x, chief_y = stats["chief_m"]
                    length("chief x", chief_x, 0.0)
                    length("chief y", chief_y, projection["chief_y_mm"] * 1e-3)
                    _require(len(stats["fan_y_m"]) == 21, label)
                    fan = zip(stats["fan_y_m"], projection["fan_um"], strict=True)
                    for idx, (actual, target) in enumerate(fan):
                        length(f"fan {idx}", actual, target * 1e-6)
                    result, n, expected = stats["metrics"], 512, _spot(lines[j])
                    length("delta_y_m", cell("delta_y_m"), expected[1] - combined[1])
                _require(row["status"] == "resolved" and row["unresolved_count"] == "0"
                         and row["area_count"] == row["transmitted_count"] == str(n)
                         and result["transmitted"] == n, label)
                for key, target in (("valid_flux", 1), ("unresolved_flux", 0)):
                    _require(cell(key) == _number(stats[key]) == _number(report[key]) == target, label)
                length("detector_z_m", cell("detector_z_m"), detector)
                spot = result["current"]
                length("gap_m", spot["gap_m"], detector-rear)
                x, y = spot["centroid_m"]
                values = (x, y, spot["rms_radius_m"], result["ee50_m"], result["ee80_m"])
                keys = ("centroid_x_m", "centroid_y_m", "rms_radius_m", "ee50_m", "ee80_m")
                for key, value, target in zip(keys, values, expected):
                    length("metrics.csv " + key, cell(key), target)
                    length("summary.json " + key, value, target)
                # All focal gaps are measured from that design's rear vertex.
                for axis in ("tangential", "sagittal"):
                    key = axis + "_gap_m"
                    target = projection[axis + "_gap_mm"] * 1e-3
                    length("metrics.csv " + key, cell(key), target)
                    length("summary.json " + key, result[key], target)
                    _require(cell(key) == result[key], f"{label} inconsistent {key}")
                best = result["best"]
                length("best gap_m", best["gap_m"], projection["best_gap_mm"] * 1e-3)
                length("best rms_radius_m", best["rms_radius_m"], projection["best_rms_um"] * 1e-6)
                key = "distortion_percent"
                target = projection["centroid_distortion_pct"]
                measured = cell(key) if row[key] else None
                distortion("metrics.csv centroid", measured, target)
                distortion("summary.json centroid", result[key], target)
                _require(measured == result[key], f"{label} inconsistent {key}")
        label = role
        length("overall RMS", report["rms_radius_m"], sqrt(fsum(variance)/sum(w for a, w in fields)))
    return max(errors), max(distortion_errors)


def verify_metrics(folder: Path, reference: bytes, projected: dict) -> tuple[float, float]:
    """Return maximum absolute differences in metres and percentage points."""
    try:
        cases = {"crown": projected["singlet"], "achromat": projected["achromat"]}
        return check_projection(folder, _area(reference), cases, roles=ROLES,
                                fields=FIELDS, spectrum=LINES, reference=1)
    except (csv.Error, OSError, KeyError, IndexError, TypeError, ArithmeticError) as error:
        raise ValueError("Malformed pair metrics or reference") from error
