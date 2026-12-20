"""W10. Controls for the coupled sag and slope regression check."""

from collections import Counter
from decimal import Decimal, localcontext
import math
import struct
import unittest

from check_profile import check
from profile_reference import Case, profile, stationary


EXACT = Case('stationary', 7., 47., 1., 0., (.125, -.25))
ROUNDED = Case('stationary', 1., -2., 1., 0., (-.8890872965260114, .47487373415291634))


def reply(case, point):
    line = 'Ok ' + ' '.join(struct.pack('>d', x).hex() for x in point)
    check(case, line, Counter(), Counter())


class StationaryProfile(unittest.TestCase):
    def test_controls_and_distinct_cases(self):
        fixtures = set(stationary())
        self.assertEqual(len(fixtures), 4320)
        self.assertIn(EXACT, fixtures)
        self.assertIn(ROUNDED, fixtures)
        # Base sag 1/8, radial slope 1. Both cancel exactly.
        self.assertEqual(profile(EXACT, 110), ('Ok', 1., (0., 0., 0., -1.)))
        # For K = -2 and R = 1, the base sag is sqrt(1+h²) - 1.
        with localcontext() as ctx:
            ctx.prec = 90
            a, c = map(Decimal, ROUNDED.even)
            root = Decimal(2).sqrt()
            sag = root - 1 + a + c
            slope = 1/root + 4*a + 6*c
            length = (1 + slope*slope).sqrt()
            point = float(sag), float(slope/length), 0., float(-1/length)
        self.assertGreater(point[0], 0.)
        self.assertGreater(point[1], 0.)
        self.assertEqual(profile(ROUNDED, 110), ('Ok', 1., point))

    def test_small_component_and_zero_limits(self):
        _, _, (sag, x, y, z) = profile(ROUNDED, 110)
        reply(ROUNDED, (sag, x + 4*math.ulp(x), y, z))
        for wrong in (0., -x, x + 5*math.ulp(x)):
            with self.subTest(wrong=wrong), self.assertRaisesRegex(ValueError, 'stationary Nx'):
                reply(ROUNDED, (sag, wrong, y, z))
        with self.assertRaisesRegex(ValueError, 'stationary sag'):
            reply(EXACT, (math.ulp(0.), 0., 0., -1.))


if __name__ == '__main__':
    unittest.main()
