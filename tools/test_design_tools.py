"""O01–03. Independent ray, perturbation and yield controls for the release CLI.

Run with --all-trials to project every Monte Carlo detector independently.
The default checks all draws and statistics with representative optical traces.
"""

from itertools import product
import json
from math import fsum, radians, sqrt
from pathlib import Path
from statistics import mean, pstdev, stdev
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from achromat_reference import indices, paraxial, sample
from common_focus_reference import variance, vertex
from test_reference import ROOT, SINGLET, sample as meridional, spot

GLASS = indices()
MODES = ("fixed", "compensated")
ALL_TRIALS = False


def run(*args):
    command = [
        "cargo",
        "run",
        "-q",
        "--offline",
        "--locked",
        "--release",
        "-p",
        "meridian-cli",
        "--",
    ]
    return json.loads(subprocess.check_output([*command, *args], cwd=ROOT))


def achromat(project, errors=(), offsets=(), travel=0):
    """I03 skew rays in mm. Shift the specified glass at all three colors."""
    delta = {(e["surface"], e["kind"]): x for e, x in zip(errors, offsets, strict=True)}
    stop, *rows = project["surfaces"]
    if (
        [r["id"] for r in rows] != ["front", "cement", "rear"]
        or [r["medium"]["name"] for r in rows[:2]] != ["N-BK7", "N-F2"]
        or project["object"]["beam_diameter"] != 10
    ):
        raise ValueError("expected the 10 mm I03 achromat")
    gap = rows[-1]["gap"]
    optics = {}
    for line, (bk7, f2) in GLASS.items():
        z = stop["gap"]
        lens = []
        for row, n in zip(rows, (bk7, f2, 1), strict=True):
            key = row["id"]
            radius = row["shape"]["radius"] + delta.get((key, "radius_mm"), 0)
            lens.append((z, radius, n + delta.get((key, "index"), 0)))
            z += row["gap"] + delta.get((key, "thickness_mm"), 0)
        optics[line] = lens
    rear = optics["d"][-1][0]
    fields = project["imaging"]["fields"]
    grid = project["analysis"]
    rays = [
        [
            (ray, color["weight"])
            for color, lens in zip(project["wavelengths"], optics.values(), strict=True)
            for ray in sample(
                lens, radians(f["angle_deg"]), grid["rings"], grid["azimuths"]
            )
        ]
        for f in fields
    ]

    def project_at(g):
        parts = [variance(bundle, rear + g) for bundle in rays]
        combined = fsum(
            v * f["weight"] for v, f in zip(parts, fields, strict=True)
        ) / fsum(f["weight"] for f in fields)
        return combined, parts

    # Three separately projected planes determine a quadratic *variance*.
    # The Rust solver instead accumulates spot moments and slopes.
    best = vertex(gap, *(project_at(gap + d)[0] for d in (-1, 0, 1)))
    bounded = max(gap - travel, min(gap + travel, best))
    current, parts = project_at(gap)
    efl, _ = paraxial(optics["d"])
    color = paraxial(optics["F"])[1] - paraxial(optics["C"])[1]
    return {
        "fixed": (gap, 1000 * sqrt(current)),
        "compensated": (bounded, 1000 * sqrt(project_at(bounded)[0])),
        "best_gap_mm": best,
        "fields_um": [1000 * sqrt(x) for x in parts],
        "efl_mm": efl,
        "axial_color_um": 1000 * color,
    }


def draw(seed, i):
    """Address SplitMix64 sample i directly, independent of the stream state."""
    z = (seed + (i + 1) * 0x9E3779B97F4A7C15) % 2**64
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) % 2**64
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) % 2**64
    return ((z ^ (z >> 31)) >> 11) / 2**52 - 1


