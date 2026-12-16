"""I16. Fail closed on a damaged historical report or an ambiguous key."""
import math
import unittest

import trace_evidence as evidence


class ManifestChecks(unittest.TestCase):
    def test_key_types_and_summary_values_are_exact(self):
        recorded = {'worst': [0, 0, 'area', 3], 'signed_worst': -2e-17}
        evidence.replay(recorded, recorded)
        for key in [[False, 0, 'area', 3], [0, 0.0, 'area', 3], [0, 0, 'area'],
                    [0, 0, 'fan', 3], [0, 0, 'area', 4]]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                evidence.replay(dict(recorded, worst=key), recorded)
        for bad in [{'worst': recorded['worst']}, dict(recorded, signed_worst=2e-17)]:
            with self.assertRaises(ValueError):
                evidence.replay(bad, recorded)

    def test_rms_rounding_allowance_does_not_apply_to_worst_values(self):
        x = 1.23e-17
        step = math.ulp(x)
        for name in ('rms', 'rms_m'):
            evidence.replay({name: x + 4 * step}, {name: x})
            with self.assertRaises(ValueError):
                evidence.replay({name: x + 5 * step}, {name: x})
        with self.assertRaises(ValueError):
            evidence.replay({'max_abs': x + step}, {'max_abs': x})

    def test_reject_ambiguous_json(self):
        for text in ['{"a":{"id":0,"id":1}}', '{"rms":NaN}', '{"rms":-Infinity}', '{"rms":1e999}']:
            with self.subTest(text=text), self.assertRaises(ValueError):
                evidence.manifest_json(text)
