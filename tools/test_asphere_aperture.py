"""W15. Select the first eligible contact before applying the clear radius."""

from fractions import Fraction
from math import inf, nan, nextafter
import unittest

from asphere_reference import reference


THIRD = (1/3, nextafter(1/3, inf))
TINY = nextafter(0., inf)


class ApertureTests(unittest.TestCase):
    def test_same_bracket_straddles_aperture(self):
        # All three vertex sheets pass through x=z=1 at t=1/3. The
        # incoming ray has x=2-3t. Increasing z makes it meet a larger x.
        e = 2.**-10
        for r, a in [(None, .5), (1.25, .25), (-1.25, .75)]:
            for toward, kind in [(-inf, 'incident'), (None, 'incident'),
                                 (inf, 'clipped-incident')]:
                z = e if toward is None else nextafter(e, toward)
                dz = 3*e if toward is None else nextafter(3*e, toward)
                for start, step in [(z, 3*(1-e)), (1-e, dz)]:
                    ray = (2., 0., start), (-3., 0., step)
                    self.assertEqual(reference(r, 0., a, a, *ray, aperture=1.),
                                     (kind, *THIRD))

    def test_degree_twelve_irrational_rim_tie(self):
        # x=z-7, y=1. At u=25 the polynomial u²(u-25)/65536
        # vanishes. The sphere gives 2x²+1=49, with x=-sqrt(24)
        # on the vertex sheet. For larger u the polynomial is positive.
        def solve(h):
            return reference(7., 0., -25/65536, 1/65536,
                             (-6., 1., 1.), (12., 0., 12.), aperture=h)
        kind, lo, hi = solve(5.)
        self.assertEqual(kind, 'incident')
        self.assertEqual(hi, nextafter(lo, inf))
        self.assertGreater((12*Fraction(lo)-6)**2, 24)
        self.assertLess((12*Fraction(hi)-6)**2, 24)
        self.assertEqual(solve(nextafter(5., 0.)), ('clipped-incident', lo, hi))
        self.assertEqual(solve(nextafter(5., inf)), (kind, lo, hi))

    def test_grazing_and_two_roots_inside_one_float_gap(self):
        # x=3t, z=4x-3. A negative A6 splits the double contact at
        # x=1 into two contacts on opposite sides of the aperture.
        def solve(a6, h):
            return reference(None, 0., 1., a6, (0., 0., -3.), (3., 0., 12.), aperture=h)
        for a6, kind in [(0., 'grazing'), (-2.**-256, 'incident')]:
            self.assertEqual(solve(a6, 1.), (kind, *THIRD))
            self.assertEqual(solve(a6, nextafter(1., 0.)), ('clipped-' + kind, *THIRD))

    def test_clipped_first_contact_cannot_be_skipped(self):
        # Reverse and reflect the W04 three-root example. y decreases
        # from 2 to 0. The first incident hit has y>1 and the last y<1.
        shape = (None, 0., -.25, 1/16)
        ray = (0., 2., -7/16), (0., -2., .5)
        kind, lo, hi = reference(*shape, *ray)
        self.assertEqual(kind, 'incident')
        self.assertLess(hi, .5)
        self.assertEqual(reference(*shape, *ray, aperture=1.), ('clipped-incident', lo, hi))
        later = (0., .5, -1/16), (0., -.5, .125)
        self.assertEqual(reference(*shape, *later, aperture=1.)[0], 'incident')

    def test_simultaneous_domain_and_aperture_boundary(self):
        # At x=1 the K=3 base has sag 1/2 and the polynomial adds 1/4.
        # The axial ray stays at exactly the same radius over its full path.
        for dx, kind in [(-3., 'incident'), (0., 'grazing')]:
            ray = (1.-dx/3, 0., -.25), (dx, 0., 3.)
            args = (2., 3., .5, -.25, *ray)
            self.assertEqual(reference(*args, aperture=1.), (kind, *THIRD))
            self.assertEqual(reference(*args, aperture=nextafter(1., 0.)),
                             ('clipped-' + kind, *THIRD))
            with self.assertRaises(ValueError):
                reference(*args, aperture=nextafter(1., inf))

    def test_contact_below_the_first_positive_float(self):
        # x=1+dx*t, P=x^4-x^6. At the launch point t=0 the
        # residual is TINY. By t=TINY the ray has overtaken the surface.
        for dx, kind in [(-1., 'incident'), (0., 'incident'), (1., 'clipped-incident')]:
            self.assertEqual(reference(None, 0., 1., -1., (1., 0., -TINY),
                                       (dx, 0., 8.), aperture=1.), (kind, 0., TINY))

    def test_invalid_before_miss(self):
        ray = (2., 0., 0.), (0., 0., 1.)
        for h in (0., -1., nan, inf, nextafter(1., inf)):
            with self.assertRaises(ValueError):
                reference(1., 0., 1., -1., *ray, aperture=h)
        # R²-(1+K)H² is exactly -TINY, even though 1+K rounds to 1.
        args = (1., TINY, 1., -1., *ray)
        self.assertEqual(reference(*args), ('miss', 0., 0.))
        with self.assertRaises(ValueError):
            reference(*args, aperture=1.)


if __name__ == '__main__':
    unittest.main()