class DesignTools(unittest.TestCase):
    def test_singlet_recovers_known_optimum(self):
        result = run("optimize", "examples/singlet.json", "examples/design/focus.json")
        # Independent signed meridional angles and a fit to three axial planes.
        hits = [
            path[-1]
            for _, status, path in meridional(SINGLET, 128)
            if status == "transmitted"
        ]
        self.assertEqual(len(hits), 128)
        original, z, best = spot(hits, 5 + 2900 / 59)
        optimization = result["optimization"]
        self.assertAlmostEqual(
            optimization["original"]["rms_um"], original * 1000, delta=1e-8
        )
        for state in (optimization["original"], optimization["best"]):
            self.assertEqual(state["rays"], 2048)
        candidate = result["candidate"]
        self.assertAlmostEqual(candidate["surfaces"][-1]["gap"], z - 5, delta=2e-5)
        self.assertAlmostEqual(optimization["best"]["rms_um"], best * 1000, delta=1e-6)
        candidate["surfaces"][-1]["gap"] = result["original"]["surfaces"][-1]["gap"]
        self.assertEqual(candidate, result["original"])

    def test_achromat_optimization_and_fabrication(self):
        result = run(
            "optimize",
            "examples/achromat.json",
            "examples/design/optimize.json",
            "--tolerance",
            "examples/design/tolerance.json",
        )
        self.assertEqual(result["format"], "meridian-design-1")
        before, after = result["original"], result["candidate"]
        self.assertEqual(
            before, json.loads((ROOT / "examples/achromat.json").read_bytes())
        )
        plan = result["plan"]
        optimization = result["optimization"]
        for role, project in [("original", before), ("best", after)]:
            state = optimization[role]
            ref = achromat(project)
            ref["gap_mm"], ref["rms_um"] = ref["fixed"]
            self.assertEqual(state["rays"], 6144)
            for key, tolerance in [
                ("gap_mm", 1e-7),
                ("rms_um", 1e-7),
                ("efl_mm", 1e-9),
                ("axial_color_um", 1e-7),
            ]:
                self.assertAlmostEqual(
                    state[key], ref[key], delta=tolerance, msg=(role, key)
                )
            for observed, expected in zip(
                state["fields_um"], ref["fields_um"], strict=True
            ):
                self.assertAlmostEqual(observed, expected, delta=1e-7)
            merit = fsum(
                op["weight"] * ((ref[op["metric"]] - op["target"]) / op["scale"]) ** 2
                for op in plan["operands"]
            )
            self.assertAlmostEqual(merit, state["merit"], delta=1e-8)
            solved = optimization["initial"] if role == "original" else state
            self.assertAlmostEqual(solved["gap_mm"], ref["best_gap_mm"], delta=1e-7)
            # Recheck the RMS improvement on finer pupil grids, keeping
            # both fitted gaps fixed. Use I24's 0.001 µm refinement budget.
            surfaces = project["surfaces"]
            detector = dict(surfaces[-1], gap=solved["gap_mm"])
            for rings in (64, 128) if ALL_TRIALS else (64,):
                grid = dict(project["analysis"], rings=rings, azimuths=rings // 2)
                finer = dict(
                    project, analysis=grid, surfaces=[*surfaces[:-1], detector]
                )
                radius = achromat(finer)["fixed"][1]
                self.assertAlmostEqual(radius, solved["rms_um"], delta=0.001)
        # Require an improvement over the same lens after refocusing alone.
        self.assertLess(optimization["best"]["merit"], optimization["initial"]["merit"])
        self.assertGreater(
            optimization["initial"]["rms_um"] - optimization["best"]["rms_um"], 0.002
        )
        self.assertAlmostEqual(
            sum(s["gap"] for s in after["surfaces"][1:3]), 7, delta=1e-12
        )
        self.check_tolerance(after, result["tolerance_plan"], result["tolerance"])

    def check_tolerance(self, project, plan, report):
        errors = plan["errors"]
        travel = plan["travel_mm"]
        trials = report["trials"]
        n = plan["trials"]
        self.assertEqual(len(trials), n)
        for i, row in enumerate(trials):
            expected = [
                e["half_width"] * draw(plan["seed"], i * len(errors) + j)
                for j, e in enumerate(errors)
            ]
            self.assertEqual(row["offsets"], expected)

        # Include the most travel-limited trial or the furthest refocus.
        def shift(row):
            return abs(row["compensated"]["gap_mm"] - row["fixed"]["gap_mm"])

        cases = (
            trials if ALL_TRIALS else (trials[0], trials[-1], max(trials, key=shift))
        )
        for row in cases:
            ref = achromat(project, errors, row["offsets"], travel)
            for mode in MODES:
                gap, rms = ref[mode]
                self.assertAlmostEqual(row[mode]["gap_mm"], gap, delta=1e-7)
                self.assertAlmostEqual(row[mode]["rms_um"], rms, delta=1e-7)
        predicted = {m: [] for m in MODES}
        for err, slope in zip(errors, report["sensitivities"], strict=True):
            width = err["half_width"]
            self.assertEqual(slope["step"], width / 8)
            for name, k in (("coarse", 8), ("fine", 16)):
                low, high = (
                    achromat(project, [err], [sign * width / k], travel)
                    for sign in (-1, 1)
                )
                for mode in MODES:
                    # Compare the predicted change over a half-width in µm,
                    # so index and geometric coefficients share an error budget.
                    delta = (high[mode][1] - low[mode][1]) * k / 2
                    self.assertAlmostEqual(
                        slope[mode][name] * width,
                        delta,
                        delta=1e-7,
                        msg=(mode, name, err),
                    )
                    if name == "fine":
                        predicted[mode].append(delta)
        for mode in MODES:
            summary = report[mode]
            values = [trial[mode]["rms_um"] for trial in trials]
            self.assertEqual(summary["failed"], 0)
            self.assertAlmostEqual(summary["mean_um"], mean(values), delta=1e-10)
            self.assertAlmostEqual(summary["sigma_um"], stdev(values), delta=1e-10)
            expected = sqrt(fsum(x * x / 3 for x in predicted[mode]))
            self.assertAlmostEqual(summary["linear_sigma_um"], expected, delta=1e-7)
            passes = sum(r <= plan["limit_um"] for r in values)
            self.assertEqual(summary["passed"], passes)
            self.assertEqual(summary["yield_fraction"], passes / n)
            # Invert the score test independently at both Wilson endpoints.
            low, high = summary["wilson95"]
            self.assertTrue(0 <= low <= passes / n <= high <= 1)
            for p in [low, high]:
                self.assertAlmostEqual(
                    n * (passes / n - p) ** 2,
                    1.959963984540054**2 * p * (1 - p),
                    delta=1e-12,
                )

    def test_small_uniform_variance(self):
        # A second, smaller grid keeps this control inexpensive. A 2-point
        # product Gauss rule is exact for every quadratic in the errors,
        # including the square of any linearized performance change.
        lens = json.loads((ROOT / "examples/achromat.json").read_bytes())
        lens["analysis"].update(rings=4, azimuths=8)
        errors = [
            dict(surface="front", kind="radius_mm", half_width=0.001),
            dict(surface="cement", kind="thickness_mm", half_width=0.001),
            dict(surface="front", kind="index", half_width=1e-6),
        ]
        plan = dict(seed=47, trials=512, limit_um=23, travel_mm=1, errors=errors)
        with TemporaryDirectory() as temp:
            design, inputs = (
                Path(temp) / name for name in ("lens.json", "errors.json")
            )
            design.write_text(json.dumps(lens), encoding="utf-8")
            inputs.write_text(json.dumps(plan), encoding="utf-8")
            report = run("tolerance", design, inputs)["tolerance"]
        samples = [
            achromat(
                lens,
                errors,
                [
                    sign * e["half_width"] / sqrt(3)
                    for e, sign in zip(errors, signs, strict=True)
                ],
                1,
            )
            for signs in product([-1, 1], repeat=3)
        ]
        for mode in MODES:
            sigma = pstdev(row[mode][1] for row in samples)
            self.assertAlmostEqual(
                report[mode]["linear_sigma_um"] / sigma, 1, delta=1e-5
            )
            # Conservative four-standard-error scale for the sample SD.
            self.assertAlmostEqual(
                report[mode]["sigma_um"] / sigma, 1, delta=4 / sqrt(2 * plan["trials"])
            )


if __name__ == "__main__":
    if "--all-trials" in sys.argv:
        sys.argv.remove("--all-trials")
        ALL_TRIALS = True
    unittest.main()
