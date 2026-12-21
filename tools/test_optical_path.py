"""W17. Compare CPU optical paths with independent v1 segment chords."""
import csv
import gzip
from math import dist, fsum
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from achromat_reference import LINES, reference_v1
from trace_paths import KEY, _nodes

ROOT = Path(__file__).resolve().parents[1]
HEADER = (*KEY, "status", "failed_surface", "x_m", "y_m", "z_m", "opl_m")


def reference_arrival(ref, row):
    """Use Euclidean distances between independent intersections, in mm."""
    case = row["case"]
    if case in ("crown", "achromat"):
        line = tuple(LINES)[int(row["line"])]
        crown, flint = ref["indices_bk7_f2"][line]
        # Air to the stop, air to the front, glass(es), air to the sensor.
        indices = (1, 1, crown, 1) if case == "crown" else (1, 1, crown, flint, 1)
        z = ref["sensor_z_mm"]
    else:
        indices = (1, 1.5 if case == "tir" else 1, 1)
        z = 20
    x, y = float(row["sensor_x_m"]), float(row["sensor_y_m"])
    points = [node[3] for node in _nodes(ref, row)]
    points.append((1000*x, 1000*y, z))
    segments = zip(indices, points[:-1], points[1:], strict=True)
    return x, y, z * 1e-3, fsum(n * dist(a, b) for n, a, b in segments) * 1e-3


class OpticalPath(unittest.TestCase):
    def test_seven_prescriptions_against_independent_chords(self):
        ref = reference_v1()
        with tempfile.TemporaryDirectory(prefix="meridian-w17-") as temporary:
            output = Path(temporary).resolve() / "paths.csv"
            subprocess.run([
                "cargo", "test", "--offline", "--locked", "-p", "meridian-project",
                "--test", "optical_path", "--", "--ignored", "--exact", "collect_optical_paths",
            ], cwd=ROOT, env=dict(os.environ, MERIDIAN_OPTICAL_PATHS=str(output)),
                stdout=subprocess.DEVNULL, check=True)
            archive = ROOT / "data/validation/v1/reference.csv.gz"
            with gzip.open(archive, "rt", encoding="ascii", newline="") as frozen, \
                    output.open(encoding="ascii", newline="") as observed:
                records = csv.DictReader(observed, strict=True)
                self.assertEqual(records.fieldnames, list(HEADER))
                lengths, failed, unaimed = [], 0, 0
                for row, actual in zip(csv.DictReader(frozen), records, strict=True):
                    key = tuple(row[k] for k in HEADER[:7])
                    self.assertEqual(tuple(actual), HEADER)
                    self.assertEqual(tuple(actual[k] for k in HEADER[:7]), key)
                    if row["status"] != "transmitted":
                        self.assertTrue(all(actual[k] == "" for k in HEADER[7:]), key)
                        if row["status"].startswith("aim_"):
                            unaimed += 1
                        else:
                            failed += 1
                        continue
                    target = reference_arrival(ref, row)
                    for k, expected in zip(HEADER[7:], target, strict=True):
                        error = abs(float(actual[k]) - expected)
                        self.assertLessEqual(error, 1e-12, (key, k))
                        if k == "opl_m":
                            lengths.append(error)
        self.assertEqual((len(lengths), failed, unaimed), (12878, 74, 54))
        print(f"W17 checked 12,878 optical lengths, 74 failures and 54 unresolved aims. "
              f"Maximum optical length difference {max(lengths):.3e} m.")


if __name__ == "__main__":
    unittest.main()
