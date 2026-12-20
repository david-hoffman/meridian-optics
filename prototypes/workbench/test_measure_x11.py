"""U102. Exercise the native trial's polling and race handling without X11."""
import importlib.util
from contextlib import redirect_stdout
from io import StringIO
from itertools import count
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('measure_x11', Path(__file__).with_name('measure-x11.py'))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


class FakeWindow:
    """Render only the signals used in the real frame and footer checks."""
    def __init__(self, fault):
        self.fault = fault
        self.clock = count(step=1000)
        self.dark = self.busy = self.changed = False
        self.revision = self.inserts = self.frames = 0

    def finish(self):
        self.revision += 1
        self.busy = False
        self.changed = True

    def click(self, *_):
        self.inserts += 1
        self.busy = True
        self.frames = 0
        if self.fault == 'fast calibration':
            self.finish()
        return next(self.clock)

    def key(self, *keys):
        if keys[-1] == 'd':
            self.dark = not self.dark
            if self.busy and self.fault == 'early result':
                self.finish()
        else:
            assert keys[-1] == 'z'
            self.changed = False
            self.revision += 1
        return next(self.clock)

    def park(self):
        pass

    def read(self, rect):
        if rect == m.ROW:
            return b'row'
        footer = bytearray(m.FOOTER[2] * m.FOOTER[3] * 4)
        footer[:2] = bytes([self.dark, self.busy])
        footer[930*4] = self.revision
        footer[1020*4] = self.changed
        if rect == m.FOOTER:
            # Calibration sees one tracing frame before the current result.
            if self.busy and self.inserts <= 2:
                self.finish()
            return bytes(footer)

        assert rect == m.FRAME and self.busy
        self.frames += 1
        dark = self.dark and self.fault != 'light background'
        if self.dark and self.fault == 'wrong revision':
            footer[930*4] += 1
        if self.frames == 3 and self.fault == 'changed footer':
            footer[500*4] += 1  # Outside both calibrated regions.
        frame = bytearray(m.FRAME[2] * m.FRAME[3] * 4)
        offset = (166*m.FRAME[2] + 2)*4
        frame[offset:offset+3] = bytes([20 if dark else 240])*3
        frame[-len(footer):] = footer
        if self.frames == 3 or (self.dark and self.fault in ('light background', 'wrong revision')):
            self.finish()
        return bytes(frame)


class DuringTraceTests(unittest.TestCase):
    def run_trial(self, fault=None):
        w = FakeWindow(fault)
        t = m.Trial(w, Path.cwd())
        t.ready, prior = m.footer(w.read(m.FOOTER))
        with (redirect_stdout(StringIO()), patch.object(m, 'sleep'), patch.object(t, 'capture'),
              patch.object(m, 'elapsed', lambda start: next(w.clock) - start)):
            t.during_trace(prior)
        return [a for a in t.actions if a['name'] == 'during-trace']

    def test_three_pairs(self):
        trials = self.run_trial()
        self.assertEqual(len(trials), 3)
        for trial in trials:
            self.assertEqual(trial['state'], 'verified')
            self.assertEqual([o['palette'] for o in trial['observations']],
                             ['light', 'dark', 'light'])

    def test_result_wins_before_dark_frame(self):
        for fault in ('early result', 'light background', 'wrong revision'):
            with self.subTest(fault=fault):
                trial, = self.run_trial(fault)
                self.assertEqual(trial['state'], 'result arrived before all three frames')
                self.assertEqual(len(trial['observations']), 1)

    def test_no_calibration(self):
        trial, = self.run_trial('fast calibration')
        self.assertEqual(trial['state'], 'no calibration interval')

    def test_return_to_same_footer(self):
        with self.assertRaisesRegex(RuntimeError, 'changed the tracing footer'):
            self.run_trial('changed footer')


if __name__ == '__main__':
    unittest.main()
