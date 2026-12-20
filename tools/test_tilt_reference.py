"""W07. Integrate the complex pupil and its autocorrelation on fixed physical axes."""
from cmath import exp, phase
from math import fsum, inf, nan, pi, sqrt, tau
import unittest

from tilt_reference import reference


A, F = 0.005, 0.05
DIRECTIONS = [exp(1j*tau*(k+0.5)/32) for k in range(32)]
POSITIONS = [(0, 0), (1e-6, 0), (-1e-6, 0), (0, 5e-7), (0, -5e-7), (1e-6, -5e-7), (-1e-6, 5e-7)]
FREQUENCIES = [(0, 0), (250000, 0), (-250000, 0), (0, 250000), (0, -250000),
               (150000, 200000), (-150000, -200000), (500000, 0), (600000, 0)]


def simpson(f, n):
    terms = [f(i/n)*(1 if i in (0, n) else 2+2*(i % 2)) for i in range(n+1)]
    return complex(fsum(z.real for z in terms), fsum(z.imag for z in terms))/(3*n)


def integral(f, n=512):
    # Cancel the leading fourth-order error before testing at 2e-14.
    return (16*simpson(f, n)-simpson(f, n//2))/15


def integrands(vacuum, index, sx, sy):
    """A complex coordinate denotes x + iy. No translated Airy function is used."""
    propagation = vacuum*F/index

    def pupil(p):
        return exp(1j*tau*index*(sx*p.real+sy*p.imag)/vacuum)

    def field(x, y):
        # Uniform projected area in u = (radius/a)^2 and azimuth.
        def ring(u):
            radius = A*sqrt(u)
            points = (radius*direction for direction in DIRECTIONS)
            return sum(pupil(p)*exp(-1j*tau*(x*p.real+y*p.imag)/propagation)
                       for p in points)/len(DIRECTIONS)
        return ring

    def otf(fx, fy):
        # For a forward intensity transform, conjugate the second point,
        # displaced by +lambda F f. Rotate the integration axes along f.
        delta = propagation*complex(fx, fy)/2
        axis = delta/abs(delta) if delta else 1
        d = 1-abs(delta)/A
        if d <= 0:
            return lambda t: 0j

        def strip(t):
            # In units of a, |x| = d(1-t²) smooths the lens tip.
            # The phase difference is constant across the strip.
            x, y = d*(1-t*t), t*sqrt(d*(2-d*t*t))
            centers = (A*axis*complex(sign*x, 0) for sign in (-1, 1))
            return (4*d*t*y/pi)*sum(pupil(p-delta)*pupil(p+delta).conjugate()
                                     for p in centers)
        return strip
    return field, otf


class TiltTests(unittest.TestCase):
    def test_signed_shift_and_phase(self):
        result = reference()
        self.assertEqual(result, reference(vacuum_m=500e-9, index=1.25, slope_x=2e-5, slope_y=-1e-5))
        self.assertEqual(result['format'], 'meridian-tilt-diffraction-1')
        self.assertEqual((result['vacuum_wavelength_m'], result['index'], result['slope_x'],
                          result['slope_y']), (500e-9, 1.25, 2e-5, -1e-5))
        self.assertAlmostEqual(result['shift_x_m'], 1e-6, delta=5e-22)
        self.assertAlmostEqual(result['shift_y_m'], -5e-7, delta=5e-22)
        h = {(s['fx_per_m'], s['fy_per_m']): complex(s['real'], s['imag']) for s in result['otf']}
        self.assertEqual((h[0, 0], h[500000, 0], h[600000, 0]), (1, 0, 0))
        for f, angle in [((250000, 0), -pi/2), ((0, 250000), pi/4), ((150000, 200000), -pi/10)]:
            self.assertAlmostEqual(phase(h[f]), angle, delta=2e-14)
            self.assertAlmostEqual(h[-f[0], -f[1]], h[f].conjugate(), delta=2e-14)

    def test_complex_pupil_and_overlap(self):
        # Physical slope stays fixed under changes of wavelength and index.
        cases = [(500e-9, 1.25, 2e-5, -1e-5), (500e-9, 1.25, -2e-5, 1e-5),
                 (500e-9, 1.25, 0, 0), (500e-9, 1.25, -5.5e-5, 0),
                 (450e-9, 1.5, 2e-5, -1e-5), (650e-9, 1.25, 2e-5, -1e-5),
                 (600e-9, 1.5, 2e-5, -1e-5)]
        for vacuum, n, sx, sy in cases:
            with self.subTest(vacuum=vacuum, index=n, sx=sx, sy=sy):
                result = reference(vacuum_m=vacuum, index=n, slope_x=sx, slope_y=sy)
                self.assertEqual((result['diameter_m'], result['image_distance_m']), (2*A, F))
                self.assertAlmostEqual(result['shift_x_m'], F*sx, delta=5e-22)
                self.assertAlmostEqual(result['shift_y_m'], F*sy, delta=5e-22)
                scale = vacuum*F/(2*A*n)
                self.assertAlmostEqual(result['scale_m'], scale, delta=2e-21)
                self.assertAlmostEqual(result['incoherent_cutoff_cycles_per_m'], 1/scale, delta=3e-10)
                field, otf = integrands(vacuum, n, sx, sy)
                peak = pi*(A*n/(vacuum*F))**2
                self.assertCountEqual([(s['x_m'], s['y_m']) for s in result['psf']], POSITIONS)
                for s in result['psf']:
                    z = integral(field(s['x_m'], s['y_m']))
                    self.assertAlmostEqual(s['amplitude_ratio'], z, delta=2e-14)
                    self.assertAlmostEqual(s['psf_per_m2']/peak, abs(z)**2, delta=2e-14)
                self.assertCountEqual([(s['fx_per_m'], s['fy_per_m']) for s in result['otf']], FREQUENCIES)
                for s in result['otf']:
                    z = integral(otf(s['fx_per_m'], s['fy_per_m']))
                    self.assertAlmostEqual(complex(s['real'], s['imag']), z, delta=2e-14)
                    self.assertAlmostEqual(s['contrast'], abs(z), delta=2e-14)

    def test_fourth_order_convergence(self):
        field, otf = integrands(500e-9, 1.25, 2e-5, -1e-5)
        for f in (field(-1e-6, 5e-7), otf(150000, 200000)):
            target = integral(f, 2048)
            self.assertAlmostEqual(integral(f), target, delta=1e-15)
            errors = [abs(simpson(f, n)-target) for n in (8, 16, 32, 64, 128, 256, 512)]
            for previous, error in zip(errors, errors[1:]):
                self.assertTrue(0.060 < error/previous < 0.065, errors)
            self.assertLess(errors[-1], 5e-13)

    def test_reject_invalid_or_unresolved_parameters(self):
        for name in ('vacuum_m', 'index', 'slope_x', 'slope_y'):
            for bad in (True, '1', None, nan, inf, -inf):
                with self.assertRaises(ValueError):
                    reference(**{name: bad})
            with self.assertRaises(ArithmeticError):
                reference(**{name: 5e-324})
        for name in ('vacuum_m', 'index'):
            for bad in (0, -1):
                with self.assertRaises(ValueError):
                    reference(**{name: bad})
        for invalid in (dict(slope_x=1e-3), dict(slope_y=-1e-3), dict(index=10)):
            with self.assertRaises(ValueError):
                reference(**invalid)  # outside W06's two-scale field
        for slope in (1e-307, 1e-180):  # subnormal shift or unresolved radius
            with self.assertRaises(ArithmeticError):
                reference(slope_x=slope, slope_y=0)
        for vacuum in (1e-300, 1e300):
            with self.assertRaises(ArithmeticError):
                reference(vacuum_m=vacuum)


if __name__ == '__main__':
    unittest.main()
