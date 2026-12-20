"""I16 probe contract and corruption checks, using three analytic rays."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import trace_paths as probe


# Axial launch through a matched R=5 mm front, clear radius 4 mm. At y=4.8
# the intercepted point is z=3.6 mm. At y=8 even the full sphere is missed.
REFERENCE = [
    'mixed,0,0,chief,16,0,0,0,transmitted,,0,0,',
    'mixed,0,0,fan,33,0,0,0.0048,clipped,front,,,',
    'mixed,0,0,fan,37,0,0,0.008,aim_trace_miss,front,,,',
]
OBSERVED = [
    'mixed,0,0,chief,16,launch,launched,,0,0,-0.001,0,0,1',
    'mixed,0,0,chief,16,front,transmitted,,0,0,0,0,0,1',
    'mixed,0,0,chief,16,rear,transmitted,,0,0,0.01,0,0,1',
    'mixed,0,0,fan,33,launch,launched,,0,0.0048,-0.001,0,0,1',
    'mixed,0,0,fan,33,front,clipped,front,0,0.0048,0.0036,,,',
    'mixed,0,0,fan,37,aim,aim_trace_miss,front,,,,,,',
]


class Paths(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name).resolve()
        self.source = self.path / 'reference.csv'
        self.observed = self.path / 'observed.csv'
        self.residuals = self.path / 'residuals.csv'
        rays = [dict(zip(probe.COLUMNS, line.split(','))) for line in REFERENCE]
        for stub in (patch.object(probe, 'rows', return_value=rays),
                     patch.object(probe, 'reference_v1')):
            stub.start()
            self.addCleanup(stub.stop)

    def test_isolated_opt_in(self):
        def run(command, *, cwd, env, check, stdout):
            self.assertIs(stdout, sys.stderr)
            self.assertTrue(check)
            self.assertEqual(cwd, probe.ROOT)
            self.assertEqual(env['MERIDIAN_PATH_PROBE'], str(self.path))
            self.assertEqual(command, ['cargo', 'test', '--locked', '--offline',
                                       '-p', 'meridian-project', '--test', 'trace_paths',
                                       '--', '--ignored', '--exact', 'collect_paths'])
            (self.path / 'observed-paths.csv').touch()

        with patch.object(probe.subprocess, 'run', side_effect=run) as cargo:
            self.assertEqual(probe.collect(self.path), self.path / 'observed-paths.csv')
            with self.assertRaises(FileExistsError):
                probe.collect(self.path)
            cargo.assert_called_once()

    def report(self, observations, reference=REFERENCE, residuals=None):
        self.source.write_text(','.join(probe.COLUMNS) + '\n' + '\n'.join(reference) + '\n')
        self.observed.write_text(','.join(probe.HEADER) + '\n' + '\n'.join(observations) + '\n')
        return probe.check(self.source, self.observed, residuals)

    def test_replay_and_exclusive_output(self):
        with self.assertRaises(ValueError):
            self.report(OBSERVED[:-1], residuals=self.residuals)
        self.assertFalse(self.residuals.exists())
        lines = OBSERVED.copy()
        lines[0] = lines[0].replace(',,0,0,', ',,0,-1e-12,')
        report = self.report(lines, residuals=self.residuals)
        self.assertEqual(probe.replay(self.source, self.residuals), report)
        text = self.residuals.read_text()
        self.assertEqual(text.splitlines()[1].split(',')[9], '-1e-12')
        with self.assertRaises(FileExistsError):
            self.report(OBSERVED, residuals=self.residuals)
        self.assertEqual(self.residuals.read_text(), text)
        link = self.path / 'link'
        link.symlink_to(self.path / 'missing')
        with self.assertRaises(FileExistsError):
            self.report(OBSERVED, residuals=link)
        self.assertFalse(link.exists())
        with self.assertRaises(ValueError):
            probe.replay(self.source, self.observed)

    def test_replay_recomputes_signed_statistics(self):
        report = self.report(OBSERVED, residuals=self.residuals)
        lines = self.residuals.read_text().splitlines()
        header, first, *rest = lines
        fields = first.split(',')
        fields[12] = '-8e-13'
        changed = [header, ','.join(fields), *rest]
        self.residuals.write_text('\n'.join(changed) + '\n')
        replay = probe.replay(self.source, self.residuals)
        self.assertNotEqual(replay, report)
        group = replay['nodes']['mixed']['launch']['direction']
        self.assertEqual(group['signed_worst'], -8e-13)
        self.assertEqual(group['worst'], [0, 0, 'chief', 16, 'y'])
        self.assertAlmostEqual(group['rms'], 8e-13 / 6**0.5, delta=1e-27)

    def test_signed_worst_terminal_and_omission(self):
        lines = OBSERVED.copy()
        lines[0] = lines[0].replace(',,0,0,', ',,0,-1e-12,')
        result = self.report(lines)
        self.assertEqual((result['solved'], result['surface_hits'], result['terminal_hits']),
                         (2, 3, 1))
        self.assertEqual(result['omitted'], {'aim_trace_miss': 1})
        nodes = result['nodes']['mixed']
        self.assertNotIn('position_m', nodes['aim'])
        self.assertEqual(nodes['front']['direction']['components'], 3)
        point = nodes['launch']['position_m']
        self.assertEqual(point['worst'], [0, 0, 'chief', 16, 'y'])
        self.assertEqual(point['signed_worst'], -1e-12)
        self.assertAlmostEqual(point['rms'], 1e-12 / 6**0.5, delta=1e-27)

    def test_corruptions_rejected(self):
        self.report(OBSERVED, residuals=self.residuals)
        header, *deltas = self.residuals.read_text().splitlines()

        def reject(records, replay):
            with self.assertRaises(ValueError):
                if replay:
                    self.residuals.write_text(header + '\n' + '\n'.join(records) + '\n')
                    probe.replay(self.source, self.residuals)
                else:
                    self.report(records)

        for index, column, text in [
            (0, 4, '17'), (0, 8, '-1.001e-12'), (0, 12, '1e-999'), (0, 11, 'NaN'),
            (1, 5, 'rear'), (2, 11, '-2e-12'), (2, 13, ''), (3, 10, 'inf'),
            (4, 6, 'transmitted'), (4, 7, 'rear'), (4, 10, '0.003'), (4, 13, '1'),
            (5, 5, 'launch'), (5, 8, '0'),
        ]:
            for replay, original in [(False, OBSERVED), (True, deltas)]:
                lines = original.copy()
                fields = lines[index].split(',')
                fields[column] = text
                lines[index] = ','.join(fields)
                with self.subTest(index=index, column=column, replay=replay):
                    reject(lines, replay)
        for replay, lines in [(False, OBSERVED), (True, deltas)]:
            reject(lines[1:], replay)
            reject(lines[:-1], replay)
            reject(lines + lines[-1:], replay)
        with self.assertRaises(ValueError):
            self.report(OBSERVED, REFERENCE[:-1])
