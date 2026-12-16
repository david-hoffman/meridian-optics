"""Damage the independent records and CLI-shaped copies on purpose."""
import csv
from io import StringIO
from math import nextafter, sqrt
import unittest

import trace_differences as diff
import trace_reference


def changed(data, *indices, **cells):
    """Replace named cells in selected records. Row 0 is the CSV header."""
    records = data.splitlines(keepends=True)
    columns = records[0].decode().strip().split(',')
    for index in indices or (1,):
        row = records[index].decode().rstrip('\n').split(',')
        for column, value in cells.items():
            row[columns.index(column)] = str(value)
        records[index] = (','.join(row) + '\n').encode()
    return b''.join(records)


class TraceDifferences(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Keep the corruption tests independent of any particular Rust build.
        csvfile = StringIO()
        writer = csv.DictWriter(csvfile, trace_reference.COLUMNS, lineterminator='\n')
        writer.writeheader()
        writer.writerows(trace_reference.rows())
        cls.frozen = csvfile.getvalue().encode('ascii')
        header, *records = cls.frozen.splitlines(keepends=True)
        blocks = {case: [header.split(b',', 1)[1]] for case in diff.CASES}
        for record in records:
            case, ray = record.split(b',', 1)
            blocks[case.decode()].append(ray)
        cls.observed = {case: b''.join(lines) for case, lines in blocks.items()}

    def test_signed_boundary_worst_tie_and_replay(self):
        # The first azimuth has target y=0 in every ring. Opposite signs tie.
        source = changed(self.observed['crown'], 1, target_y_m=-1e-12)
        source = changed(source, 17, target_y_m=1e-12)
        data, cases = diff.compare(self.frozen, dict(self.observed, crown=source))
        self.assertEqual(diff.summarize(self.frozen, data), cases)
        self.assertEqual(data.count(b'\n'), 13007)
        values = list(csv.DictReader(StringIO(data.decode('ascii'))))
        self.assertEqual(values[0]['d_target_y_m'], '-1e-12')
        self.assertEqual(values[16]['d_target_y_m'], '1e-12')
        self.assertEqual(values[-1]['d_sensor_x_m'], '')
        result = cases['crown']['errors']['target_y_m']
        self.assertEqual(result['count'], 6408)
        self.assertEqual(result['signed_worst_m'], -1e-12)
        self.assertEqual(result['max_abs_m'], 1e-12)
        self.assertEqual(result['worst'], [0, 0, 'area', 0])
        self.assertAlmostEqual(result['rms_m'], 1e-12 * sqrt(2 / 6408), delta=1e-28)
        self.assertEqual(cases['singular']['status_counts'], {'aim_singular': 38})
        self.assertNotIn('sensor_x_m', cases['blocked']['errors'])
        for cells in [dict(kind='chief'), dict(d_target_y_m='nan'), dict(d_fan_y_m=0),
                      dict(d_sensor_x_m=''), dict(d_target_y_m=1.1e-12)]:
            with self.subTest(cells=cells), self.assertRaises(ValueError):
                diff.summarize(self.frozen, changed(data, **cells))

    def test_wrong_coordinates_and_classifications(self):
        for key, value in [('field', 1), ('line', 1), ('kind', 'fan'), ('ray_id', 1),
                           ('status', 'clipped'), ('failed_surface', 'rear'), ('weight', 0),
                           ('target_y_m', nextafter(1e-12, 2.0)), ('target_x_m', 'NaN'),
                           ('sensor_x_m', 'Infinity'), ('sensor_y_m', ''), ('fan_y_m', 0),
                           ('sensor_x_m', '1e-999'), ('sensor_y_m', '0_1')]:
            with self.subTest(key=key, value=value), self.assertRaisesRegex(ValueError, 'crown.*' + key):
                bad = changed(self.observed['crown'], **{key: value})
                diff.compare(self.frozen, dict(self.observed, crown=bad))
        for cells in [dict(status='aim_trace_miss'), dict(failed_surface='rear'), dict(sensor_x_m=0)]:
            with self.subTest(cells=cells), self.assertRaisesRegex(ValueError, 'blocked'):
                bad = changed(self.observed['blocked'], **cells)
                diff.compare(self.frozen, dict(self.observed, blocked=bad))

    def test_keys_and_shape(self):
        rows = self.observed['crown'].splitlines(keepends=True)
        for replacement in [[], [rows[1], rows[1]], [rows[2], rows[1]], [b'\n'],
                            [rows[1][:-2] + b'\n'], [rows[1][:-1] + b',\n']]:
            with self.subTest(rows=replacement), self.assertRaises(ValueError):
                bad = b''.join([rows[0], *replacement, *rows[3:]])
                diff.compare(self.frozen, dict(self.observed, crown=bad))
        for bad in [dict(self.observed, crown=b'bad\n'), dict(self.observed, unknown=b''),
                    {k: v for k, v in self.observed.items() if k != 'tir'}]:
            with self.assertRaises(ValueError):
                diff.compare(self.frozen, bad)
        last = self.observed['singular'].splitlines(keepends=True)
        for ending in [last[:-1], last + last[-1:]]:
            with self.assertRaisesRegex(ValueError, 'singular'):
                diff.compare(self.frozen, dict(self.observed, singular=b''.join(ending)))
        # Even two agreeing but corrupt tables are insufficient.
        for cells in [dict(ray_id=1), dict(weight=0), dict(sensor_x_m='')]:
            with self.subTest(cells=cells), self.assertRaises(ValueError):
                bad = changed(self.observed['crown'], **cells)
                diff.compare(changed(self.frozen, **cells), dict(self.observed, crown=bad))

    def test_signed_mirror(self):
        # Both rays pass separately, but y(+3°) + y(-3°) exceeds the budget.
        pair = (1, 1 + 2 * 3 * 534)
        bad = changed(self.observed['crown'], *pair, target_y_m=8e-13)
        with self.assertRaisesRegex(ValueError, 'mirror target_y_m'):
            diff.compare(self.frozen, dict(self.observed, crown=bad))
        archive, _ = diff.compare(self.frozen, self.observed)
        with self.assertRaisesRegex(ValueError, 'mirror target_y_m'):
            diff.summarize(self.frozen, changed(archive, *pair, d_target_y_m=8e-13))

    def test_blocked_in_air_cannot_have_total_internal_reflection(self):
        # Alter both traces consistently. The archived deltas still have the
        # right shape because neither loss mode has a sensor intercept.
        cells = dict(status='total_internal_reflection', failed_surface='rear')
        bad = changed(self.observed['blocked'], **cells)
        frozen = changed(self.frozen, 1 + 2 * 6408, **cells)
        with self.assertRaisesRegex(ValueError, 'blocked.*status'):
            diff.compare(frozen, dict(self.observed, blocked=bad))
        archive, _ = diff.compare(self.frozen, self.observed)
        with self.assertRaisesRegex(ValueError, 'blocked.*status'):
            diff.summarize(frozen, archive)
