"""W06. Independent disk and overlap integrals for the diffraction fixtures."""
from math import cos, fsum, inf, nan, nextafter, pi, sqrt
import unittest

from diffraction_reference import airy, mtf, reference


def disk(q):
    # Strips at x = cos(theta) across a unit disk. The rim uses arc length.
    nodes = [cos(pi*(i+0.5)/32) for i in range(32)]
    fringe = [cos(pi*q*x) for x in nodes]
    amplitude = fsum((1-x*x)*v for x, v in zip(nodes, fringe))/16
    return amplitude, fsum(fringe)/32


def simpson(f, n):
    return (f(0) + f(1) + fsum((2+2*(i % 2))*f(i/n) for i in range(1, n)))/(3*n)


class DiffractionTests(unittest.TestCase):
    def test_airy_scale_and_energy(self):
        data = reference()
        self.assertEqual((data['diameter_m'], data['image_distance_m'],
                          data['vacuum_wavelength_m'], data['index']), (0.01, 0.05, 5e-7, 1.25))
        self.assertAlmostEqual(data['scale_m'], 2e-6, delta=1e-21)
        self.assertAlmostEqual(data['first_dark_radius_m'], 2.439339782533009e-6, delta=1e-20)
        self.assertAlmostEqual(data['fwhm_diameter_m'], 2.057987939924376e-6, delta=1e-20)
        self.assertAlmostEqual(data['first_dark_encircled_energy'], 0.8377848691733144, delta=1e-14)
        self.assertEqual(airy(0), (1, 0))
        self.assertAlmostEqual(airy(1e-10)[1], (pi*5e-11)**2, delta=1e-34)
        self.assertEqual(len(data['radial']), 6)
        for q, sample in zip((0, 0.25, 0.5, 1, 1.5, 2), data['radial']):
            amplitude, rim = disk(q)
            tail = rim**2 + (pi*q*amplitude/2)**2
            self.assertAlmostEqual(sample['radius_m'], 2e-6*q, delta=2e-21)
            self.assertAlmostEqual(sample['amplitude_ratio'], amplitude, delta=1e-14)
            self.assertAlmostEqual(sample['psf_per_m2'], pi*amplitude**2/16e-12, delta=0.003)
            self.assertAlmostEqual(sample['encircled_energy'] + tail, 1, delta=3e-14)

    def test_incoherent_cutoff_and_sampling(self):
        data = reference()
        self.assertAlmostEqual(data['incoherent_cutoff_cycles_per_m'], 500000, delta=2e-10)
        self.assertAlmostEqual(data['nyquist_pitch_m'], 1e-6, delta=1e-21)
        self.assertEqual(len(data['mtf']), 6)
        for k, sample in enumerate(data['mtf']):
            self.assertAlmostEqual(sample['cycles_per_m'], k*125000, delta=3e-10)
            self.assertEqual(sample['contrast'], mtf(k/4))
        self.assertEqual(mtf(0), 1)
        self.assertAlmostEqual(mtf(0.5), 2/3-sqrt(3)/(2*pi), delta=5e-16)
        # Independently expand sqrt(2t-t²) at t = 0 and integrate to 1/256.
        self.assertAlmostEqual(mtf(255/256), 0.0002928999358522704, delta=1e-18)
        near = nextafter(1, 0)
        self.assertAlmostEqual(mtf(near)/(1-near)**1.5, 8*sqrt(2)/(3*pi), delta=2e-14)
        self.assertEqual(mtf(1), 0)
        self.assertEqual(mtf(1.25), 0)

    def test_integral_convergence(self):
        # Area of the PSF through its first minimum from an independent disk integral.
        q = 1.2196698912665045

        def area(t):
            return pi**2*q*q*t*disk(q*t)[0]**2/2

        cases = [(area, 0.8377848691733144)]
        # Four quarter-segments of the pupil overlap. x = 1 - d*t*t.
        for d in (0.75, 0.5, 0.25):
            def overlap(t, d=d):
                return 8/pi*d**1.5*t*t*sqrt(2-d*t*t)

            cases.append((overlap, mtf(1-d)))
        for f, target in cases:
            errors = [abs(simpson(f, n) - target) for n in (16, 32, 64, 128, 256, 512)]
            for previous, error in zip(errors, errors[1:]):
                self.assertTrue(0.05 < error/previous < 0.075, errors)
            self.assertLess(errors[-1], 2e-11)

    def test_physical_scaling(self):
        normal = reference()
        air = reference(index=1.0)
        self.assertAlmostEqual(air['first_dark_radius_m'], 3.049174728166261e-6, delta=1e-20)
        self.assertAlmostEqual(air['incoherent_cutoff_cycles_per_m'], 400000, delta=2e-10)
        for kwargs in (dict(vacuum_m=1e-6), dict(distance_m=0.10), dict(diameter_m=0.005)):
            wide = reference(**kwargs)
            for key in ('first_dark_radius_m', 'fwhm_diameter_m', 'nyquist_pitch_m'):
                self.assertEqual(wide[key], 2*normal[key])
            self.assertEqual(wide['radial'][0]['psf_per_m2'], normal['radial'][0]['psf_per_m2']/4)
            self.assertEqual(wide['incoherent_cutoff_cycles_per_m'], 250000)

    def test_reject_invalid_inputs(self):
        for key in ('vacuum_m', 'index', 'distance_m', 'diameter_m'):
            for bad in (0, -1, nan, inf, True):
                with self.subTest(key=key, bad=bad), self.assertRaises(ValueError):
                    reference(**{key: bad})
        for bad in (-0.1, nan, inf, True):
            with self.assertRaises(ValueError):
                mtf(bad)
            with self.assertRaises(ValueError):
                airy(bad)
        with self.assertRaises(ValueError):
            airy(nextafter(2, inf))
        with self.assertRaises(ArithmeticError):
            airy(1e-160)
        for tiny_or_huge in (1e-300, 1e300):
            with self.assertRaises(ArithmeticError):
                reference(vacuum_m=tiny_or_huge)
