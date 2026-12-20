"""Exercise the Linux accessibility reader without a running desktop."""

import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import unittest
from unittest.mock import Mock, patch


def interrupted(code=os.EX_TEMPFAIL):
    return subprocess.CalledProcessError(code, 'reader')


class SnapshotTests(unittest.TestCase):
    def setUp(self):
        script = Path(__file__).with_name('smoke-x11.py')
        self.verify = runpy.run_path(script)['verify_labels']
        self.reader = Mock()
        self.delay = Mock()
        self.verify.__globals__.update(AT_SPI_PYTHON='python3', command=self.reader,
                                       time=Mock(sleep=self.delay))
        self.complete = json.dumps([['Saved'], {'entry': [['Path', 'Lens']], 'cell': []}])

    def test_disappearing_child_discards_partial_results(self):
        gi = Mock()
        desktop = gi.repository.Atspi.get_desktop.return_value
        desktop.get_name.return_value = 'Saved'
        desktop.get_child_count.return_value = 1
        desktop.get_child_at_index.return_value = None
        with patch.dict(sys.modules, {'gi': gi, 'gi.repository': gi.repository}), \
                patch('builtins.print') as publish, self.assertRaises(SystemExit) as stop:
            self.verify.__globals__['read_labels']()
        self.assertEqual(stop.exception.code, os.EX_TEMPFAIL)
        publish.assert_not_called()

    def test_fresh_snapshot_after_two_interruptions(self):
        self.reader.side_effect = [interrupted(), interrupted(), self.complete]
        self.verify('Saved', entry=('Path', 'Lens'), absent=('Unsaved',))
        self.assertEqual(self.reader.call_count, 3)
        self.assertEqual(self.delay.call_count, 2)

    def test_persistent_interruption_fails(self):
        self.reader.side_effect = interrupted()
        with self.assertRaises(subprocess.CalledProcessError):
            self.verify('Saved')
        self.assertEqual(self.reader.call_count, 3)
        self.assertEqual(self.delay.call_count, 2)

    def test_no_retry_for_wrong_focus_stale_or_missing_labels(self):
        for expected, criteria in [('Saved', {'entry': ('Path', 'Other')}),
                                   ('Saved', {'absent': ('Saved',)}), ('Unsaved', {})]:
            with self.subTest(expected=expected, criteria=criteria):
                self.reader.reset_mock()
                self.reader.side_effect = [interrupted(), self.complete]
                with self.assertRaises(RuntimeError):
                    self.verify(expected, **criteria)
                self.assertEqual(self.reader.call_count, 2)

    def test_unrelated_reader_errors_propagate(self):
        for error in [interrupted(1), subprocess.TimeoutExpired('reader', 8)]:
            with self.subTest(error=error):
                self.reader.reset_mock()
                self.reader.side_effect = [error, self.complete]
                with self.assertRaises(type(error)):
                    self.verify('Saved')
                self.reader.assert_called_once()


if __name__ == '__main__':
    unittest.main()
