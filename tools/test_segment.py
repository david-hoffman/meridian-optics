"""W12. Exact reference and comparison controls, independent of Rust."""
from math import inf, nextafter
import unittest

from check_segment import bits, check
from segment_reference import reference


class SegmentTests(unittest.TestCase):
    def test_signed_spheres(self):
        # A height of three gives axial coordinates ±1 on the vertex sheets.
        for r, t in ((5, 13/16), (-5, 11/16)):
            self.assertEqual(reference(r, 0, (3, 0, -12), (0, 0, 16)), ('incident', t, t))
        # The near root for h² = 1/2 is 1 - sqrt(2)/2.
        q = reference(1., 0., (0.5, 0.5, 0.), (0., 0., 1.))
        self.assertEqual(q, ('incident', 0.2928932188134524, 0.2928932188134525))

    def test_parabola(self):
        def probe(z):
            return reference(1, -1, (0, 0, z), (0, 2, 2))
        self.assertEqual(probe(-3/8), ('incident', 0.25, 0.25))
        self.assertEqual(probe(-1/2), ('grazing', 0.5, 0.5))
        self.assertEqual(probe(-5/8)[0], 'miss')
        self.assertEqual(probe(0)[0], 'miss')

    def test_one_third(self):
        def probe(z):
            return reference(10, 3, (8, 0, z), (-9, 0, 9))
        expected = ('incident', 1/3, nextafter(1/3, inf))
        self.assertEqual(probe(-0.5), expected)
        self.assertEqual(probe(nextafter(-0.5, -inf)), expected)
        self.assertEqual(probe(nextafter(-0.5, inf))[0], 'miss')

    def test_kind_and_both_bounds_are_required(self):
        case = (10., 3., 8., 0., -0.5, -9., 0., 9.)
        lo, hi = (f'{bits(t):x}' for t in (1/3, nextafter(1/3, inf)))
        valid = f'incident {lo} {hi}'
        self.assertEqual(check([case], [valid])['adjacent'], 1)
        for rows in ([], [valid, valid], ['miss 0 0'], [f'grazing {lo} {hi}'],
                     [f'incident {lo} {lo}'], [f'incident {hi} {hi}']):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                check([case], rows)
