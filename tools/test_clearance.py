"""W11. An isolated crossing, exact touch and deliberately invalid reports."""

from fractions import Fraction
import unittest

from check_clearance import verify
from clearance_reference import exact_minimum, pairs, sheet


class Clearance(unittest.TestCase):
    def test_every_exact_minimum_by_factorization(self):
        for label, _, left, right in pairs():
            with self.subTest(pair=label):
                self.check_factorization(left, right)

    def check_factorization(self, left, right):
        _, _, u, minimum, _, _ = exact_minimum(left, right)
        end = Fraction(min(left[1], right[1])) ** 2
        self.assertTrue(0 <= u <= end)

        def height(s, x):
            z, _, radius, a, b = map(Fraction, s)
            return z + (x/(2*radius) if radius else 0) + (a + x*b)*x*x

        def excess(x):
            return height(right, x) - height(left, x) - minimum

        def factor(x):
            if u == 0:
                return x
            if u == end:
                return end - x
            return (x-u)**2

        self.assertEqual(excess(u), 0)
        # Interpolate the remaining quadratic away from the possible roots.
        p, q, r = (excess(x)/factor(x) for x in map(Fraction, (-1, -2, -3)))
        a = (p - 2*q + r) / 2
        b = p - q + 3*a
        c = p + b - a
        if 0 < u < end:
            self.assertEqual(a, 0)
        # Both sides have degree at most three. Four points prove equality.
        for x in map(Fraction, (-1, -2, -3, -4)):
            self.assertEqual(excess(x), factor(x)*(a*x*x + b*x + c))
        self.assertGreaterEqual(min(c, a*end*end + b*end + c), 0)
        if a > 0 and -2*a*end < b < 0:
            self.assertGreaterEqual(4*a*c, b*b)

    def test_interior_peak(self):
        front = sheet(0, 2, 0, .25, -.0625)
        rear = sheet(.5, 2)
        case = exact_minimum(front, rear)
        self.assertEqual(case, ('cross', 'interior', Fraction(8, 3),
                                Fraction(-5, 54), Fraction(1, 2), Fraction(1, 2)))
        self.assertEqual(verify(front, rear, 'cross', 'conflict 1.5'), 'conflict')
        for reply in ('clear', 'conflict 0', 'conflict 2', 'conflict 3', 'conflict nan',
                      'unresolved -1 1', 'unresolved 2 2', 'unresolved 0 inf',
                      'unresolved 0 3', 'unresolved 1 0', '', 'uncertain'):
            with self.subTest(reply=reply), self.assertRaises(ValueError):
                verify(front, rear, 'cross', reply)

    def test_touch_cannot_be_clear(self):
        front, rear = sheet(0, 2, 0, 3, -2), sheet(1, 2)
        self.assertEqual(exact_minimum(front, rear)[:4], ('touch', 'interior', 1, 0))
        with self.assertRaises(ValueError):
            verify(front, rear, 'touch', 'clear')
        self.assertEqual(verify(front, rear, 'touch', 'unresolved 0.5 1'), 'unresolved')
        narrow = sheet(1, .5)
        self.assertEqual(exact_minimum(front, narrow)[:2], ('clear', 'rim'))
        with self.assertRaises(ValueError):
            verify(front, narrow, 'clear', 'conflict 0.5')
