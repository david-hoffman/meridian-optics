"""U91. Portable menu validation, without X11, D-Bus or an installation."""

import io
import os
import subprocess
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch

import xfce_menu as menu


OLD = 'Meridian Optics (local pilot 1)'
NEW = 'Meridian Optics (local pilot 2)'


class XfceMenu(unittest.TestCase):
    def test_multiple_or_stale_entries_block_launch(self):
        menu.verify_entries([menu.CONTROL, 'Other', NEW], NEW)
        for entries in ([], [OLD], [NEW, NEW], [OLD, NEW], [NEW, menu.CONTROL]):
            with self.subTest(entries=entries), self.assertRaises(RuntimeError):
                menu.verify_entries([menu.CONTROL, *entries], NEW)

    def test_removed_needs_open_menu_without_either_version(self):
        menu.verify_entries(['Science', menu.CONTROL], None)
        for entries in ([], ['Science'], [menu.CONTROL, OLD], [menu.CONTROL, NEW]):
            with self.subTest(entries=entries), self.assertRaises(RuntimeError):
                menu.verify_entries(entries, None)

    def test_only_one_visible_enabled_selection(self):
        target = (NEW, True, True)
        menu.check_selection([target], NEW)
        for selected in ([], [target, target], [(NEW, False, True)], [(NEW, True, False)],
                         [(OLD, True, True)], [target, ('Other', True, True)]):
            with self.subTest(selected=selected), self.assertRaises(RuntimeError):
                menu.check_selection(selected, NEW)

    @unittest.skipUnless(hasattr(os, 'pidfd_open') and os.geteuid() != 0, 'Linux user process')
    def test_failed_trial_closes_only_a_verified_process(self):
        with tempfile.TemporaryDirectory() as tmp, subprocess.Popen(['sleep', '60']) as child:
            root = Path(tmp)
            try:
                exe = root / menu.PILOT['EXE']
                exe.parent.mkdir(parents=True)
                exe.touch()
                with self.assertRaisesRegex(RuntimeError, 'Unexpected Xfce launch target'):
                    with menu.launched_process(root, child.pid):
                        self.fail('Mismatched executable accepted')
                self.assertIsNone(child.poll())
                with patch.dict(menu.PILOT, EXE=Path('/usr/bin/sleep')):
                    with self.assertRaisesRegex(ValueError, 'interrupted'):
                        with menu.launched_process(root, child.pid):
                            raise ValueError('interrupted')
                self.assertLess(child.wait(timeout=3), 0)
            finally:
                if child.poll() is None:
                    child.terminate()

    def test_explicit_prefix_mode_only(self):
        parse = menu.PILOT['parse']
        options = ['--prepared', 'new', '--previous-prepared', 'old']
        expected = (Path('old'), Path('new'), True)
        self.assertEqual(parse(options, with_menu=True), (expected, False))
        options.append('--xfce-menu')
        self.assertEqual(parse(options, with_menu=True), (expected, True))
        with patch('sys.stderr', io.StringIO()), self.assertRaises(SystemExit):
            parse(options, clean=True)


if __name__ == '__main__':
    unittest.main()
