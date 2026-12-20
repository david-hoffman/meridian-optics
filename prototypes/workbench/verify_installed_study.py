"""I19. Independently replay the installed, on-axis d-line singlet study."""

import csv
from decimal import Decimal as D, localcontext
import json
from math import fsum, isclose, sqrt
from pathlib import Path


def _require(ok, message):
    if not ok:
        raise ValueError(message)


def _record(path):
    def unique(pairs):
        obj = dict(pairs)
        _require(len(obj) == len(pairs), f"Duplicate key in {path.name}")
        # Inputs have no Boolean fields. Python compares False == 0 and True == 1.
        if path.name != "summary.json":
            _require(not any(isinstance(v, bool) for v in obj.values()),
                     f"Unexpected Boolean in {path.name}")
        return obj

    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def _sensor(h, gap):
    """Signed meridional height in mm, with the front vertex at z=0."""
    x, z, a, b, n = h, D(-1), D(0), D(1), D(1)
    for vertex, radius, after in [(0, 50, D("1.5")), (5, -50, D(1))]:
        center = vertex + radius
        # Intersect the vertex hemisphere of the sphere along direction (a,b).
        aa, bb = a*a + b*b, a*x + b*(z-center)
        cc = x*x + (z-center)**2 - radius**2
        root = (bb*bb - aa*cc).sqrt()
        t = (-bb - root if radius > 0 else -bb + root) / aa
        x, z = x + a*t, z + b*t
        _require(t > 0 and abs(x) <= 10, "Reference ray missed the singlet")
        # Conserve tangential optical momentum along (-nz,nx).
        nx, nz = x/radius, (z-center)/radius
        q = n*(b*nx - a*nz)/after
        c = (1 - q*q).sqrt()
        a, b, n = -nx*c - nz*q, -nz*c + nx*q, after
    return x + (5 + gap - z)*a/b


def _reference(gap_mm):
    """Ordered (kind, target x,y, sensor x,y) in metres."""
    with localcontext() as ctx:
        ctx.prec = 80
        gap = D(gap_mm)
        # cos(j*pi/8) by half-angle identities. sin(j*pi/8) is cos[(j-4)*pi/8].
        q = D(2).sqrt()
        a, b, c = (2+q).sqrt()/2, q/2, (2-q).sqrt()/2
        cos = (1, a, b, c, 0, -c, -b, -a, -1, -a, -b, -c, 0, c, b, a)
        rays = []
        for k in range(128):
            h = 5 * (D(2*k+1)/256).sqrt()  # midpoints in squared radius
            m = _sensor(h, gap)
            for j, x in enumerate(cos):
                y = cos[j-4]
                rays.append(("area", h*x/1000, h*y/1000, m*x/1000, m*y/1000))
        rays.append(("chief", D(0), D(0), D(0), D(0)))
        for j in range(-10, 11):
            h = D(j)/2
            rays.append(("fan", D(0), h/1000, D(0), _sensor(h, gap)/1000))
        return rays


def _rows(path, count):
    with path.open(encoding="utf-8", newline="") as stream:
        reader = csv.DictReader(stream, strict=True)
        header = reader.fieldnames or []
        rows = list(reader)
    _require(len(header) == len(set(header)) and len(rows) == count
             and all(None not in row and None not in row.values() for row in rows),
             f"Malformed or incomplete {path.name}")
    return rows


def _check_rays(path, gap_mm):
    rows = _rows(path, 2070)
    hits, maximum = [], D(0)
    reference = _reference(gap_mm)
    columns = ("target_x_m", "target_y_m", "sensor_x_m", "sensor_y_m")
    for i, (row, (kind, *expected)) in enumerate(zip(rows, reference)):
        _require(row["field"] == row["line"] == "0" and row["ray_id"] == str(i)
                 and row["kind"] == kind and row["status"] == "transmitted"
                 and row["failed_surface"] == ""
                 and D(row["weight"]) == (D(1)/2048 if kind == "area" else 0),
                 f"Wrong identity, status or weight for ray {i}")
        actual = [D(row[key]) for key in columns]
        if kind == "fan":
            # The chief hits the origin, so the fan offset equals sensor y.
            expected.append(expected[-1])
            actual.append(D(row["fan_y_m"]))
        else:
            _require(row["fan_y_m"] == "", f"Unexpected fan offset for ray {i}")
        for value, target in zip(actual, expected):
            _require(value.is_finite() and abs(value-target) <= D("1e-12"),
                     f"Wrong coordinate for ray {i}")
            maximum = max(maximum, abs(value-target))
        if kind == "area":
            hits.append((float(actual[2]), float(actual[3])))

    # Independently reduce the measured area coordinates about their own centroid.
    cx, cy = (fsum(axis)/2048 for axis in zip(*hits))
    rms = sqrt(fsum((x-cx)**2 + (y-cy)**2 for x, y in hits)/2048)
    # The reference centroid is zero by symmetry. Use one azimuth per ring.
    ideal = sqrt(fsum(float(ray[3])**2 for ray in reference[:2048:16])/128)
    _require(abs(rms-ideal) <= 1e-15, "Area RMS disagrees with the independent trace")
    return rms, float(maximum)


