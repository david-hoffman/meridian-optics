"""W05. Verify the planar-pupil fixtures without Meridian or stored snapshots."""
from decimal import Decimal as D, localcontext
from math import hypot, inf, nan, pi, sqrt
import unittest

from wavefront_reference import project, reference, spherical


def continuum(shift_mm):
    """Independent area moments from a binomial expansion in u = (r/a)^2."""
    def terms(z):
        term = z
        for j in range(1, 17):
            term *= (D('1.5') - j) / j * (5/z)**2
            yield term

    with localcontext() as ctx:
        ctx.prec = 55
        # In mm, n / vacuum wavelength = 2500. Term j multiplies u**j.
        f = D(50)
        series = [2500*(a-b) for a, b in zip(terms(f + D(shift_mm)), terms(f))]
        mean = sum(c/(j+1) for j, c in enumerate(series, 1))
        first = sum(c/(j+2) for j, c in enumerate(series, 1))
        square = sum(a*b/(i+j+1) for i, a in enumerate(series, 1)
                     for j, b in enumerate(series, 1))
        return (float(mean), float(D(3).sqrt()*(2*first-mean)),
                float(square.sqrt()), float((square-mean*mean).sqrt()))


class PhaseTests(unittest.TestCase):
    def test_unwrapped_rim_sign_and_units(self):
        cases = reference()['cases']
        for name, delta in [('upstream', '-0.1'), ('downstream', '0.1')]:
            self.assertEqual(cases[name]['reference_shift_m'], float(D(delta)/1000))
            b = 50 + D(delta)
            expected = float(2500*((b*b+25).sqrt() - b - D(2525).sqrt() + 50))
            self.assertGreater(abs(expected), 1)
            self.assertEqual(cases[name]['samples']['center']['waves'], 0)
            for axis in ('+x', '-x', '+y', '-y'):
                sample = cases[name]['samples'][axis]
                self.assertAlmostEqual(sample['waves'], expected, delta=1e-14)
                self.assertAlmostEqual(sample['opd_m'], 500e-9*expected, delta=1e-20)
                self.assertAlmostEqual(sample['phase_rad'], 2*pi*expected, delta=1e-13)
        self.assertEqual(cases['ideal']['rms_waves'], 0)
        base = spherical(0.005, 1e-4)
        self.assertEqual(spherical(0.005, 1e-4, vacuum_m=1e-6), base/2)
        self.assertEqual(spherical(0.005, 1e-4, index=2.5), 2*base)
        # Direct 70-digit path difference in mm with B = 50.00000000000000001.
        self.assertAlmostEqual(spherical(0.005, 1e-20), -1.240702447502716e-16, delta=1e-30)

    def test_signed_disk_modes(self):
        case = reference()['cases']['imposed']
        samples = case['samples']
        q = sqrt(3)/32
        expected = {'center': 1/4 - q, '+x': 1/2 + q, '-x': q, '+y': 1/8 + q, '-y': 3/8 + q}
        for point, value in expected.items():
            self.assertAlmostEqual(samples[point]['waves'], value, delta=2e-15)
            self.assertAlmostEqual(samples[point]['phase_rad'], 2*pi*value, delta=2e-14)
            self.assertAlmostEqual(samples[point]['opd_m'], 500e-9*value, delta=2e-21)
        self.assertGreater(samples['+x']['phase_rad'], pi)
        for name, value in [('piston', 1/4), ('tilt_x', 1/8), ('tilt_y', -1/16), ('defocus', 1/32)]:
            self.assertAlmostEqual(case['coefficients_waves'][name], value, delta=2e-15)
        self.assertAlmostEqual(case['rms_waves'], sqrt(85)/32, delta=2e-15)
        self.assertAlmostEqual(case['rms_without_piston_waves'], sqrt(21)/32, delta=2e-15)
        self.assertAlmostEqual(case['rms_without_piston_tilts_waves'], 1/32, delta=2e-15)

    def test_chief_offset_changes_only_piston_and_raw_rms(self):
        normal = reference()['cases']['downstream']
        moved = project(lambda x, y: spherical(0.005*hypot(x, y), 1e-4, chief_waves=2.25), 64)
        self.assertNotEqual(moved['rms_waves'], normal['rms_waves'])
        for name, before in normal['coefficients_waves'].items():
            change = moved['coefficients_waves'][name] - before
            self.assertAlmostEqual(change, 2.25 if name == 'piston' else 0, delta=2e-15)
        for key in ('rms_without_piston_waves', 'rms_without_piston_tilts_waves'):
            self.assertAlmostEqual(moved[key], normal[key], delta=2e-15)

    def test_area_convergence(self):
        runs = [reference(n)['cases'] for n in (2, 4, 8, 16, 32, 64)]
        for name, delta in [('upstream', '-0.1'), ('downstream', '0.1')]:
            piston, defocus, rms, centered = continuum(delta)
            errors = [abs(run[name]['rms_without_piston_waves'] - centered) for run in runs]
            for prev, error in zip(errors, errors[1:]):
                self.assertTrue(0.055 < error/prev < 0.07, (name, prev, error))
            case = runs[-1][name]
            for key, value in [('piston', piston), ('defocus', defocus), ('tilt_x', 0), ('tilt_y', 0)]:
                self.assertAlmostEqual(case['coefficients_waves'][key], value, delta=1e-12)
            self.assertAlmostEqual(case['rms_waves'], rms, delta=1e-12)
            self.assertAlmostEqual(case['rms_without_piston_waves'], centered, delta=1e-12)
            self.assertAlmostEqual(case['rms_without_piston_tilts_waves'], centered, delta=1e-12)

    def test_invalid_geometry_and_samples(self):
        for args in [(nan, 0), (-1e-6, 0), (0.006, 0), (0, inf), (0, -0.05), (0, -0.1)]:
            with self.subTest(args=args), self.assertRaises(ValueError):
                spherical(*args)
        for option in [dict(index=0), dict(vacuum_m=-1), dict(focus_m=0), dict(chief_waves=nan)]:
            with self.subTest(option=option), self.assertRaises(ValueError):
                spherical(0, 0.1, **option)
        for invalid in (0, -1, 2.5, True):
            with self.assertRaises(ValueError):
                project(lambda x, y: 0, invalid)
        with self.assertRaises(ArithmeticError):
            project(lambda x, y: nan if x > 0 else 0, 1)
