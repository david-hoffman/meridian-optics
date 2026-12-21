"""I24. One flat detector for the I03 crown singlet and cemented achromat."""

import argparse
import json
from math import fsum, hypot, isclose, isfinite, radians, sqrt

from achromat_reference import (
    FIELDS,
    SENSOR_Z,
    WEIGHTS,
    design,
    indices,
    intercept,
    paraxial,
    sample,
    surfaces,
)


def variance(rays, z):
    """Squared RMS radius in mm² about one centroid including every color."""
    points = [(intercept(ray, z), w) for ray, w in rays]
    total = fsum(w for _, w in points)
    if total <= 0:
        raise ArithmeticError("No transmitted light in the field")
    cx, cy = (fsum(p[i] * w for p, w in points) / total for i in (0, 1))
    return fsum(w * ((x - cx) ** 2 + (y - cy) ** 2) for (x, y), w in points) / total


def vertex(saved, left, center, right):
    """Fit squared radii at the saved gap and 1 mm to either side."""
    curvature = left - 2 * center + right
    if not curvature > 0:
        raise ArithmeticError("No unique quadratic minimum")
    gap = saved + (left - right) / (2 * curvature)
    # Both test lenses end in a negative-radius cap, so the rear vertex
    # is the furthest downstream point of any optical surface.
    if not isfinite(gap) or gap <= 0:
        raise ArithmeticError("Best plane does not clear the lens")
    return gap


def reference(name, rings=32, azimuths=16):
    """Reconstruct the clear I03 optics independently of project files and Rust."""
    return _solve(name, rings, azimuths)


def partly_clipped():
    """Crown at 32×16, reducing only the rear clear semi-diameter to 4.925 mm."""
    return _solve("crown", 32, 16, rear_limit=4.925)


def _solve(name, rings, azimuths, rear_limit=None):
    glasses = indices()
    if name == "crown":
        n = glasses["d"][0]
        r = round(100 * (n - 1) * (1 + sqrt(1 - 4 / n / 100)), 6)
        radii = [r, -r]
    elif name == "achromat":
        radii = design(glasses)
    else:
        raise ValueError(f"Unknown I03 design: {name}")
    lenses = {line: surfaces(radii, glass) for line, glass in glasses.items()}
    saved = SENSOR_Z - lenses["d"][-1][0]
    # Trace the original clear 8 mm caps. The last hit remains valid as
    # an aperture test if the rear opening shrinks. Earlier errors propagate.
    if rings <= 0 or azimuths <= 0:
        raise ArithmeticError(f"{name}: incomplete quadrature")
    fields, flux, counts, normalized = {}, {}, {}, {}
    for angle in FIELDS:
        fields[angle], counts[angle], normalized[angle] = [], [], []
        for line, lens in lenses.items():
            rays = list(sample(lens, radians(angle), rings, azimuths))
            if len(rays) != rings * azimuths or not all(
                isfinite(v) for ray in rays for v in ray
            ):
                raise ArithmeticError(f"{name}: unresolved field {angle}°, line {line}")
            if rear_limit is not None:
                rays = [ray for ray in rays if hypot(*ray[:2]) <= rear_limit]
                normalized[angle].extend(
                    (ray, WEIGHTS[line] / len(rays)) for ray in rays
                )
            counts[angle].append(len(rays))
            fields[angle].extend((ray, WEIGHTS[line]) for ray in rays)
        flux[angle] = fsum(w for _, w in fields[angle]) / (
            rings * azimuths * sum(WEIGHTS.values())
        )

    def aggregate(values, throughput=True):
        weights = {a: FIELDS[a] * (flux[a] if throughput else 1) for a in FIELDS}
        return fsum(weights[a] * values[a] for a in FIELDS) / fsum(weights.values())

    def project(z):
        return {a: variance(rays, z) for a, rays in fields.items()}

    planes = [SENSOR_Z + step for step in (-1, 0, 1)]
    scores = [project(z) for z in planes]
    best = vertex(saved, *map(aggregate, scores))
    individual = {a: vertex(saved, *(s[a] for s in scores)) for a in FIELDS}
    # Wrong alternatives. A common centroid includes field separation in
    # the blur. Averaging fitted gaps ignores each quadratic's curvature.
    pooled = [(ray, w * FIELDS[a]) for a, rays in fields.items() for ray, w in rays]
    gaps = {
        "saved": saved,
        "paraxial_d": paraxial(lenses["d"])[1],
        "on_axis": individual[0],
        "weighted": best,
        "mean_gap": aggregate(individual),
        "pooled": vertex(saved, *(variance(pooled, z) for z in planes)),
    }
    if rear_limit is not None:
        # Both controls destroy the original flux balance. Evaluate their
        # candidate planes with the correct weights below.
        gaps["ignore_flux"] = vertex(saved, *(aggregate(s, False) for s in scores))
        gaps["per_line_normalized"] = vertex(
            saved,
            *(
                aggregate({a: variance(rays, z) for a, rays in normalized.items()})
                for z in planes
            ),
        )
    result = {}
    for key, gap in gaps.items():
        value = project(SENSOR_Z + (gap - saved))
        result[key] = dict(
            gap_mm=gap,
            axis_rms_um=1000 * sqrt(value[0]),
            weighted_rms_um=1000 * sqrt(aggregate(value)),
        )
    # Direct projections check the fitted minimum without reusing fit values.
    z = SENSOR_Z + (best - saved)
    at_best = (result["weighted"]["weighted_rms_um"] / 1000) ** 2
    left, right = (aggregate(project(z + step)) for step in (-0.1, 0.1))
    if not (
        at_best < min(left, right) and isclose(left, right, abs_tol=1e-14, rel_tol=0)
    ):
        raise ArithmeticError(f"{name}: neighboring planes do not bracket the minimum")
    for key, row in result.items():
        if (
            key != "weighted"
            and not row["weighted_rms_um"] > result["weighted"]["weighted_rms_um"]
        ):
            raise ArithmeticError(
                f"{name}: {key} control failed to distinguish the solve"
            )
    if rear_limit is not None:
        if counts != {-3: [499] * 3, 0: [512] * 3, 3: [499] * 3, 6: [487, 485, 485]}:
            raise ArithmeticError(f"Unexpected rear aperture survival counts: {counts}")
        for key in ("ignore_flux", "per_line_normalized"):
            if abs(best - gaps[key]) <= 1e-6:
                raise ArithmeticError(f"Indistinguishable clipping control: {key}")
        result.update(counts=counts, field_flux=flux, valid_flux=aggregate(flux, False))
    return result


def convergence(name):
    """Double both sampling dimensions twice and check the common solution."""
    rows = [reference(name, n, n // 2)["weighted"] for n in (16, 32, 64)]
    for key, limit in (
        ("gap_mm", 6e-5),
        ("weighted_rms_um", 0.001),
        ("axis_rms_um", 0.0002),
    ):
        a, b, c = (row[key] for row in rows)
        if not 0 < abs(c - b) < min(limit, 0.3 * abs(b - a)):
            raise ArithmeticError(f"{name}: refinement of {key} failed: {a}, {b}, {c}")
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    options = parser.add_mutually_exclusive_group()
    options.add_argument(
        "--convergence", action="store_true", help="check 16×8, 32×16 and 64×32 grids"
    )
    options.add_argument(
        "--clipped", action="store_true", help="check the reduced rear aperture"
    )
    args = parser.parse_args()
    run = convergence if args.convergence else reference
    print(
        json.dumps(
            partly_clipped()
            if args.clipped
            else {name: run(name) for name in ("crown", "achromat")},
            indent=2,
            allow_nan=False,
        )
    )