def _check_results(folder, project, gap_mm, rms):
    report = _record(folder / "current" / "summary.json")
    gap = float(gap_mm)/1000
    sensor = 0.005 + gap
    field, = report["fields"]
    line, = field["lines"]
    wavelength, = report["wavelengths_m"]
    _require(type(field["angle_deg"]) in (int, float) and field["angle_deg"] == 0
             and type(field["weight"]) in (int, float) and field["weight"] == 1
             and type(wavelength["weight"]) in (int, float) and wavelength["weight"] == 1
             and abs(wavelength["value"] - 587.5618e-9) <= 1e-20
             and type(report["reference_line"]) is int and report["reference_line"] == 0,
             "Unexpected field or d-line in summary")
    _require(report["format"] == "meridian-imaging-1" and report["backend"] == "cpu"
             and report["precision"] == "f64" and report["sampling"] == project["analysis"]
             and report["project"] == project["name"]
             and line["status_counts"] == {"transmitted": 2048}
             and abs(report["detector_gap_m"] - gap) <= 1e-15
             and abs(report["sensor_z_m"] - sensor) <= 1e-15
             and isclose(report["rms_radius_m"], rms, rel_tol=1e-10),
             "Unexpected project, detector, counts or RMS in summary")
    for result in (field["combined"], line["metrics"]):
        _require(result["transmitted"] == 2048
                 and isclose(result["current"]["rms_radius_m"], rms, rel_tol=1e-10),
                 "Incorrect transmission or RMS in summary")
    rows = _rows(folder / "metrics.csv", 2)
    _require({(r["spectrum"], r["line"]) for r in rows} == {("all", ""), ("line", "0")},
             "Missing or duplicate spectrum in metrics")
    for row in rows:
        if row["spectrum"] == "line":
            _require(abs(float(row["wavelength_m"]) - 587.5618e-9) <= 1e-20
                     and float(row["line_weight"]) == 1, "Wrong d-line in metrics")
        else:
            _require(row["wavelength_m"] == row["line_weight"] == "", "Unexpected line in total")
        _require(row["role"] == "current" and row["field"] == "0"
                 and float(row["angle_deg"]) == 0 and float(row["field_weight"]) == 1
                 and row["status"] == "resolved" and row["unresolved_count"] == "0"
                 and row["area_count"] == row["transmitted_count"] == "2048"
                 and abs(float(row["detector_z_m"]) - sensor) <= 1e-15
                 and isclose(float(row["rms_radius_m"]), rms, rel_tol=1e-10),
                 "Incorrect detector, counts or RMS in metrics")


def verify_study(folder: Path, expected_project: dict, gap_mm: str) -> float:
    """Check a single installed study. Return the largest coordinate error in metres."""
    try:
        project = expected_project
        _require(gap_mm in ("49.152542372881356", "48")
                 and project["surfaces"][1]["gap"] == float(gap_mm)
                 and project["schema"] == {"major": 1, "minor": 1}
                 and project["object"]["kind"] == "infinite_fields"
                 and project["wavelengths"] == [{"value": 587.5618, "weight": 1}]
                 and project["analysis"] == {"sampling": "equal_area", "rings": 128, "azimuths": 16}
                 and project["imaging"] == {"fields": [{"angle_deg": 0, "weight": 1}],
                                           "reference_line": 0},
                 "Expected the installed on-axis d-line study")
        # Read fixed paths only. Missing nullable keys are errors.
        manifest = _record(folder / "study.json")
        expected = {
            "format": "meridian-study-1", "index_base": 0, "field": 0, "line": None,
            "current": "current/summary.json", "reference": None, "metrics": "metrics.csv",
            "inputs": {"current": project, "reference": None},
            "selection_scope": "display only, all fields and wavelengths exported",
            "distortion_percent": "centroid distortion in metrics.csv, reference chief in summary fields",
            "counts": "unweighted area samples, excluding chief and fan rays",
            "delta_y_m": "line centroid y minus combined centroid y in the same field and project",
        }
        current = folder / "current"
        _require(manifest == expected and _record(current / "prescription.json") == project,
                 "Wrong study selection, roles or prescription")
        rms, maximum = _check_rays(current / "rays.csv", gap_mm)
        _check_results(folder, project, gap_mm, rms)
        return maximum
    except (OSError, csv.Error, KeyError, IndexError, TypeError, ArithmeticError) as error:
        raise ValueError("Missing or invalid study data") from error
