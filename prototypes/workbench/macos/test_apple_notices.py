"""U83. Use the locked cargo caches, without requiring any Apple hardware."""
from hashlib import sha256
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import apple_notices as audit


class AppleNotices(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        temp = tempfile.TemporaryDirectory(prefix='private apple notices ')
        cls.addClassCleanup(temp.cleanup)
        cls.base = Path(temp.name).resolve()
        cls.root = audit.prep.prepare(cls.base / 'prepared source')

    def test_offline_inventory_matches_the_private_graph(self):
        body = audit.body(self.root)
        text = body.decode()
        self.assertEqual(sha256(body).hexdigest(), audit.BODY_SHA256)
        self.assertEqual(text.count('  •  macOS\n'), 142)
        for expected in ['Redistribution review pending', 'Apple SDK', 'aarch64-apple-darwin',
                         'dispatch2 0.3.1  •  macOS', 'objc2-foundation 0.2.2  •  macOS',
                         audit.prep.ARCHIVE_SHA256, audit.prep.FOUNDATION_SHA256,
                         audit.prep.APPLE_GRAPH, audit.prep.CHANGES, audit.n.OBJC_MIT,
                         'epaint_default_fonts', 'SIL OPEN FONT LICENSE']:
            self.assertTrue(expected in text, expected[:80])
        for missing in ['\ndispatch 0.2.0  •', 'crates/dispatch/0.2.0', 'wayland-protocols-plasma',
                        'accesskit_atspi_common', str(self.base), str(audit.prep.ROOT)]:
            self.assertFalse(missing in text, missing)
        other = audit.prep.prepare(self.base / 'independent repeat')
        self.assertEqual(body, audit.body(other))

    def test_only_legacy_dispatch_leaves_the_stock_mac_inventory(self):
        stock, platforms = audit.n.graph()
        original = {key for key, labels in platforms.items() if 'macOS' in labels}
        private = audit.packages(self.root)
        self.assertEqual(set(private), original - {('dispatch', '0.2.0')})
        self.assertEqual({k for k in private if private[k]['source'] != stock[k]['source']},
                         {audit.FOUNDATION})
        for key, package in private.items():
            for field in ('authors', 'license'):
                self.assertEqual(package[field], stock[key][field], (key, field))

    def test_changed_target_graph_rejected(self):
        rows = audit.prep.graph(self.root, audit.TARGET)
        for extra in ['dispatch v0.2.0\t', 'unreviewed v0.1.0\t']:
            with self.subTest(extra=extra), patch.object(audit.prep, 'graph', return_value=rows | {extra}):
                with self.assertRaises(ValueError):
                    audit.body(self.root)

    def test_changed_local_credits_rejected(self):
        root = audit.prep.prepare(self.base / 'modified')
        for name in ('LICENSE.txt', 'MERIDIAN-CHANGES.txt'):
            path = root / audit.prep.FOUNDATION / name
            saved = path.read_bytes()
            path.write_bytes(saved + b'changed')
            with self.assertRaises(ValueError):
                audit.body(root)
            path.write_bytes(saved)

    def test_bind_rejects_changed_release_or_inventory(self):
        binary = self.base / 'fixture'
        binary.write_bytes(b'fixture')
        expected = sha256(b'fixture').hexdigest()
        body = b'notice test fixture\n'
        with patch.object(audit, 'BODY_SHA256', sha256(body).hexdigest()):
            self.assertEqual(audit.bind(binary, expected, body),
                             f'Executable SHA-256  {expected}\n'.encode() + body)
            with self.assertRaises(ValueError):
                audit.bind(binary, expected, body + b'changed')
            binary.write_bytes(b'changed')
            with self.assertRaises(ValueError):
                audit.bind(binary, expected, body)


if __name__ == '__main__':
    unittest.main()
