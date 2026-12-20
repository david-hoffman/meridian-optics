"""G06. Negative controls for the archived retry comparison."""

import contextlib
import io
import unittest
from unittest.mock import Mock

import retry_reference as reference


class RetryReference(unittest.TestCase):
    def test_tampered_evidence(self):
        lines = (reference.HERE / 'g06-vulkan.txt').read_text(encoding='utf-8').splitlines()
        original = lines[1]
        self.assertIn('cpu=transmitted', original)
        for old, new in [('launch=934118', 'launch=934119'), ('id=934118', 'id=934170'),
                         ('guard=S10', 'guard=S1'), ('reason=rim', 'reason=input'),
                         ('cpu=transmitted', 'cpu=Clipped@S10'),
                         ('0.000453', '0.000454'), ('0.00045323262209111124', 'nan')]:
            with self.subTest(old=old), contextlib.redirect_stdout(io.StringIO()):
                lines[1] = original.replace(old, new)
                self.assertNotEqual(lines[1], original)
                log = Mock()
                log.read_text.return_value = '\n'.join(lines)
                with self.assertRaises(ValueError):
                    reference.verify(log)

    def test_missing_duplicate_or_reordered_records(self):
        lines = (reference.HERE / 'g06-vulkan.txt').read_text(encoding='utf-8').splitlines()
        for rows in [[], [lines[1]] * 2, [lines[2], lines[1]]]:
            log = Mock()
            log.read_text.return_value = '\n'.join(lines[:1] + rows + lines[3:])
            with self.assertRaises(ValueError), contextlib.redirect_stdout(io.StringIO()):
                reference.verify(log)


if __name__ == '__main__':
    unittest.main()
