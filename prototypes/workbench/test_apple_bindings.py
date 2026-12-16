"""U51. Exercise offline prediction against the locked Cargo graphs and small mutations."""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import apple_bindings as audit


class AppleBindings(unittest.TestCase):
    def test_archives_and_targets(self):
        actual = audit.predict()["targets"]
        self.assertEqual(sorted(actual), ["aarch64-apple-darwin", "x86_64-apple-darwin"])
        arm, intel = actual.values()
        self.assertEqual(arm, intel)
        self.assertEqual(
            [(c["crate"], c["version"], len(c["paths"]), c["packaged"]) for c in arm],
            [
                ("dispatch2", "0.3.1", 1, 1),
                ("objc2-app-kit", "0.2.2", 31, 279),
                ("objc2-app-kit", "0.3.2", 18, 294),
                ("objc2-core-foundation", "0.3.2", 21, 46),
                ("objc2-core-graphics", "0.3.2", 10, 50),
                ("objc2-foundation", "0.2.2", 35, 168),
                ("objc2-foundation", "0.3.2", 30, 171),
            ],
        )
        old, new = arm[1:3]
        self.assertIn("src/generated/NSEvent.rs", old["paths"])
        self.assertNotIn("src/generated/NSEvent.rs", new["paths"])
        self.assertIn("src/generated/NSPasteboard.rs", new["paths"])

    def test_generated_module_shape(self):
        root = Path("src/generated/mod.rs")
        child = root.with_name("NSView.rs")
        gate = b'#[cfg(feature = "NSView")]\n#[path = "NSView.rs"]\nmod __NSView;\n'
        lib = (Path("src/lib.rs"), b"mod generated;\n")
        files = [lib, (root, gate), (child, b"")]
        self.assertEqual(audit.modules(files), {"NSView"})
        for broken in [
            files[:-1], files[1:], [*files, (child, b"")],
            [*files, (root.with_name("stray.rs"), b"")],
            [(lib[0], b'#[cfg(feature = "generated")]\n' + lib[1]), *files[1:]],
            [(lib[0], b'#[cfg(unix)]\n// comment\n' + lib[1]), *files[1:]],
            [(lib[0], b'#![cfg(unix)]\nmod previous;\n' + lib[1]), *files[1:]],
            [lib, (root, b'#[cfg(unix)]\n\n' + gate), (child, b"")],
            [lib, (root, b'#![cfg(unix)]\nextern "C" {}\n' + gate), (child, b"")],
            [lib, (root, gate + gate), (child, b"")],
            [lib, (root, gate.replace(b'"NSView"', b'"Other"')), (child, b"")],
            [lib, (root, gate.replace(b'mod __NSView;', b'mod __Other;')), (child, b"")],
            [lib, (root, b'#[cfg(target_arch = "aarch64")]\n' + gate), (child, b"")],
        ]:
            with self.subTest(broken=broken), self.assertRaises(ValueError):
                audit.modules(broken)

    def test_feature_drift(self):
        row = "objc2-app-kit v0.3.2\tstd,NSView"
        with patch.object(audit, "CRATES", {("objc2-app-kit", "0.3.2")}):
            self.assertEqual(audit.enabled(f"{row}\n{row} (*)\n"),
                             {("objc2-app-kit", "0.3.2"): ["NSView", "std"]})
            for tree in ("", row.replace("v0.3.2", "v9.9.9"), row + "\n" + row + ",NSImage"):
                with self.subTest(tree=tree), self.assertRaises(ValueError):
                    audit.enabled(tree)

    def test_check_is_read_only(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "prediction.json"
            with self.assertRaises(FileNotFoundError):
                audit.write_or_check(path, b"new", True)
            audit.write_or_check(path, b"old", False)
            audit.write_or_check(path, b"old", True)
            with self.assertRaises(ValueError):
                audit.write_or_check(path, b"new", True)
            self.assertEqual(path.read_bytes(), b"old")


if __name__ == "__main__":
    unittest.main()
