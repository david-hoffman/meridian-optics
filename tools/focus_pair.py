"""I38. Replay the two-field refocused study from the public v1 achromat."""

import argparse
import csv
import gzip
from math import fsum, isclose, radians, tan
from pathlib import Path

import achromat_reference as optics
import desktop_pair
import pair_metrics
import trace_differences as rays
from common_focus_reference import variance, vertex
from trace_reference import _targets

FIELDS = ((-3, 1), (6, 3))
SPECTRUM = tuple(
    (line[0], weight)
    for line, weight in zip(pair_metrics.LINES, (2, 1, 3), strict=True)
)
AREA = 32 * 16
TARGETS = tuple(_targets(32, 16, optics.STOP_R))


def _reference():
    """Verify the same data, source and saved-plane samples as the original study."""
    archive = desktop_pair.V1
    recipe = desktop_pair._record(archive.parent / "focus-v1.json")
    if (
        recipe["format"] != "meridian-focus-replay-1"
        or recipe["case"] != "achromat"
        or recipe["reference_line"] != "F"
        or recipe["selection"] != dict(angle_deg=6, line="C")
        or recipe["fields"] != [dict(angle_deg=a, weight=w) for a, w in FIELDS]
        or recipe["weights_F_d_C"] != [w for _, w in SPECTRUM]
        or recipe["length_tolerance_m"] != rays.LENGTH_M
        or recipe["distortion_tolerance_percentage_points"] != pair_metrics.DISTORTION
    ):
        raise ValueError("Expected the I38 two-field recipe")
    for source in (
        "data/validation/v1/manifest.json",
        "tools/common_focus_reference.py",
        "tools/trace_differences.py",
    ):
        data = (desktop_pair.ROOT / source).read_bytes()
        desktop_pair._checked(data, recipe["source_sha256"][source], source)
    manifest = desktop_pair._record(archive / "manifest.json")
    if (
        manifest["format"] != "meridian-ray-evidence-1"
        or manifest["length_tolerance_m"] != rays.LENGTH_M
    ):
        raise ValueError("Expected the v1 trace archive")
    for source in (
        "data/glass/records.csv",
        "tools/achromat_reference.py",
        "tools/trace_reference.py",
        "examples/achromat.json",
    ):
        data = (desktop_pair.ROOT / source).read_bytes()
        desktop_pair._checked(data, manifest["source_sha256"][source], source)
    frozen = desktop_pair._checked(
        gzip.decompress((archive / "reference.csv.gz").read_bytes()),
        manifest["uncompressed_sha256"]["reference.csv"],
        "reference.csv",
    )
    # The native pair keeps −3° and +6°, fields 0 and 3 of the v1 achromat.
    selected = (
        row
        for row in rays._rows(frozen, rays.COLUMNS, "v1")
        if row["case"] == "achromat" and row["field"] in ("0", "3")
    )
    project = desktop_pair._record(desktop_pair.ROOT / "examples/achromat.json")
    project["imaging"] = dict(
        reference_line=0, fields=[dict(angle_deg=a, weight=w) for a, w in FIELDS]
    )
    for line, (_, weight) in zip(project["wavelengths"], SPECTRUM, strict=True):
        line["weight"] = weight
    return project, selected, recipe


def _trace():
    glass = optics.indices()
    radii = optics.design(glass)
    lenses = [optics.surfaces(radii, glass[color]) for color in pair_metrics.COLORS]
    rear = lenses[0][-1][0]
    efl, _ = optics.paraxial(lenses[0])
    bundles = [
        [
            [optics.trace(lens, x, y, radians(a)) for _, x, y, _ in TARGETS]
            for lens in lenses
        ]
        for a, _ in FIELDS
    ]
    # Fit weighted variance at three planes 1 mm apart. Keep one center
    # per field, including all colors but excluding the chief and fan.
    joint = [
        [
            (ray, weight)
            for bundle, (_, weight) in zip(field, SPECTRUM, strict=True)
            for ray in bundle[:AREA]
        ]
        for field in bundles
    ]

    def score(z):
        return fsum(
            w * variance(group, z) for (_, w), group in zip(FIELDS, joint, strict=True)
        )

    z = optics.SENSOR_Z
    gap = vertex(z - rear, score(z - 1), score(z), score(z + 1))
    return bundles, joint, rear, efl, gap


def _measure(row, key, weight, expected):
    if (
        row["status"] != "transmitted"
        or row["failed_surface"]
        or rays._number(row["weight"], key, "weight") != weight
    ):
        raise ValueError(f"{key} unexpected ray status or weight")
    largest = 0.0
    for name, target in zip(rays.QUANTITIES, expected, strict=True):
        if target is None and not row[name]:
            continue
        if target is None:
            raise ValueError(f"{key} expected empty {name}")
        delta = rays._number(row[name], key, name) - target * 1e-3
        if abs(delta) > rays.LENGTH_M:
            raise ValueError(f"{key} {name} signed difference {delta:g} m")
        largest = max(largest, abs(delta))
    return largest


