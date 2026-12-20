"""W04. Independent checks for the centered conic reference."""
from decimal import Decimal as D, InvalidOperation, localcontext
from fractions import Fraction
import json
import math
from pathlib import Path
import unittest

from conic_reference import Face, calculate, dot, implicit, sag


class ConicReference(unittest.TestCase):
    def test_published_example(self):
        sample = Path(__file__).resolve().parents[1] / 'data/validation/conic-reference.json'
        current = json.dumps(calculate(), default=lambda x: format(x, '.28g'), indent=2)
        self.assertEqual(current + '\n', sample.read_text(encoding='utf-8'))

    def test_detector_coordinates_against_independent_direct_sag(self):
        # A 102-digit secant solve of the explicit sag followed by refraction
        # in radial and azimuthal tangent coordinates. Values in mm, rounded
        # to 31 significant digits. This is a reference-only precision check.
        pins = {
            'polynomial': ('1.343262083512799206851218557682', '1.791016111350398942468291410242'),
            'skew': ('5.214082332098904017711548741672', '4.65532860193301082401803478951'),
        }
        result = calculate()
        for name, expected in pins.items():
            xy = result[name]['detector_xy_mm']
            self.assertEqual(len(xy), 2)
            for axis, value in enumerate(expected):
                with self.subTest(case=name, axis=axis):
                    self.assertLess(abs(xy[axis] - D(value)), D('1e-30'))

    def test_w16_optical_path(self):
        # Compute physical lengths from axial distances and direction
        # cosines. The Rust controls instead join Cartesian endpoints.
        reference = calculate()
        with localcontext() as ctx:
            ctx.prec = 70
            for name, dx, dy, after, expected in [
                ('exact', '0', '0', '1.25', '32.25'),
                ('polynomial', '0', '0', '1.5', '45.8570668883263053533'),
                ('skew', '.05', '-.03', '1.5', '48.3358333270937087315'),
            ]:
                rec = reference[name]
                first = rec['t_mm'] * (1 + D(dx)**2 + D(dy)**2).sqrt()
                last = (rec['detector_z_mm'] - rec['hit_mm'][2]) / rec['transmitted'][2]
                with self.subTest(case=name):
                    self.assertLess(abs(first + D(after)*last - D(expected)), D('1e-19'))

    def test_w16_binary_segment_bounds(self):
        # Use the exact rationals represented by the binary64 SI inputs.
        # On these two monotone segments the residual crosses from + to −.
        for face, z0, dx, dy, lo, hi in [
            ((.020, -1., 1e5, -8e8), -.001, 0., 0., .5583333333333332, .5583333333333333),
            ((-.030, .5, 3e3, -1e7), -.003, .00015, -.00009, .8592081320949501, .8592081320949502),
        ]:
            self.assertEqual(math.nextafter(lo, math.inf), hi)
            r, k, a4, a6 = map(Fraction, face)
            for t, sign in [(lo, 1), (hi, -1)]:
                x, y, z = [Fraction(p) + Fraction(t)*Fraction(d) for p, d in
                           zip((.003, .004, z0), (dx, dy, .003))]
                u = x*x + y*y
                b = z - u*u*(a4 + u*a6)
                self.assertGreater(1 - (1+k)*b/r, 0)
                self.assertGreater(sign*((u + (1+k)*b*b)/r - 2*b), 0)

    def test_transmission_against_differently_factored_binary64_snell(self):
        reference = calculate()
        for case, launch, after in [('exact', (0., 0., 1.), 1.25),
                                    ('polynomial', (0., 0., 1.), 1.5),
                                    ('skew', (.05, -.03, 1.), 1.5)]:
            rec = reference[case]
            incoming = [u/math.hypot(*launch) for u in launch]
            n = list(map(float, rec['incident_normal']))
            tangential = [(u - dot(incoming, n)*v)/after for u, v in zip(incoming, n)]
            cos_t = math.sqrt(1 - dot(tangential, tangential))
            direction = [u - cos_t*v for u, v in zip(tangential, n)]
            for a, b in zip(direction, rec['transmitted']):
                self.assertAlmostEqual(a, float(b), delta=2e-15)
        self.assertLess(max(map(abs, reference['exact']['detector_xy_mm'])), D('1e-62'))

    def test_vertex_branch_and_sign(self):
        with localcontext() as ctx:
            ctx.prec = 80
            for sign in (-1, 1):
                face = Face(D(sign*5), D(0))
                self.assertEqual(sag(face, D(0), D(3)), D(sign))
                # With z0 = -12 and d = +z, both roots are forward. For
                # negative R the first root lies on the excluded sheet.
                z0 = D(-12)
                for t, branch in [(12+sign, D('.8')), (12+9*sign, D('-.8'))]:
                    f, s, _ = implicit(face, (D(0), D(3), z0+t))
                    self.assertGreater(t, 0)
                    self.assertEqual(f, 0)
                    self.assertEqual(s, branch)
            rim = Face(D(10), D(3))
            f, q, n = implicit(rim, (D(5), D(0), D('2.5')))
            self.assertEqual((f, q), (0, 0))
            self.assertEqual(dot(n, (0, 0, 1)), 0)
            self.assertLess(dot(n, (-1, 0, 1)), 0)
            with self.assertRaises(InvalidOperation):
                sag(rim, D('5.000001'), D(0))
            self.assertTrue(sag(Face(D(1), D(-2)), D(100), D(0)).is_finite())

    def test_constant_nonzero_residual(self):
        # On this line 2F = t² − (t−1)² − 2(t−1) = 1, so there is no hit.
        # The trial sheet factor s=t differs from sqrt(1+t²).
        face = Face(D(1), D(-2))
        for t in map(D, ('0', '0.5', '1', '3')):
            residual, s, gradient = implicit(face, (t, D(0), t-1))
            self.assertEqual(residual, 1)
            self.assertEqual(s, t)
            self.assertEqual(gradient, (t, 0, -t))

    def test_units(self):
        mm = Face(D(20), D(-1), D('1e-4'), D('-8e-7'))
        si = Face(D('.02'), D(-1), D('1e5'), D('-8e8'))
        self.assertEqual(sag(si, D('.003'), D('.004')), sag(mm, D(3), D(4))/1000)
        self.assertEqual(implicit(mm, (D(3), D(4), D('.675')))[2],
                         implicit(si, (D('.003'), D('.004'), D('.000675')))[2])

    def test_two_incident_roots(self):
        first, middle, last = calculate()['bump_intersections_y_mm']
        self.assertLess(first, D('.5'))
        self.assertEqual(middle, 1)
        self.assertGreater(last, D('1.5'))
        with localcontext() as ctx:
            ctx.prec = 75
            for t in (first, middle, last):
                self.assertLess(abs(-t**6 + 4*t**4 - 4*t + 1), D('1e-62'))


if __name__ == '__main__':
    unittest.main()
