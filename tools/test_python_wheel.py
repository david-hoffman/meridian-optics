"""R01. Build and install offline, then compare the installed module to CLI exports."""

from array import array
from collections import Counter, defaultdict
import csv
import gzip
from hashlib import sha256
from io import StringIO
import math
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]


class Wheel(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        folder = TemporaryDirectory(prefix="meridian wheel ")
        cls.addClassCleanup(folder.cleanup)
        cls.folder = Path(folder.name)
        build = subprocess.check_output(
            [
                "cargo",
                "build",
                "-q",
                "--offline",
                "--locked",
                "--release",
                "--bin",
                "meridian",
                "--message-format=json",
            ],
            cwd=ROOT,
        )
        (cls.cli,) = [
            event["executable"]
            for event in map(json.loads, build.splitlines())
            if event.get("executable")
        ]
        env = cls.folder / "venv"
        subprocess.run([sys.executable, "-I", "-m", "venv", env], check=True)
        python = [env / "bin/python", "-I"]
        pip = [
            *python,
            "-m",
            "pip",
            "--isolated",
            "--disable-pip-version-check",
            "--no-cache-dir",
            "--quiet",
        ]
        flags = ["--no-index", "--no-deps"]
        subprocess.run(
            [*pip, "wheel", *flags, ROOT / "python"], cwd=cls.folder, check=True
        )
        (cls.wheel,) = cls.folder.glob("*.whl")
        subprocess.run([*pip, "install", *flags, cls.wheel], cwd=cls.folder, check=True)
        # Import from the installed wheel only, outside the source tree.
        path = subprocess.check_output(
            [*python, "-c", "import meridian_optics as m; print(m.__file__)"],
            cwd=cls.folder,
            text=True,
        ).strip()
        Path(path).resolve().relative_to(env.resolve())
        spec = spec_from_file_location("meridian_optics", path)
        cls.mo = module_from_spec(spec)
        spec.loader.exec_module(cls.mo)

    def test_source_only(self):
        with ZipFile(self.wheel) as archive:
            self.assertEqual(
                archive.read("meridian_optics.py"),
                (ROOT / "python/meridian_optics.py").read_bytes(),
            )
            (license_file,) = [p for p in archive.namelist() if p.endswith("/LICENSE")]
            self.assertEqual(
                archive.read(license_file), (ROOT / "LICENSE").read_bytes()
            )
            self.assertEqual(
                [p for p in archive.namelist() if ".dist-info/" not in p],
                ["meridian_optics.py"],
            )

    def test_singlet_export_all_slots_in_reverse(self):
        # Clip the rear surface. A failed ray must not shift the following slots.
        lens = json.loads((ROOT / "examples/singlet.json").read_bytes())
        lens["surfaces"][1]["semi_diameter"] = 4
        path, dest = self.folder / "clipped lens.json", self.folder / "export"
        path.write_text(json.dumps(lens), encoding="utf-8")
        subprocess.run(
            [self.cli, "analyze", path, "--out", dest],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        with (dest / "rays.csv").open(newline="", encoding="utf-8") as f:
            rows = list(csv.DictReader(f))[::-1]
        ids = [int(r["ray_id"]) for r in rows]
        xyz = [[float(r[f"launch_{axis}_m"]) for axis in "xyz"] for r in rows]
        report = self.mo.trace_batch(
            path, xyz, [(0, 0, 1)] * len(rows), ids=ids, executable=self.cli
        )
        self.assertEqual(len(rows), 2048)
        self.assertEqual(report["status"].count("transmitted"), 1392)
        self.assertEqual(report["ids"], ids)
        self.assertEqual(report["status"], [r["status"] for r in rows])
        self.assertEqual(
            report["failed_surface"], [r["failed_surface"] or None for r in rows]
        )
        for group, columns in [
            ("exit_m", ("exit_x_m", "exit_y_m", "exit_z_m")),
            ("exit_direction", ("dx", "dy", "dz")),
            ("sensor_m", ("sensor_x_m", "sensor_y_m")),
        ]:
            self.assertEqual(
                report[group],
                [
                    [float(r[k]) for k in columns] if r[columns[0]] else None
                    for r in rows
                ],
            )

    def test_achromat_skew_dispersion_and_failure_parity(self):
        path = ROOT / "examples/achromat.json"
        args = dict(
            ids=[5, 2**64 - 1, 5, 0],
            positions_m=[
                [0.001, 0.002, -0.001],
                [0.01, 0, -0.001],
                [0, 0, -0.001],
                [0, 0, -0.001],
            ],
            directions=[[0, 0.001, 1], [0, 0, 1], [0, 0, -1], [0, 0, 3]],
        )
        detectors = []
        for line, nm in enumerate((486.1327, 587.5618, 656.2725)):
            request = dict(args, line=line)
            direct = subprocess.check_output(
                [self.cli, "trace-batch", path], input=json.dumps(request).encode()
            )
            got = self.mo.trace_batch(path, **request, executable=self.cli)
            self.assertEqual(got, json.loads(direct))
            self.assertEqual(
                got["status"],
                ["transmitted", "clipped", "invalid_input", "transmitted"],
            )
            self.assertEqual(
                got["failed_surface"], [None, "aperture", "aperture", None]
            )
            self.assertEqual(got["ids"], args["ids"])
            self.assertAlmostEqual(got["wavelength_m"], nm * 1e-9, delta=1e-21)
            self.assertAlmostEqual(got["detector_z_m"], 0.10339, delta=1e-15)
            self.assertEqual(got["sensor_m"][1:], [None, None, [0, 0]])
            detectors.append(tuple(got["sensor_m"][0]))
        self.assertEqual(len(set(detectors)), 3)

    def test_release_rays(self):
        """R03. Explicit launches against the independent I16 detector archive."""
        archive = ROOT / "data/validation/v1"
        manifest = json.loads((archive / "manifest.json").read_bytes())
        raw = gzip.decompress((archive / "reference.csv.gz").read_bytes())
        self.assertEqual(
            sha256(raw).hexdigest(), manifest["uncompressed_sha256"]["reference.csv"]
        )
        batches = defaultdict(list)
        counts = Counter()
        for row in csv.DictReader(StringIO(raw.decode("ascii"))):
            # The CLI accepts incident rays, so the aiming-only failures
            # remain in the separate trace_evidence check.
            if row["status"].startswith("aim_"):
                counts["no_launch"] += 1
            else:
                batches[row["case"], int(row["line"])].append(row)

        worst = [0.0, 0.0]
        for (case, line), rows in batches.items():
            source = ROOT / "examples" if case in ("crown", "achromat") else archive
            path = source / f"{case}.json"
            lens = json.loads(path.read_bytes())
            self.assertEqual(lens["units"], {"length": "mm", "wavelength": "nm"})
            z = lens["object"]["launch_z"] * 1e-3
            # All upstream media in the launchable fixtures are air.
            stop = 0.0
            for surface in lens["surfaces"]:
                if surface["id"] == lens["stop"]:
                    break
                self.assertEqual(surface["medium"], {"kind": "constant", "index": 1})
                stop += surface["gap"] * 1e-3
            else:
                self.fail("Missing stop")
            ids, origins, directions = [], [], []
            rows.reverse()
            for row in rows:
                field = lens["imaging"]["fields"][int(row["field"])]
                angle = math.radians(field["angle_deg"])
                y = float(row["target_y_m"]) - (stop - z) * math.tan(angle)
                origins.append((float(row["target_x_m"]), y, z))
                directions.append((0, math.sin(angle), math.cos(angle)))
                ids.append(int(row["ray_id"]))
            result = self.mo.trace_batch(
                path, origins, directions, ids=ids, line=line, executable=self.cli
            )
            self.assertEqual(result["ids"], ids)
            for i, row in enumerate(rows):
                counts[row["status"]] += 1
                self.assertEqual(result["status"][i], row["status"])
                self.assertEqual(
                    result["failed_surface"][i], row["failed_surface"] or None
                )
                if row["status"] != "transmitted":
                    for key in ("sensor_m", "exit_m", "exit_direction"):
                        self.assertIsNone(result[key][i])
                    continue
                for j, axis in enumerate("xy"):
                    error = result["sensor_m"][i][j] - float(row[f"sensor_{axis}_m"])
                    self.assertLessEqual(abs(error), 1e-12, (case, line, i, axis))
                    if abs(error) > abs(worst[j]):
                        worst[j] = error
        self.assertEqual(
            counts,
            {
                "transmitted": 12878,
                "clipped": 66,
                "total_internal_reflection": 8,
                "no_launch": 54,
            },
        )
        print(
            "R03 signed worst detector differences (m)", worst, dict(counts), flush=True
        )

    def test_default_ids_and_typed_rows(self):
        hit = self.mo.trace_batch(
            ROOT / "examples/blank.json",
            [array("d", [0.001, -0.002, -0.001])],
            [array("i", [0, 0, 1])],
            executable=self.cli,
        )
        self.assertEqual(hit["ids"], [0])
        self.assertEqual(hit["sensor_m"], [[0.001, -0.002]])

    def test_no_partial_batch_for_bad_input(self):
        path = ROOT / "examples/singlet.json"
        one = [[0, 0, 1]]
        with self.assertRaisesRegex(self.mo.MeridianError, "equal length"):
            self.mo.trace_batch(path, one, [], executable=self.cli)
        with self.assertRaisesRegex(self.mo.MeridianError, "wavelength index"):
            self.mo.trace_batch(path, one, one, line=1, executable=self.cli)
        with self.assertRaises(ValueError):
            self.mo.trace_batch(path, one, [[0, 0, float("nan")]], executable=self.cli)


if __name__ == "__main__":
    unittest.main()
