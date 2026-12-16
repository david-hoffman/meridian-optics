"""U36. Exercise the entire 200-interface path and two detector settings."""
import unittest

from long_prescription import EDITED, INITIAL, check


class LongPrescription(unittest.TestCase):
    def test_detector_edit_preserves_optics(self):
        original, gap, minimum = check(INITIAL)
        changed, after_gap, after_minimum = check(EDITED)
        self.assertEqual((gap, minimum), (after_gap, after_minimum))
        self.assertEqual(f"{original:.6f}", "2.463197")
        self.assertEqual(f"{changed:.6f}", "3.768847")
        self.assertEqual(f"{gap:.6f}", "49.069174")
        self.assertEqual(f"{minimum:.6f}", "0.821259")