def _stationary(rays, rear, ideal, z):
    # v1 computes the stationary gaps with three projections around its
    # saved plane. Recompute centroid distortion at the requested plane.
    values = optics.metrics(rays, rear, ideal)
    result = {
        key: values[key]
        for key in (
            "best_gap_mm",
            "best_rms_um",
            "sagittal_gap_mm",
            "tangential_gap_mm",
        )
    }
    cy = fsum(w * optics.intercept(ray, z)[1] for ray, w in rays) / sum(
        w for _, w in rays
    )
    result["centroid_distortion_pct"] = 100 * (cy / ideal - 1)
    return result


def _project(folder, role, z, trace, frozen, groups):
    bundles, joint, rear, efl, _ = trace
    rows = rays._rows((folder / role / "rays.csv").read_bytes(), rays.COLUMNS[1:], role)
    live = (dict(case=role, **row) for row in rows)
    fields = []
    worst = 0.0
    for i, (angle, field_weight) in enumerate(FIELDS):
        ideal = efl * tan(radians(angle))
        lines = {}
        for j, (color, bundle) in enumerate(
            zip(pair_metrics.COLORS, bundles[i], strict=True)
        ):
            weight = SPECTRUM[j][1]
            chief = optics.intercept(bundle[AREA], z)[1]
            points, fan = [], []
            for rid, (target, ray) in enumerate(zip(TARGETS, bundle, strict=True)):
                kind, x, y, area = target
                sx, sy = optics.intercept(ray, z)
                departure = sy - chief if kind == "fan" else None
                expected = x, y, sx, sy, departure
                key = role, i, j, kind, rid
                row = rays._take(live, key, role)
                worst = max(worst, _measure(row, key, area, expected))
                if role == "reference":
                    saved = "achromat", (0, 3)[i], j, kind, rid
                    _measure(
                        rays._take(frozen, saved, "archive"), saved, area, expected
                    )
                if kind == "area":
                    points.append((sx * 1e-3, sy * 1e-3, weight))
                elif kind == "fan":
                    fan.append(departure * 1000)
            groups[role, i, j] = points
            metrics = _stationary(
                [(ray, weight) for ray in bundle[:AREA]], rear, ideal, z
            )
            lines[color] = dict(**metrics, chief_y_mm=chief, fan_um=fan)
        fields.append(
            dict(
                angle_deg=angle,
                weight=field_weight,
                lines=lines,
                polychromatic=_stationary(joint[i], rear, ideal, z),
                distortion_pct=100 * (lines["F"]["chief_y_mm"] / ideal - 1),
            )
        )
    if next(live, None) is not None:
        raise ValueError(f"Extra {role} ray")
    return dict(fields=fields, lines={"F": dict(efl_mm=efl)}), worst


def _verify(folder):
    original, frozen, recipe = _reference()
    saved = desktop_pair._record(folder / "study.json")
    expected = dict(
        format="meridian-study-1",
        index_base=0,
        field=1,
        line=2,
        reference="reference/summary.json",
        current="current/summary.json",
        metrics="metrics.csv",
    )
    if any(saved[key] != value for key, value in expected.items()) or set(
        saved["inputs"]
    ) != {"reference", "current"}:
        raise ValueError("Expected the two-field pair at +6 degrees with C selected")

    trace = _trace()
    _, _, rear, _, gap = trace
    groups, projections, roles, errors = {}, {}, [], []
    for role, z in (("reference", optics.SENSOR_Z), ("current", rear + gap)):
        if not isclose(recipe[role + "_gap_mm"], z - rear, abs_tol=1e-9, rel_tol=0):
            raise ValueError(f"Independent {role} gap differs from the recipe")
        model = desktop_pair._record(folder / role / "prescription.json")
        if saved["inputs"][role] != model:
            raise ValueError(f"Inconsistent {role} project")
        detector = model["surfaces"][-1]
        if not isclose(detector["gap"], z - rear, abs_tol=1e-9, rel_tol=0):
            raise ValueError(f"Unexpected {role} gap")
        detector["gap"] = original["surfaces"][-1]["gap"]
        if model != original:
            raise ValueError(f"Unexpected {role} project")
        roles.append((role, role, original["name"], rear * 1e-3, z * 1e-3))
        projections[role], error = _project(folder, role, z, trace, frozen, groups)
        errors.append(error)
    if next(frozen, None) is not None:
        raise ValueError("Extra v1 achromat ray")
    metric, distortion = pair_metrics.check_projection(
        folder,
        groups,
        projections,
        roles=roles,
        fields=FIELDS,
        spectrum=SPECTRUM,
        reference=0,
    )
    return max(errors), metric, distortion


def verify_pair(folder: Path):
    try:
        return _verify(folder)
    except (
        csv.Error,
        OSError,
        EOFError,
        TypeError,
        KeyError,
        IndexError,
        ArithmeticError,
    ) as error:
        raise ValueError("Malformed focused pair or reference data") from error


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    errors = verify_pair(parser.parse_args().folder)
    print(
        f"I38 verified 6,408 exported rays, 3,204 archived rays and 16 metric rows, maximum export differences "
        f"{errors[0]:.3e} m, {errors[1]:.3e} m and {errors[2]:.3e} percentage points"
    )
