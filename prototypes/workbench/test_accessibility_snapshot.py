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

    def read_removed_node(self, domain, code, message, node_path):
        class ReaderError(Exception):
            pass

        error = ReaderError(message)
        error.domain, error.code, error.message = domain, code, message
        gi = Mock()
        gi.repository.GLib.Error = ReaderError
        atspi = gi.repository.Atspi
        desktop = atspi.get_desktop.return_value
        desktop.get_name.return_value = 'Saved'
        desktop.get_child_count.return_value = 2
        focused = Mock()
        focused.get_name.return_value = 'Path'
        focused.get_description.return_value = 'Lens'
        focused.get_role.return_value = atspi.Role.ENTRY
        focused.get_state_set.return_value.contains.return_value = True
        focused.get_child_count.return_value = 0
        removed = Mock(path=node_path)
        removed.get_name.return_value = 'Open project'
        removed.get_role.side_effect = error
        desktop.get_child_at_index.side_effect = [focused, removed]
        with patch.dict(sys.modules, {'gi': gi, 'gi.repository': gi.repository}), \
                patch('builtins.print') as publish:
            try:
                self.verify.__globals__['read_labels']()
            except (SystemExit, ReaderError) as result:
                publish.assert_not_called()
                return result
        self.fail('An incomplete snapshot was published')

    def test_unknown_role_object_discards_labels_and_focus(self):
        path = '/org/a11y/atspi/accessible/0/8771963036106298870'
        for message in (path, f"Unknown object '{path}'"):
            with self.subTest(message=message):
                result = self.read_removed_node('atspi_error', 1, message, path)
                self.assertIsInstance(result, SystemExit)
                self.assertEqual(result.code, os.EX_TEMPFAIL)

    def test_other_bus_errors_are_not_retried(self):
        path = '/org/a11y/atspi/accessible/0/42'
        for domain, code, message, node in [
                ('g-io-error-quark', 1, path, path),
                ('atspi_error', 2, path, path),
                ('atspi_error', 1, 'Timeout', path),
                ('atspi_error', 1, path, path + '0'),
                ('atspi_error', 1, f"Unknown object '{path}'", path + '0'),
                ('atspi_error', 1, '/org/a11y/atspi/cache', '/org/a11y/atspi/cache')]:
            with self.subTest(message=message, node=node):
                result = self.read_removed_node(domain, code, message, node)
                self.assertIsInstance(result, Exception)
                self.assertEqual(str(result), message)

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
