"""W01–03. Exercise the release example and quality command with independent rays."""

import csv
from decimal import Decimal as D, localcontext
from io import StringIO
import json
import math
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from common_focus_reference import reference as geometric_reference
from conic_reference import Face, dot, incident_root, point, sag, unit
from dispersive_contrast_reference import at_detector, continuous, inputs, interpolate
from test_dispersive_contrast import LIMITS
from test_dispersive_pupil import LINES, radial_map
from test_launch_disk import gauss
from test_wavefront_plane import ROOT


def run(package, *args):
    command = ["cargo", "run", "-q", "--release", "--offline", "--locked", "-p"]
    return subprocess.check_output([*command, package, *args], cwd=ROOT, text=True)


def asphere(x, y, dx, dy, dz):
    """W04 bisection, explicit finite-difference slopes and tangential Snell in mm."""
    front = Face(D(20), D(-1), D("1e-4"), D("-8e-7"))
    rear = Face(D(-30), D("0.5"), D("3e-6"), D("-1e-8"))
    origin = x, y, D(-3)
    direction = unit((dx, dy, dz))
    path = D(0)
    for face, z, before, after in [(front, 0, 1, D("1.5")), (rear, 4, D("1.5"), 1)]:
        local = origin[0], origin[1], origin[2] - z
        t = incident_root(face, local, direction, D(0), D(5))
        path += before * t
        x, y, _ = origin = point(origin, direction, t)
        h = D("1e-23")
        sx = (sag(face, x + h, y) - sag(face, x - h, y)) / (2 * h)
        sy = (sag(face, x, y + h) - sag(face, x, y - h)) / (2 * h)
        n = unit((sx, sy, D(-1)))
        parallel = point(direction, n, -dot(direction, n))
        v = tuple(before * a / after for a in parallel)
        direction = point(v, n, -(1 - dot(v, v)).sqrt())
    t = (26 - origin[2]) / direction[2]
    return *point(origin, direction, t)[:2], path + t


def phase(trace, radius, x, nm):
    """Invert the W30 monotone exit radius instead of sampling launch area."""
    lo, hi = D(0), radius
    for _ in range(75):
        mid = (lo + hi) / 2
        r, opd = trace(mid)
        if r < x:
            lo = mid
        else:
            hi = mid
    return opd / nm


def project(trace, radius, rim, nm, order):
    # Uniform projected exit area is uniform in u = (x/rim)². Both tilts
    # integrate to zero by axial symmetry. Measure the residual directly.
    samples = [
        (w, phase(trace, radius, rim * u.sqrt(), nm), D(3).sqrt() * (2 * u - 1))
        for u, w in gauss(order)
    ]
    piston = sum(w * y for w, y, _ in samples)
    defocus = sum(w * y * z for w, y, z in samples)

    def rms(d):
        return sum(w * (y - piston - d * z) ** 2 for w, y, z in samples).sqrt()

    return piston, defocus, rms(0), rms(defocus)


def direct_psf(trace, radius, distance, nm, lag):
    """+x samples in µm⁻² by finite sums on W31 half-cells. No FFT."""
    rim, sample = interpolate(trace, radius, 12)
    pitch_mm = float(nm * distance) * 1e-4 / lag
    columns = []
    power = 0.0
    for i in range(2 * lag):
        column = []
        for j in range(2 * lag):
            rho = math.hypot(i + 0.5, j + 0.5) * pitch_mm
            if rho > rim:
                break
            column.append(sample(rho, float(nm)))
        columns.append(sum(column))
        power += sum(abs(z) ** 2 for z in column)
    # Both y halves have the same phase. The x reflections give a cosine.
    m = 8 * lag
    for k in (0, 1, 4, 6, 12):
        field = sum(
            a * math.cos(math.tau * (i + 0.5) * k / m) for i, a in enumerate(columns)
        )
        yield k, 4 * abs(field) ** 2 / (power * (m * 1.25) ** 2)


