"""Offline checks for rapid_history's visible-frame acceptance rules."""
from itertools import count
from pathlib import Path
import importlib.util
import unittest
from unittest.mock import patch

MODULE = Path(__file__).with_name('measure-x11.py')
spec = importlib.util.spec_from_file_location('measure_x11', MODULE)
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


class FakeWindow:
    def __init__(self, fault=None):
        self.fault = fault
        self.clock = count(step=1000)
        self.mode = 'control'
        self.row = 0
        self.lens = 0
        self.plot = 0
        self.metric = 0
        self.status = 'CPU'
        self.fast_actions = 0

    def render(self, full):
        width, height = m.FRAME[2], m.FRAME[3] if full else m.FOOTER[3]
        buf = bytearray(width * height * 4)
        y = 1 if full else 0
        if full:
            buf[:275 * 4] = bytes([self.row]) * (275 * 4)

        def mark(x, value):
            buf[y * width * 4 + x * 4] = value

        mark(0, 20 if self.status == 'CPU' else 40)
        mark(100, self.lens)
        mark(500, self.plot)
        mark(1000, self.metric)
        return bytes(buf)

    def read(self, rect):
        if self.mode == 'rapid' and self.fast_actions == 4 and rect == m.FOOTER:
            self.status = 'CPU'
            self.plot = 4 + int(self.fault == 'wrong settled')
            self.metric = 0
            if self.fault == 'wrong final row':
                self.row = 1
        full = rect == m.FRAME
        return self.render(full)

    def apply(self, name):
        self.fast_actions += int(self.mode == 'rapid')
        self.lens += 1
        # Redo retains the rear selection. Insert selects the plane.
        self.row = {'insert': 1, 'undo': 2, 'redo': 3}[name]
        if self.mode == 'rapid':
            self.status = 'TRACE'
            if self.fault == 'wrong pending row' and name == 'redo':
                self.row = 1
            self.plot = int(self.fault == 'stale plot' and self.fast_actions == 1)
            if self.fault == 'premature completion' and self.fast_actions == 1:
                self.status = 'CPU'
                self.plot = 99
                self.metric = 1

    def click(self, *_):
        self.apply('insert')
        return next(self.clock)

    def key(self, *keys):
        self.apply('redo' if 'Shift_L' in keys else 'undo')
        return next(self.clock)

    def park(self):
        pass


class RapidHistoryTests(unittest.TestCase):
    def setUp(self):
        self.constants = m.FRAME, m.FOOTER, m.ROW
        m.FRAME, m.FOOTER, m.ROW = (0, 0, 1280, 36), (0, 1, 1280, 35), (0, 0, 275, 1)

    def tearDown(self):
        m.FRAME, m.FOOTER, m.ROW = self.constants

    def run_case(self, fault=None):
        w = FakeWindow(fault)
        t = m.Trial(w, Path.cwd())
        t.ready, prior = m.footer(w.read(m.FOOTER))

        def control(name, old, trigger):
            trigger()
            w.status = 'TRACE'
            sample = w.read(m.FOOTER)
            busy, _ = m.footer(sample)
            t.samples[busy, old] = sample
            events = [] if fault == 'no calibration' else [[0, busy, old]]
            t.actions.append(dict(name=name, events=events))
            w.status = 'CPU'
            w.plot += 1
            w.metric = int(w.row in (1, 3))
            return m.footer(w.read(m.FOOTER))[1]

        def reopen(_name, _prior):
            w.mode, w.row, w.lens, w.plot, w.metric, w.status = 'rapid', 0, 0, 0, 0, 'CPU'
            return m.footer(w.read(m.FOOTER))[1]

        t.trace = control
        t.open_dense = reopen
        t.capture = lambda *_args, **_kwargs: None
        with patch.object(m, 'sleep'), patch.object(m, 'elapsed', lambda start: next(w.clock) - start):
            t.rapid_history(prior)
        return next(a for a in t.actions if a['name'] == 'rapid-history')

    def test_valid_sequence(self):
        result = self.run_case()
        self.assertEqual(result['state'], 'verified')
        self.assertEqual([x['action'] for x in result['observations']], ['insert', 'undo', 'redo', 'restore'])

    def test_unobserved_calibration(self):
        result = self.run_case('no calibration')
        self.assertEqual(result['state'], 'no calibration interval')

    def test_premature_completion(self):
        result = self.run_case('premature completion')
        self.assertEqual(result['state'], 'result arrived during history')

    def test_stale_plot_revision(self):
        with self.assertRaisesRegex(RuntimeError, 'Displayed plot revision or metrics changed'):
            self.run_case('stale plot')

    def test_wrong_settled_image(self):
        with self.assertRaisesRegex(RuntimeError, 'Final revision or result differs'):
            self.run_case('wrong settled')

    def test_wrong_pending_selection(self):
        with self.assertRaisesRegex(RuntimeError, 'Timed out waiting for redo'):
            self.run_case('wrong pending row')

    def test_correct_footer_with_wrong_restored_grid(self):
        with self.assertRaisesRegex(RuntimeError, 'Restored frame differs'):
            self.run_case('wrong final row')


if __name__ == '__main__':
    unittest.main()
