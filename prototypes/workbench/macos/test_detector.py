"""U106, U109 and U112. Negative controls for the native probe reports."""
from contextlib import redirect_stdout
from io import StringIO
import runpy
import unittest

from smoke import (ROOT, check_detector, check_history_report, check_readback,
                   check_project_path_copies, check_project_path_report)


MERIDIAN = runpy.run_path(str(ROOT.parents[1] / 'tools/long_prescription.py'))['meridian']
# Observed Linux 1280 × 820 report. Other layouts produce different gaps.
REPORT = """U106 preview 48.584360554699536 13.421241990668
U106 escape 49.152542372881356 39.262813488362
U106 preview 48.811633281972263 18.514224677837
U106 commit 48.811633281972263 18.514224677837
U106 undo 49.152542372881356 39.262813488362"""


class DetectorReport(unittest.TestCase):
    def test_observed_motion(self):
        with redirect_stdout(StringIO()):
            check_detector(REPORT, MERIDIAN)

    def test_incomplete_or_duplicate_states(self):
        for text in (REPORT.split('\n', 1)[1], REPORT + '\n' + REPORT):
            with self.assertRaisesRegex(RuntimeError, 'detector events'):
                check_detector(text, MERIDIAN)

    def test_previous_result_mislabeled_as_current(self):
        with self.assertRaisesRegex(RuntimeError, 'RMS differs at commit'):
            check_detector(REPORT.replace('18.514224677837\nU106 undo',
                                          '39.262813488362\nU106 undo'), MERIDIAN)

    def test_commit_does_not_match_the_preview(self):
        # Each optical result remains right for its own gap.
        rows = REPORT.splitlines()
        rows[3] = rows[0].replace('preview', 'commit')
        with self.assertRaisesRegex(RuntimeError, 'matching commit'):
            check_detector('\n'.join(rows), MERIDIAN)

    def test_mixed_layouts(self):
        # First preview from the short window. Its RMS is correct, but
        # the two displacements cannot come from the same fitted layout.
        rows = REPORT.splitlines()
        rows[0] = 'U106 preview 48.088712585647315 39.896176033754'
        with self.assertRaisesRegex(RuntimeError, 'layout scale'):
            check_detector('\n'.join(rows), MERIDIAN)


class ReadbackReport(unittest.TestCase):
    def test_each_requested_read_has_one_ordered_result(self):
        row = 'U109 GL read={} size=1024x642 framebuffer=0 buffer=0x405 before=0x0 after=0x0 result=other'
        first, second = row.format(1), row.format(2)
        good = first + '\n' + second
        check_readback(good, 2)
        for bad in (first, good + '\n' + second, second + '\n' + first,
                    good.replace('read=2', 'read=1'), good.replace('other', 'unchanged-A5'),
                    good.replace('other', 'all-zero'), good.replace('before=0x0', 'before=0x501'),
                    good.replace('after=0x0', 'after=0x502')):
            with self.subTest(bad=bad), self.assertRaises(RuntimeError):
                check_readback(bad, 2)


class HistoryReport(unittest.TestCase):
    # Expected sequence for the Linux control at 1,280 × 820.
    report = """U112 lens=2 row=2 id=s3 plot=1
U112 Linux control Command-Z down and up
U112 lens=3 row=2 id=rear plot=1
U112 Linux control Shift-Command-Z down and up
U112 lens=4 row=3 id=rear plot=1
U112 Linux control Command-Z down and up
U112 lens=5 row=2 id=rear plot=1
U112 settled lens=5 plot=5 rays=2048 rms_um=39.263
Workbench probe complete"""

    def test_history_report_rejects_wrong_backend_or_missing_key(self):
        check_history_report(self.report, 'Linux control')
        with self.assertRaises(RuntimeError):
            check_history_report(self.report, 'AppKit')
        with self.assertRaises(RuntimeError):
            check_history_report(self.report.replace('Shift-', ''), 'Linux control')

    def test_history_report_rejects_stale_or_incomplete_results(self):
        changes = [('row=3', 'row=2'), ('plot=1', 'plot=2'), ('plot=5', 'plot=1'),
                   ('39.263', '95.249'), ('Workbench probe complete', ''),
                   ('U112 lens=4', 'U112 unexpected\nU112 lens=4')]
        for before, after in changes:
            with self.subTest(before=before), self.assertRaises(RuntimeError):
                check_history_report(self.report.replace(before, after), 'Linux control')


class ProjectPathReport(unittest.TestCase):
    def report(self, backend, statuses=('local', 'local', 'local', 'local')):
        return '\n'.join([
            f'U122 {backend} source shown {statuses[0]}',
            f'U122 {backend} source resumed {statuses[1]}',
            f'U122 {backend} collision rejected',
            f'U122 {backend} copy shown {statuses[2]}',
            f'U122 {backend} copy resumed {statuses[3]}',
        ])

    def test_report_accepts_local_and_independent_appkit_statuses(self):
        check_project_path_report(self.report('Linux control'), 'Linux control')
        check_project_path_report(self.report(
            'AppKit', ('focused', 'not-key', 'not-key', 'focused')), 'AppKit')

    def test_report_rejects_wrong_backend_missing_duplicate_stale_and_order(self):
        valid = self.report('Linux control').splitlines()
        cases = [
            ('\n'.join(valid), 'AppKit'),
            ('\n'.join(valid[:-1]), 'Linux control'),
            ('\n'.join(valid + [valid[-1]]), 'Linux control'),
            ('\n'.join(valid[:1] + ['U122 Linux control source resumed focused'] + valid[2:]),
             'Linux control'),
            ('\n'.join([valid[1], valid[0], *valid[2:]]), 'Linux control'),
            ('\n'.join(valid).replace('collision rejected', 'collision accepted'), 'Linux control'),
            (self.report('AppKit', ('local', 'focused', 'focused', 'not-key')), 'AppKit'),
        ]
        for report, backend in cases:
            with self.subTest(report=report, backend=backend), self.assertRaises(RuntimeError):
                check_project_path_report(report, backend)

    def test_copy_files_are_regular_distinct_and_byte_exact(self):
        import os
        import tempfile
        from pathlib import Path

        with tempfile.TemporaryDirectory() as temporary:
            work = Path(temporary)
            (work / 'Set 2').mkdir()
            reference = work / 'Long copy.json'
            first = work / 'Lens光学.json'
            second = work / 'Set 2' / 'Lens光学.json'
            for path in (reference, first, second):
                path.write_bytes(b'{"gap": 48.93712567890123}')
            check_project_path_copies(work)

            second.write_bytes(b'{"gap": 48.93712567890124}')
            with self.assertRaisesRegex(RuntimeError, 'bytes differ'):
                check_project_path_copies(work)
            second.unlink()
            os.link(reference, second)
            with self.assertRaisesRegex(RuntimeError, 'distinct files'):
                check_project_path_copies(work)
            second.unlink()
            second.symlink_to(first)
            with self.assertRaisesRegex(RuntimeError, 'regular, non-symlink'):
                check_project_path_copies(work)


if __name__ == '__main__':
    unittest.main()
