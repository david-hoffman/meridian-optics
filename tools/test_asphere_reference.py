"""Run python3 -B -m unittest -v test_asphere_reference in this directory."""

import unittest
from fractions import Fraction as Q
from math import inf, nextafter

from asphere_reference import _product, _query, reference


MISS = ('miss', 0., 0.)
THIRD = (1/3, nextafter(1/3, inf))


class AsphereReference(unittest.TestCase):
    def test_w04_three_roots(self):
        # y in [0,2], z = y/4 - 1/16. In [0,1/2] the residual is
        # strictly decreasing. Its first root is the incident contact.
        def solve(y, dy):
            result = reference(None, 0, 1/4, -1/16, (0, y, y/4-1/16), (0, dy, dy/4))
            kind, lo, hi = result
            self.assertEqual(kind, 'incident')
            self.assertEqual(hi, nextafter(lo, inf))
            def residual(t):
                v = Q(y) + dy*Q(t)
                return -v**6 + 4*v**4 - 4*v + 1
            self.assertGreater(residual(lo), 0)
            self.assertLess(residual(hi), 0)
            return lo, hi

        lo, hi = solve(0, 2)
        self.assertEqual((lo, hi), (0.12705084418252618, 0.1270508441825262))
        # Start beyond the first crossing. Skip the exiting root at y=1.
        lo, hi = solve(Q(1,2), Q(3,2))
        self.assertGreater(lo, .9)
        self.assertLess(hi, .91)

    def test_repeated_contacts_and_unresolvable_float_spacing(self):
        # At x=1, x^4 - (4x-3) has a double zero. A tiny negative A6
        # splits it into two distinct roots inside the same two floats.
        def solve(a6):
            return reference(None, 0, 1, a6, (0, 0, -3), (3, 0, 12))
        self.assertEqual(solve(0), ('grazing', *THIRD))
        self.assertEqual(solve(2.**-256), MISS)
        self.assertEqual(solve(-2.**-256), ('incident', *THIRD))
        # P=5x^4-2x^6 has derivative 8 and zero second derivative at x=1.
        # Its triple root still has zero incidence derivative.
        self.assertEqual(reference(None, 0, 5, -2, (0, 0, -5), (2, 0, 16)),
                         ('grazing', .5, .5))

    def test_degree_twelve_and_negative_radius(self):
        # At x=1, B=1/2 and P=3/4. Sag decreases along the incoming line.
        self.assertEqual(reference(1.25, 0, .5, .25, (2, 0, .25), (-2, 0, 2)),
                         ('incident', .5, .5))
        # At height 3 the two sphere sheets are z=-9 and -1 before adding P.
        z = 567/256 - 12
        self.assertEqual(reference(-5, 0, 1/16, -1/256, (3, 0, z), (0, 0, 16)),
                         ('incident', 11/16, 11/16))
        self.assertEqual(reference(-5, 0, 1/16, -1/256, (3, 0, z), (0, 0, 4)), MISS)

    def test_sheet_at_nondyadic_rim(self):
        # At x=1, z=3/4 the signed sheet factor vanishes. Earlier points
        # are outside the real domain. Later points are above the vertex sheet.
        def solve(z):
            return reference(2, 3, .5, -.25, (2, 0, z), (-3, 0, 3))
        self.assertEqual(solve(-.25), ('incident', *THIRD))
        self.assertEqual(solve(nextafter(-.25, inf)), MISS)
        self.assertEqual(solve(nextafter(-.25, -inf)), ('incident', *THIRD))
        self.assertEqual(reference(2, 3, .5, -.25, (1, 0, -.25), (0, 0, 3)),
                         ('grazing', *THIRD))

    def test_open_start_closed_end_and_tiny_root(self):
        self.assertEqual(reference(None, 0, 1, 0, (1, 0, 1), (0, 0, 1)), MISS)
        self.assertEqual(reference(None, 0, 1, 0, (1, 0, 0), (0, 0, 1)),
                         ('incident', 1., 1.))
        self.assertEqual(reference(None, 0, 1, 0, (0, 0, -3), (1, 0, 4)),
                         ('grazing', 1., 1.))
        tiny = nextafter(0., 1.)
        self.assertEqual(reference(None, 0, 1, 0, (0, 0, -tiny), (0, 0, 2)),
                         ('incident', 0., tiny))

    def test_pure_conic_and_linear_limits(self):
        self.assertEqual(reference(-5, 0, 0, 0, (3, 0, -12), (0, 0, 16)),
                         ('incident', 11/16, 11/16))
        self.assertEqual(reference(1, -1, 0, 0, (0, 0, -.5), (0, 2, 2)),
                         ('grazing', .5, .5))
        self.assertEqual(reference(1, -2, 0, 0, (0, 0, -1), (1, 0, 1)), MISS)
        self.assertEqual(reference(1, -2, 0, 0, (0, 0, -.5), (1, 0, 1)),
                         ('incident', .75, .75))
        self.assertEqual(reference(None, 1, 0, 0, (0, 0, -1), (1, 0, 3)),
                         ('incident', *THIRD))

    def test_signed_query_at_multiple_shared_endpoints(self):
        p = (1,)
        roots = ((Q(0), 2), (Q(1,3), 3), (Q(1,2), 1), (Q(3,4), 2), (Q(1), 1))
        for r, m in roots:
            for _ in range(m):
                p = _product(p, (-r.numerator, r.denominator))
        for g, expected in [((1,), [1,1,1,1]), ((-1,), [-1,-1,-1,-1]),
                            ((-1,2), [-1,0,1,1]), ((1,-3), [0,-1,-1,-1])]:
            v = _query(p, g)
            counts = [v(r) for r, _ in roots]
            self.assertEqual([a-b for a,b in zip(counts, counts[1:])], expected)

    def test_input_contract(self):
        for r, a, dz in [(0,1,1), (1,inf,1), (1,1,0), (None,0,-1)]:
            with self.assertRaises(ValueError):
                reference(r, 0, a, 0, (0,0,0), (0,0,dz))


if __name__ == '__main__':
    unittest.main()
