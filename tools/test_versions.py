"""U31. Keep both pupil conventions observable through saved CLI inputs."""
from decimal import localcontext
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from version_reference import reference

ROOT = Path(__file__).resolve().parents[1]


class PupilVersions(unittest.TestCase):
    def test_sampling_at_launch_and_at_the_stop(self):
        for minor in (0, 1):
            for stop, clear in (("front", 10), ("rear", 10), ("front", 4)):
                with self.subTest(minor=minor, stop=stop, clear=clear), TemporaryDirectory() as d:
                    design = json.loads((ROOT / "examples/singlet.json").read_text())
                    design["stop"] = stop
                    design["surfaces"][0]["semi_diameter"] = clear
                    if minor:
                        design["schema"]["minor"] = 1
                        design["object"]["kind"] = "infinite_fields"
                        design["imaging"] = {
                            "fields": [{"angle_deg": 0, "weight": 1}], "reference_line": 0,
                        }
                    path, dest = Path(d) / "lens.json", Path(d) / "export"
                    original = json.dumps(design).encode("utf-8")
                    path.write_bytes(original)
                    run = subprocess.run(
                        ["cargo", "run", "--locked", "--quiet", "-p", "meridian-cli",
                         "--", "analyze", path, "--out", dest],
                        cwd=ROOT, capture_output=True, text=True,
                    )
                    self.assertEqual(path.read_bytes(), original)
                    if minor and clear == 4:
                        self.assertNotEqual(run.returncode, 0)
                        self.assertIn("illuminated disk exceeds the stop aperture", run.stderr)
                        self.assertFalse(dest.exists())
                        continue
                    self.assertEqual(run.returncode, 0, run.stderr)
                    saved = json.loads((dest / "prescription.json").read_text())
                    self.assertEqual(saved, design)
                    report = json.loads((dest / "summary.json").read_text())
                    spot = report["fields"][0]["combined"] if minor else report["spot"]
                    with localcontext() as ctx:
                        ctx.prec = 70
                        count, rms_um, _, _ = reference(minor == 1 and stop == "rear", clear)
                    self.assertEqual(spot["transmitted"], count)
                    self.assertAlmostEqual(spot["current"]["rms_radius_m"] * 1e6,
                                           float(rms_um), delta=1e-8)