class ImageQuality(unittest.TestCase):
    def test_aspheric_lens(self):
        csv_text = run("meridian-core", "--example", "aspheric_lens")
        header, *data = csv.reader(StringIO(csv_text), strict=True)
        self.assertEqual(
            ",".join(header), "id,x_mm,y_mm,dx,dy,dz,detector_x_mm,detector_y_mm,opl_mm"
        )
        cases = [(0, 0, 0, 0, 1), (3, 4, 0, 0, 1), (3, 4, D("0.05"), D("-0.03"), 1)]
        with localcontext() as ctx:
            ctx.prec = 80
            for i, (row, ray) in enumerate(zip(data, cases, strict=True), 1):
                self.assertEqual(int(row[0]), i)
                self.assertEqual(tuple(map(D, row[1:6])), ray)
                expected = asphere(*map(D, ray))
                for value, target in zip(row[6:], expected, strict=True):
                    self.assertLess(abs(D(value) - target), D("1e-10"), row)

    def check_grid(self, result, lag):
        self.assertEqual(result["lag"], lag)
        self.assertEqual(result["annuli"], 4096)
        self.assertEqual((result["side"], result["padded_side"]), (4 * lag, 8 * lag))
        self.assertAlmostEqual(result["pitch_m"] * 1e6, 1.25, delta=1e-13)
        self.assertAlmostEqual(result["frequency_step_per_m"] * lag, 1e5, delta=1e-8)

    def check_wave(self, line, nm, model, lag):
        z, _, distance, radius, trace = model
        rim, opd = trace(radius)
        self.assertEqual(line["image_index"], 1)
        self.assertAlmostEqual(line["wavelength_m"] * 1e9, float(nm), delta=1e-10)
        for key, target in [
            ("pupil_z_m", z),
            ("rim_m", rim),
            ("distance_m", distance),
            ("pupil_pitch_m", nm * distance * D("1e-4") / lag),
        ]:
            self.assertAlmostEqual(
                line[key] * 1000, float(target), delta=1e-10, msg=key
            )
        waves = line["waves"]
        self.assertGreaterEqual(len(waves), 5)
        self.assertEqual((waves[0][0], waves[-1][0]), (0, 1))
        self.assertTrue(all(a[0] < b[0] for a, b in zip(waves, waves[1:])))
        self.assertAlmostEqual(waves[-1][1], float(opd / nm), delta=2e-9)
        for r, value in waves[:: len(waves) // 4]:
            self.assertAlmostEqual(
                value, float(phase(trace, radius, rim * D(r), nm)), delta=2e-8
            )
        self.assertEqual((line["tilt_x"], line["tilt_y"]), (0, 0))
        low, fine = (project(trace, radius, rim, nm, n) for n in (8, 16))
        names = ("piston", "defocus", "without_piston", "residual")
        for key, a, b in zip(names, low, fine, strict=True):
            self.assertLess(abs(a - b), D("1e-20"))
            # W'' ≈ 1 wave per squared u or less on these prescriptions.
            # Linear interpolation at Δu ≈ 1/4096 costs about 8e-9 waves.
            self.assertAlmostEqual(line[key], float(b), delta=2e-8, msg=key)
        for k, expected in direct_psf(trace, radius, distance, nm, lag):
            self.assertAlmostEqual(
                line["profile"]["psf_per_m2"][k] * 1e-12, expected, delta=1e-8, msg=k
            )
        return float(2 * rim / (nm * D("1e-6") * distance))

    def check_profiles(self, result, cutoffs, targets):
        lag = result["lag"]
        profiles = [line["profile"] for line in result["lines"]] + [result["weighted"]]
        for p, cutoff, (center, transfer) in zip(
            profiles, [*cutoffs, max(cutoffs)], targets, strict=True
        ):
            self.assertAlmostEqual(p["cutoff_per_m"] * 1e-3, cutoff, delta=1e-8)
            self.assertFalse(p["phase_alias_risk"])
            self.assertAlmostEqual(p["energy"], 1.0, delta=2e-12)
            density, otf, mtf = p["psf_per_m2"], p["otf"], p["mtf"]
            self.assertEqual(len(density), 4 * lag)
            self.assertAlmostEqual(otf[0][0], 1, delta=2e-12)
            power_tol, psf_tol, otf_tol = LIMITS[lag]
            self.assertAlmostEqual(p["power_ratio"], 1, delta=power_tol)
            self.assertAlmostEqual(density[0] * 1e-12, center, delta=psf_tol)
            self.assertAlmostEqual(otf[lag][0], transfer, delta=otf_tol)
            for i, (psf, (re, im), contrast) in enumerate(
                zip(density, otf, mtf, strict=True)
            ):
                self.assertTrue(0 <= psf < math.inf)
                self.assertLess(abs(im), 2e-12)
                self.assertAlmostEqual(contrast, math.hypot(re, im), delta=2e-12)
                if i * 100 / lag >= cutoff:
                    self.assertLess(contrast, 2e-12)
        for key in ("psf_per_m2", "otf"):
            for values in zip(*(p[key] for p in profiles), strict=True):
                f, d, c, mix = (v[0] if key == "otf" else v * 1e-12 for v in values)
                self.assertAlmostEqual(mix, (f + 2 * d + c) / 4, delta=2e-12)

    def test_saved_and_refocused_detectors(self):
        geometry = geometric_reference("achromat")
        self.assertLess(
            geometry["weighted"]["weighted_rms_um"],
            geometry["saved"]["weighted_rms_um"],
        )
        crown = json.loads(run("meridian-cli", "--", "quality", "examples/crown.json"))
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "comparison.html"
            run(
                "meridian-cli",
                "--",
                "quality",
                "examples/achromat.json",
                "--report",
                path,
            )
            payload = path.read_text(encoding="utf-8").split(
                '<script id="data" type="application/json">', 1
            )[1]
            pair = json.loads(payload.split("</script>", 1)[0])
        for revision, (q, choice) in enumerate(
            zip(pair, ("saved", "weighted"), strict=True), 1
        ):
            self.assertEqual(q["revision"], revision)
            for key, reference in [
                ("axis_rms_m", "axis_rms_um"),
                ("field_rms_m", "weighted_rms_um"),
            ]:
                self.assertAlmostEqual(
                    q[key] * 1e6, geometry[choice][reference], delta=1e-5
                )
        gap = geometry["weighted"]["gap_mm"]
        for design, trial, result in [
            ("crown", None, crown),
            ("achromat", None, pair[0]),
            ("achromat", gap, pair[1]),
        ]:
            with self.subTest(design=design, gap=trial), localcontext() as ctx:
                ctx.prec = 60
                self.check_grid(result, 64)
                saved, catalog = inputs(design)
                lens = at_detector(saved, trial)
                self.assertAlmostEqual(
                    result["gap_m"] * 1000,
                    float(lens["surfaces"][-1]["gap"]),
                    delta=1e-10,
                )
                lines = result["lines"]
                self.assertEqual([x["weight"] for x in lines], [1, 2, 1])
                cutoffs = [
                    self.check_wave(
                        line, nm, radial_map(lens, catalog, nm), result["lag"]
                    )
                    for line, nm in zip(lines, LINES, strict=True)
                ]
                targets = continuous(design, 12, 32, gap_mm=trial)
                self.check_profiles(result, cutoffs, targets)
        self.assertGreater(pair[0]["weighted"]["otf"][64][0], 0.3)
        self.assertLess(pair[1]["weighted"]["otf"][64][0], -0.01)

    def test_alias_warning_and_refinement(self):
        # W32: the coarsest grid reverses the F line at 187.5 cycles/mm.
        for lag in (8, 128):
            q = json.loads(
                run(
                    "meridian-cli",
                    "--",
                    "quality",
                    "examples/crown.json",
                    "--lag",
                    str(lag),
                )
            )
            self.check_grid(q, lag)
            warning = lag == 8
            self.assertEqual(
                [p["profile"]["phase_alias_risk"] for p in q["lines"]],
                [warning, False, False],
            )
            self.assertEqual(q["weighted"]["phase_alias_risk"], warning)
            re = q["weighted"]["otf"][15 * lag // 8][0]
            if warning:
                self.assertGreater(re, 0)
            else:
                self.assertAlmostEqual(re, -0.000524470, delta=LIMITS[lag][2] / 4)


if __name__ == "__main__":
    unittest.main()
