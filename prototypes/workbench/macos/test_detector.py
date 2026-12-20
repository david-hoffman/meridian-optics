"""U106. Negative controls for the native detector report."""
from contextlib import redirect_stdout
from io import StringIO
import runpy
import unittest

from smoke import ROOT, check_detector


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


if __name__ == '__main__':
    unittest.main()
