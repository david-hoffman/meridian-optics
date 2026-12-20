"""Negative controls for the split budget, root order and reference checks."""
import unittest
from contextlib import redirect_stdout
from io import StringIO

from check_asphere import bits, check, fixtures, reachable


class SearchEvidence(unittest.TestCase):
    def test_reject_impossible_or_late_pending_interval(self):
        end = bits(1.)
        self.assertTrue(reachable(0, end, 0))
        self.assertTrue(reachable(0, bits(.5), 1))
        self.assertFalse(reachable(0, bits(.5), 2))
        self.assertFalse(reachable(0, bits(.5), 0))
        self.assertFalse(reachable(bits(.3), bits(.7), 256))
        first = next(fixtures())
        pending = ('unresolved', 0, end, 0)
        good = ('incident', bits(0.12705084418252618), bits(0.1270508441825262), 0)
        with redirect_stdout(StringIO()):
            check([first], (0, 256), iter([pending, good]))
            for rows in ([], [pending], [pending, good, good], [pending, ('miss', 0, 0, 0)],
                         [good, ('unresolved', bits(.5), end, 256)],
                         [('unresolved', 0, bits(.5), 1), good],
                         [('unresolved', end-1, end, -1), good],
                         [pending, ('incident', good[1], good[1], 0)],
                         [pending, ('grazing', good[1], good[2], 0)]):
                with self.subTest(rows=rows), self.assertRaises(ValueError):
                    check([first], (0, 256), iter(rows))
