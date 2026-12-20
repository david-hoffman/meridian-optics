"""U100. Check what a browser actually receives in the offline page."""
import base64
import json
from pathlib import Path
import re
import unittest

import long_prescription as lens


class DesktopCheck(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        page = (Path(__file__).resolve().parents[1] / 'Desktop-check.html').read_text(encoding='utf-8')
        cls.original, cls.edited = (base64.b64decode(value, validate=True)
                                    for value in re.findall(r'atob\("([^"]+)"\)', page))

    def test_both_references(self):
        self.assertEqual(self.original, lens.fixture(lens.INITIAL))
        self.assertEqual(json.loads(self.edited), json.loads(lens.fixture(lens.EDITED)))
        lens.verify_edited_bytes(self.edited)

    def test_reject_other_bytes(self):
        # Equivalent JSON with the same size must also fail a byte comparison.
        reformatted = self.edited.replace(b'  ', b' \t', 1)
        self.assertNotEqual(reformatted, self.edited)
        self.assertEqual(json.loads(reformatted), json.loads(self.edited))
        changed = self.edited.replace(str(lens.EDITED).encode(), b'48.93712567890124', 1)
        self.assertNotEqual(json.loads(changed), json.loads(self.edited))
        for data in (self.original, changed, reformatted, self.edited[:-1]):
            with self.subTest(size=len(data)), self.assertRaisesRegex(ValueError, 'Save As bytes'):
                lens.verify_edited_bytes(data)
