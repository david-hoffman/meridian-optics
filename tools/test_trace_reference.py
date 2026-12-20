"""I16 independent traces. No Meridian binary or previously frozen data required."""
from collections import Counter, defaultdict
import csv
import json
from math import fsum, hypot, isfinite, radians, sqrt, tan
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from trace_reference import CASES, COLUMNS, freeze


class IndependentTraces(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(temp.cleanup)
        cls.path = Path(temp.name) / 'expected'
        freeze(cls.path)
        cls.groups = defaultdict(list)
        with (cls.path / 'reference.csv').open(encoding='utf-8', newline='') as src:
            reader = csv.DictReader(src)
            cls.columns = tuple(reader.fieldnames)
            for row in reader:
                cls.groups[row['case'], int(row['field']), int(row['line'])].append(row)

    def test_no_overwrite(self):
        old = (self.path / 'reference.csv').read_bytes()
        with self.assertRaises(FileExistsError):
            freeze(self.path)
        self.assertEqual((self.path / 'reference.csv').read_bytes(), old)

    def test_incomplete_table_never_creates_destination(self):
        dest = self.path.parent / 'incomplete'
        with patch('trace_reference.rows', return_value=[]), self.assertRaises(ValueError):
            freeze(dest)
        self.assertFalse(dest.exists())

    def test_schema_order_weights_and_missingness(self):
        self.assertEqual(self.columns, COLUMNS)
        expected = [(c, f, line) for c in ('crown', 'achromat') for f in range(4) for line in range(3)]
        expected.extend((c, 0, 0) for c in ('blocked', 'vignetted', 'mixed', 'tir', 'singular'))
        self.assertEqual(list(self.groups), expected)
        self.assertEqual(sum(map(len, self.groups.values())), 13006)
        for (case, _, _), rows in self.groups.items():
            n = 512 if case in CASES[:2] else 16
            self.assertEqual([r['kind'] for r in rows], ['area']*n + ['chief'] + ['fan']*21)
            for i, row in enumerate(rows):
                self.assertEqual(row['ray_id'], str(i))
                self.assertEqual(float(row['weight']), 1/n if i < n else 0)
                hit = row['status'] == 'transmitted'
                fan = hit and i > n and rows[n]['status'] == 'transmitted'
                for key in ('target_x_m', 'target_y_m', 'sensor_x_m', 'sensor_y_m', 'fan_y_m'):
                    present = key.startswith('target') or (fan if key == 'fan_y_m' else hit)
                    if present:
                        self.assertTrue(isfinite(float(row[key])))
                    else:
                        self.assertEqual(row[key], '')
                if fan:
                    self.near(row['fan_y_m'], float(row['sensor_y_m']) - float(rows[n]['sensor_y_m']))

    def near(self, a, b):
        self.assertAlmostEqual(float(a), float(b), delta=1e-12)

    def test_mirrored_fields(self):
        for case in ('crown', 'achromat'):
            centers = [[], []]
            for line in range(3):
                minus, plus = (self.groups[case, f, line] for f in (0, 2))
                for i, a in enumerate(minus):
                    if i < 512:
                        # Preserve the annulus and negate its azimuth.
                        j = 16*(i//16) + (-i) % 16
                    elif i == 512:
                        j = i
                    else:
                        j = 513 + (533 - i)
                    b = plus[j]
                    for prefix in ('target', 'sensor'):
                        self.near(a[prefix + '_x_m'], b[prefix + '_x_m'])
                        self.near(a[prefix + '_y_m'], -float(b[prefix + '_y_m']))
                    if i > 512:
                        self.near(a['fan_y_m'], -float(b['fan_y_m']))
                for means, rays in zip(centers, (minus, plus)):
                    means.append(fsum(float(r['sensor_y_m']) for r in rays[:512]) / 512)
            low, high = (fsum((f, 2*d, c))/4 for f, d, c in centers)
            self.assertLess(low, 0)
            self.near(low, -high)
            for a, b in zip(*centers):
                self.near(a - low, -(b - high))

    def test_analytic_controls(self):
        counts = {
            'blocked': dict(clipped=16),
            'vignetted': dict(clipped=11, transmitted=5),
            'mixed': dict(clipped=4, transmitted=4, aim_trace_miss=8),
            'tir': dict(total_internal_reflection=4, transmitted=12),
            'singular': dict(aim_singular=16),
        }
        surface = dict(transmitted='', clipped='front', aim_trace_miss='front',
                       total_internal_reflection='rear', aim_singular='')
        for case, expected in counts.items():
            spec = json.loads((self.path / (case + '.json')).read_text(encoding='utf-8'))
            self.assertEqual(spec['stop'], 'front' if case == 'tir' else 'rear')
            rows = self.groups[case, 0, 0]
            self.assertEqual(Counter(r['status'] for r in rows[:16]), expected)
            for row in rows:
                self.assertEqual(row['failed_surface'], surface[row['status']])
                x, y = float(row['target_x_m']), float(row['target_y_m'])
                if case in ('blocked', 'vignetted', 'mixed'):
                    angle = spec['imaging']['fields'][0]['angle_deg']
                    slope = tan(radians(angle))
                    y0 = y - 0.011*slope  # At the launch plane, z = −1 mm.
                    if case == 'mixed' and hypot(x, y) > 0.005:
                        self.assertEqual(row['status'], 'aim_trace_miss')
                    elif hypot(x, y0 + 0.001*slope) > 0.004:
                        self.assertEqual(row['status'], 'clipped')
                    else:
                        self.near(row['sensor_x_m'], x)
                        self.near(row['sensor_y_m'], y0 + 0.021*slope)
                if case == 'tir':
                    # Independent vector Snell projection in SI, including the axis.
                    nz = sqrt(1 - (hypot(x, y)/0.01)**2)
                    k = 1 - 1.5**2 * (1 - nz*nz)
                    if k < 0:
                        self.assertEqual(row['status'], 'total_internal_reflection')
                    else:
                        t = sqrt(k) - 1.5*nz
                        scale = 1 + t * (2 - nz)/(1.5 + t*nz)
                        self.near(row['sensor_x_m'], scale*x)
                        self.near(row['sensor_y_m'], scale*y)
