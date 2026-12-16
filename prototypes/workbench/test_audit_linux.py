"""U49 diagnostic controls, using only the original locked Linux cache."""

import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import audit_linux as audit
import notices
import prepare_linux as prep


class LinuxAudit(unittest.TestCase):
    def test_prepared_inventory_keeps_shared_lgpl(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = prep.prepare(Path(tmp) / "test stage")
            audit.inventory(root)
            original = notices.supplements

            def without_lgpl(key, texts, shared):
                if key != notices.MISC:
                    original(key, texts, shared)

            with (patch.object(notices, "supplements", without_lgpl),
                  self.assertRaisesRegex(ValueError, "changed prepared Linux inventory")):
                audit.inventory(root)
            (root / prep.APP / "Cargo.lock").write_bytes((prep.ROOT / prep.APP / "Cargo.lock").read_bytes())
            with self.assertRaisesRegex(ValueError, "Plasma in prepared lockfile"):
                audit.inventory(root)

    def test_only_plasma_is_removed(self):
        old = {notices.PLASMA: {"client,wayland-client"},
               audit.WINIT: {"wayland,wayland-protocols-plasma,x11"},
               notices.ATSPI: {""}}
        new = {audit.WINIT: {"wayland,x11"}, notices.ATSPI: {""}}
        audit.compare_features(old, new)
        for wrong in (old, {audit.WINIT: {"wayland,x11"}}, {**new, audit.WINIT: {"x11"}}):
            with self.assertRaises(ValueError):
                audit.compare_features(old, wrong)

    def test_independent_symbol_and_byte_controls(self):
        symbols = b"\n".join(audit.SYMBOLS)
        data = b"\0".join(audit.PROTOCOLS)
        audit.markers(symbols, data)
        for token in audit.FORBIDDEN:
            for pair in [(symbols + token, data), (symbols, data + token)]:
                with self.assertRaisesRegex(ValueError, "Forbidden"):
                    audit.markers(*pair)
        for marker in (*audit.SYMBOLS, *audit.PROTOCOLS):
            with self.assertRaisesRegex(ValueError, "Missing positive"):
                audit.markers(symbols.replace(marker, b""), data.replace(marker, b""))

    def make_output(self, profile):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name).resolve() / "private copy"
        release = root / prep.APP / "target" / profile
        deps = release / "deps"
        deps.mkdir(parents=True)
        binary = release / "meridian-workbench"
        binary.write_bytes(b"test")
        (deps / "meridian_workbench-123").write_bytes(b"test")
        for dep, source in [(binary.with_suffix(".d"), prep.APP / "src/main.rs"),
                            (deps / "winit-123.d", prep.WINIT / "src/lib.rs"),
                            (deps / "accesskit_atspi_common-123.d", prep.ATSPI / "src/lib.rs")]:
            dep.write_bytes(b"target: " + bytes(root / source).replace(b" ", b"\\ ") + b"\n")
        return root, binary, deps

    def test_mixed_artifacts_and_escaped_spaces(self):
        root, binary, deps = self.make_output("release")
        self.assertEqual(audit.artifact(root, binary), binary)
        (deps / "winit-old.d").write_bytes(b"target: /other/src/lib.rs\n")
        with self.assertRaisesRegex(ValueError, "mixed build origins"):
            audit.artifact(root, binary)
        binary.write_bytes(b"replacement")
        with self.assertRaisesRegex(ValueError, "matching Cargo output"):
            audit.artifact(root, binary)

    def test_links_and_pipes_are_never_build_evidence(self):
        read = Path.read_bytes

        def guarded(path):
            if not path.is_file():
                self.fail(f"Would block reading {path}")
            return read(path)

        with patch.object(Path, "read_bytes", guarded):
            for profile in ["release", f"{prep.TARGET}/release"]:
                root, binary, deps = self.make_output(profile)
                candidate = deps / "meridian_workbench-123"
                # A matching file with a non-Cargo suffix is not a fallback.
                (deps / "meridian_workbench-copy").write_bytes(binary.read_bytes())
                self.assertEqual(audit.artifact(root, binary), binary)
                for item in (candidate, deps, binary, binary.with_suffix(".d"),
                             deps / "winit-123.d", deps / "accesskit_atspi_common-123.d"):
                    saved = item.with_name(item.name + ".saved")
                    item.rename(saved)
                    for kind in ("symlink", "fifo"):
                        with self.subTest(item=item, kind=kind):
                            if kind == "symlink":
                                item.symlink_to(binary if item == candidate else saved)
                            else:
                                os.mkfifo(item)
                            with self.assertRaises(ValueError):
                                audit.artifact(root, binary)
                            if item == binary:
                                with self.assertRaisesRegex(ValueError, "regular file"):
                                    audit.binary(binary)
                            item.unlink()
                    saved.rename(item)


if __name__ == "__main__":
    unittest.main()
