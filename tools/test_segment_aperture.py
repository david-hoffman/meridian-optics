"""W14. Circular aperture decisions before rounding the contact parameter."""

from fractions import Fraction
from math import inf, nan, nextafter
import unittest

from segment_reference import aperture_reference, reference


MISS = ('miss', 0., 0.)
INVALID = ('invalid', 0., 0.)
THIRD = (1/3, nextafter(1/3, inf))


class ApertureTests(unittest.TestCase):
    def test_one_third_on_the_aperture(self):
        # x=2-3t, z=x²/2. On the incoming part x decreases, so a higher
        # launch or a steeper axial direction moves the hit outside x=1.
        # One binary64 step suffices. Both changes preserve the same bounds.
        e = 2.**-10
        for z, dz in [(-e, 3*(.5+e)), (.5-e, 3*e)]:
            for toward, kind in [(-inf, 'incident'), (None, 'incident'),
                                 (inf, 'clipped-incident')]:
                p, d = z, dz
                if toward is not None:
                    if z < 0:
                        p = nextafter(z, toward)
                    else:
                        d = nextafter(dz, toward)
                origin, delta = (2., 0., p), (-3., 0., d)
                self.assertEqual(reference(1., -1., origin, delta), ('incident', *THIRD))
                self.assertEqual(aperture_reference(1., -1., 1., origin, delta),
                                 (kind, *THIRD))

    def test_irrational_parameter_exactly_on_rim(self):
        # x=z-7 and y=1 on a sphere with R=7, so 2x²+1=49.
        # Both roots have height 5. The first has x=-sqrt(24).
        def probe(h):
            return aperture_reference(7., 0., h, (-6., 1., 1.), (12., 0., 12.))
        kind, lo, hi = probe(5.)
        self.assertEqual(kind, 'incident')
        self.assertEqual(nextafter(lo, inf), hi)
        self.assertGreater((12*Fraction(lo)-6)**2, 24)
        self.assertLess((12*Fraction(hi)-6)**2, 24)
        self.assertEqual(probe(nextafter(5., 0.)), ('clipped-incident', lo, hi))
        self.assertEqual(probe(nextafter(5., inf)), (kind, lo, hi))

    def test_w04_finite_domain_rim(self):
        axial = (5., 0., -.5), (0., 0., 4.)
        skew = (8., 0., -.5), (-9., 0., 9.)
        for ray, kind, bounds in [(axial, 'grazing', (.75, .75)),
                                  (skew, 'incident', THIRD)]:
            self.assertEqual(aperture_reference(10., 3., 5., *ray), (kind, *bounds))
            self.assertEqual(aperture_reference(10., 3., 4., *ray),
                             ('clipped-' + kind, *bounds))
            self.assertEqual(aperture_reference(10., 3., nextafter(5., inf), *ray),
                             INVALID)
        self.assertEqual(aperture_reference(10., 3., 4., (6., 0., -.5), axial[1]), MISS)

    def test_w04_signed_spheres_and_parabola(self):
        for r, t in [(5., 13/16), (-5., 11/16)]:
            ray = (3., 0., -12.), (0., 0., 16.)
            self.assertEqual(aperture_reference(r, 0., 3., *ray), ('incident', t, t))
            self.assertEqual(aperture_reference(r, 0., 2., *ray), ('clipped-incident', t, t))
        # The near sheet at z=-9 is excluded, even outside the aperture.
        self.assertEqual(aperture_reference(-5., 0., 2., ray[0], (0., 0., 4.)), MISS)
        tangent = (0., 0., -.5), (0., 3., 3.)
        self.assertEqual(aperture_reference(1., -1., 1., *tangent), ('grazing', *THIRD))
        self.assertEqual(aperture_reference(1., -1., nextafter(1., 0.), *tangent),
                         ('clipped-grazing', *THIRD))

    def test_linear_restriction_and_closed_endpoint(self):
        # K=-2, x=t, z=t-1/2 makes the quadratic term vanish.
        ray = (0., 0., -.5), (1., 0., 1.)
        self.assertEqual(aperture_reference(1., -2., .75, *ray), ('incident', .75, .75))
        self.assertEqual(aperture_reference(1., -2., .5, *ray),
                         ('clipped-incident', .75, .75))
        self.assertEqual(aperture_reference(5., 0., 2., (3., 0., 0.), (0., 0., 1.)),
                         ('clipped-incident', 1., 1.))

    def test_scaled_radial_comparison(self):
        # 3²+4²=5² and 5²+12²=13². Intermediate squares need not fit in f64.
        for scale in (2.**-600, 1., 2.**600):
            ray = (3*scale, 4*scale, 0.), (0., 0., 2*scale)
            self.assertEqual(aperture_reference(13*scale, 0., 5*scale, *ray),
                             ('incident', .5, .5))
            self.assertEqual(aperture_reference(13*scale, 0., nextafter(5*scale, 0.), *ray),
                             ('clipped-incident', .5, .5))

    def test_invalid_precedes_miss(self):
        ray = (2., 0., 0.), (0., 0., 1.)
        for h in (0., -1., nan, inf, nextafter(1., inf)):
            self.assertEqual(aperture_reference(1., 0., h, *ray), INVALID)
        # Adding the least subnormal to 1 would round back to 1.
        self.assertEqual(aperture_reference(1., nextafter(0., inf), 1., *ray), INVALID)
        self.assertEqual(aperture_reference(1., 0., 1., *ray), MISS)
        self.assertEqual(aperture_reference(0., 0., 1., *ray), INVALID)
        self.assertEqual(aperture_reference(1., 0., 1., ray[0], (0., 0., 0.)), INVALID)
        with self.assertRaises(ValueError):
            reference(0., 0., *ray)


if __name__ == '__main__':
    unittest.main()
