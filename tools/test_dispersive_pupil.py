"""W30. Decimal traces of the saved on-axis pupils, in mm unless labeled."""

import csv
from decimal import Decimal as D, localcontext
from io import StringIO
import json
import subprocess
import unittest

from test_launch_disk import gauss
from test_wavefront_plane import ROOT, TAU, advance, dot

HEADER = (
    "design,line_nm,rings,z_mm,paraxial_radius_mm,rim_x_mm,rim_opd_nm,"
    "rim_waves,power_uw,mean_waves"
)
LINES = tuple(map(D, ("486.1327", "587.5618", "656.2725")))


def index(medium, catalog, nm):
    if medium["kind"] == "constant":
        return D(medium["index"])
    row = catalog[medium["name"]]
    if row["source_sha256"] != medium["source_sha256"] or row["formula"] != "2":
        raise ValueError("Expected the saved Sellmeier record")
    sq = (nm / 1000) ** 2
    terms = (D(row[f"b{i}"]) / (1 - D(row[f"c{i}_um2"]) / sq) for i in (1, 2, 3))
    return (1 + D(row["offset"]) + sum(terms)).sqrt()


def radial_map(lens, catalog, nm):
    """Image the plane stop with the second column of the reduced-angle matrix."""
    stop, *interfaces = lens["surfaces"]
    z, b, q, n = D(0), D(0), D(1), D(1)
    gap = D(stop["gap"])
    chief = D(0)
    surfaces = []
    for row in interfaces:
        z += gap
        chief += n * gap
        radius = row["shape"]["radius"]
        after = index(row["medium"], catalog, nm)
        surfaces.append((z, radius, after, row["semi_diameter"]))
        b += gap * q / n
        q -= (after - n) * b / radius
        n, gap = after, row["gap"]
    pupil = z - b / q
    focus = z + gap
    chief += pupil - z
    rim = D(stop["semi_diameter"])

    def trace(r):
        # At z=0 the incident phase is constant. Select the vertex cap
        # in each quadratic and scale the tangential part by Snell's law.
        p, d = (r, D(0)), (D(0), D(1))
        path, before = D(0), D(1)
        for vertex, radius, after, aperture in surfaces:
            offset = p[0], p[1] - vertex - radius
            a, b = dot(d, d), dot(d, offset)
            root = (b * b - a * (dot(offset, offset) - radius**2)).sqrt()
            t = (-b - root.copy_sign(radius)) / a
            hit = advance(p, d, t)
            if t <= 0 or abs(hit[0]) > aperture:
                raise ArithmeticError("Expected a clear forward ray")
            path += before * t
            normal = hit[0] / radius, (hit[1] - vertex - radius) / radius
            tangent = tuple(
                v * before / after for v in advance(d, normal, -dot(d, normal))
            )
            d = advance(tangent, normal, -(1 - dot(tangent, tangent)).sqrt())
            p, before = hit, after
        t = (pupil - p[1]) / d[1]
        x = p[0] + t * d[0]
        distance = focus - pupil
        opd = path + t - chief + (distance**2 + x * x).sqrt() - distance
        return x, opd * D("1e6")

    return pupil, rim / q, focus - pupil, rim, trace


def reference(lens, catalog, nm):
    pupil, paraxial, _, rim, trace = radial_map(lens, catalog, nm)

    def mean(order):
        # Uniform incident power is uniform in squared launch radius.
        return sum(w * trace(rim * t.sqrt())[1] for t, w in gauss(order)) / nm

    x, opd = trace(rim)
    return (pupil, paraxial, x, opd, opd / nm, TAU * rim**2 / 2), mean(8), mean(16)


class DispersivePupil(unittest.TestCase):
    def test_signed_phase_at_the_saved_detector(self):
        command = "cargo run -q --offline --locked -p meridian-project --example dispersive_pupil"
        output = subprocess.check_output(command.split(), cwd=ROOT, text=True)
        rows = csv.reader(StringIO(output), strict=True)
        self.assertEqual(next(rows), HEADER.split(","))
        with (ROOT / "data/glass/records.csv").open(
            encoding="utf-8", newline=""
        ) as records:
            catalog = {row["name"]: row for row in csv.DictReader(records)}
        tolerances = tuple(map(D, ("1e-10", "1e-10", "1e-10", "1e-6", "2e-9", "1e-9")))
        for design in ("crown", "achromat"):
            path = ROOT / "examples" / f"{design}.json"
            lens = json.loads(path.read_text(encoding="utf-8"), parse_float=D)
            self.assertEqual(tuple(w["value"] for w in lens["wavelengths"]), LINES)
            self.assertEqual(lens["object"]["beam_diameter"], 10)
            self.assertEqual(lens["surfaces"][0]["semi_diameter"], 5)
            with localcontext() as ctx:
                ctx.prec = 60
                by_line = [reference(lens, catalog, nm) for nm in LINES]
                d_line = by_line[1][0]
                for nm, (expected, low, high) in zip(LINES, by_line):
                    self.assertLess(abs(low - high), D("1e-20"))
                    if nm != LINES[1]:
                        # Freeze the d-line physical OPD, then convert to this line.
                        self.assertGreater(abs(expected[4] - d_line[3] / nm), D("0.01"))
                    previous = None
                    for rings in (8, 16, 32, 64):
                        row = next(rows)
                        self.assertEqual(len(row), 10)
                        self.assertEqual((row[0], int(row[2])), (design, rings))
                        self.assertLess(abs(D(row[1]) - nm), D("1e-10"), row)
                        values = tuple(map(D, row[3:]))
                        self.assertTrue(all(x.is_finite() for x in values), row)
                        for actual, target, tol in zip(
                            values[:-1], expected, tolerances
                        ):
                            self.assertLess(abs(actual - target), tol, row)
                        error = abs(values[-1] - high)
                        self.assertLess(error, D("1.2e-5") * (64 // rings) ** 2, row)
                        if previous is not None:
                            self.assertLess(
                                error, max(D("1e-9"), D("0.35") * previous), row
                            )
                        previous = error
        self.assertIsNone(next(rows, None))


if __name__ == "__main__":
    unittest.main()
