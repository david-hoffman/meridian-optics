"""U31. Keep both pupil conventions observable through saved CLI inputs."""
import csv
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

    def test_checked_copy_reproduces_all_common_area_rays(self):
        # Verify publication and reloading through the public CLI. The study
        # adds a chief and a fan. Neither participates in this comparison.
        for rear in (10, 4):
            with self.subTest(rear=rear), TemporaryDirectory() as d:
                folder = Path(d)
                source, copy = folder / 'source.json', folder / 'study.json'
                p = json.loads((ROOT / 'examples/singlet.json').read_bytes())
                p['surfaces'][1]['semi_diameter'] = rear
                original = json.dumps(p, indent=3).encode()
                source.write_bytes(original)
                cli = ['cargo', 'run', '--locked', '--quiet', '-p', 'meridian-cli', '--']
                subprocess.run([*cli, 'study-copy', source, '--out', copy], cwd=ROOT,
                               check=True, stdout=subprocess.DEVNULL)

                def analyze(path):
                    dest = folder / path.stem
                    subprocess.run([*cli, 'analyze', path, '--out', dest], cwd=ROOT,
                                   check=True, stdout=subprocess.DEVNULL)
                    with (dest / 'rays.csv').open(newline='', encoding='utf-8') as f:
                        return list(csv.DictReader(f)), json.loads((dest / 'summary.json').read_bytes())

                baseline, before = analyze(source)
                records, after = analyze(copy)
                self.assertEqual(source.read_bytes(), original)
                self.assertEqual(len(records), 2048 + 1 + 21)
                area = [r for r in records if r['kind'] == 'area']
                self.assertEqual(len(area), 2048)
                for a, b in zip(baseline, area, strict=True):
                    for key in ('ray_id', 'weight', 'status', 'failed_surface', 'sensor_x_m', 'sensor_y_m'):
                        self.assertEqual(a[key], b[key], (a['ray_id'], key))
                    for axis in 'xy':
                        self.assertEqual(a[f'launch_{axis}_m'], b[f'target_{axis}_m'])
                with localcontext() as ctx:
                    ctx.prec = 70
                    hits, rms_um, _, _ = reference(False, 10, rear_clear=rear)
                for spot in (before['spot'], after['fields'][0]['combined']):
                    self.assertEqual(spot['transmitted'], hits)
                    self.assertAlmostEqual(spot['current']['rms_radius_m'] * 1e6,
                                           float(rms_um), delta=1e-8)
