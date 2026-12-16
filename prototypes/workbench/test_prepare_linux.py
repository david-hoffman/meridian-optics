"""U49 offline checks. Requires the original locked Linux Cargo cache."""
from hashlib import sha256
import io
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import tomllib
import unittest
from unittest.mock import patch

import prepare_linux as prep


class Preparation(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.dest = Path(scratch.name).resolve() / "private source"

    def test_repeatable_locked_delta(self):
        first = prep.prepare(self.dest)
        # A relative cache path must still resolve after Cargo changes directory.
        with patch.dict(os.environ, {"CARGO_HOME": os.path.relpath(prep.cargo_home())}):
            second = prep.prepare(first.with_name("other"))
        self.assertEqual(prep.tree_digest(first), prep.tree_digest(second))
        prep.verify(first)
        self.assertFalse((first / prep.APP / "target").exists())
        self.assertFalse(any(p.suffix in (".crate", ".svg", ".png") for p in first.rglob("*")))

        def packages(root):
            return tomllib.loads((root / prep.APP / "Cargo.lock").read_text())["package"]

        expected = packages(prep.ROOT)
        plasma = "wayland-protocols-plasma"
        expected.remove(next(p for p in expected if p["name"] == plasma))
        winit = next(p for p in expected if p["name"] == "winit")
        self.assertEqual(winit.pop("checksum"), prep.ARCHIVE_SHA256)
        self.assertTrue(winit.pop("source").startswith("registry+"))
        winit["dependencies"].remove(plasma)
        self.assertEqual(packages(first), expected)
        source = first / prep.WINIT
        self.assertEqual(sha256((source / "LICENSE").read_bytes()).hexdigest(),
                         "6dc0e068dcf3a5bc8e054205b85b7720e1d49265bbc64bf515d2cf79197df69a")
        self.assertEqual(sha256((source / "src/keyboard.rs").read_bytes()).hexdigest(),
                         "fb1400750fb0c6d376415e642c837e0e8ded95f55ba03a8889d336d180620394")
        self.assertIn(prep.REVISION, (source / "MERIDIAN-CHANGES.txt").read_text())
        self.assertFalse((source / prep.WAYLAND / "types/kwin_blur.rs").exists())
        for name in ("Cargo.toml", "Cargo.toml.orig", f"{prep.WAYLAND}/state.rs",
                     f"{prep.WAYLAND}/types/mod.rs", f"{prep.WAYLAND}/window/state.rs"):
            self.assertIn("Modified by Meridian", (source / name).read_text().splitlines()[0])

    def test_pins_before_parsing(self):
        manifest = (prep.ROOT / prep.APP / "Cargo.toml").read_bytes()
        lock = (prep.ROOT / prep.APP / "Cargo.lock").read_bytes()
        for inputs in ((manifest + b" ", lock), (manifest, lock + b" ")):
            with self.assertRaises(ValueError):
                prep.pair(*inputs)
        with patch.object(tarfile, "open", side_effect=AssertionError), self.assertRaises(ValueError):
            prep.patched(b"unverified")

    def test_malformed_tar(self):
        for offset, kind in (("../escape", tarfile.REGTYPE), ("link", tarfile.SYMTYPE),
                             ("link", tarfile.LNKTYPE), ("/outside", tarfile.REGTYPE)):
            with self.subTest(offset=offset, kind=kind):
                raw = io.BytesIO()
                with tarfile.open(fileobj=raw, mode="w:gz") as tar:
                    member = tarfile.TarInfo(str(Path(prep.CRATE) / offset))
                    member.type = kind
                    tar.addfile(member)
                data = raw.getvalue()
                with patch.object(prep, "ARCHIVE_SHA256", sha256(data).hexdigest()):
                    with self.assertRaisesRegex(ValueError, "Unexpected winit"):
                        prep.upstream(data)

    def test_drift_or_link(self):
        root = prep.prepare(self.dest)
        for relative in ("LICENSE", prep.APP / "Cargo.lock", prep.APP / "Cargo.toml",
                         prep.WINIT / "LICENSE", prep.ATSPI / "LICENSE-MIT",
                         prep.WINIT / prep.WAYLAND / "window/state.rs"):
            path = root / relative
            raw = path.read_bytes()
            path.write_bytes(raw + b" ")
            with self.assertRaises(ValueError):
                prep.verify(root)
            path.write_bytes(raw)
        (root / prep.WINIT / "link").symlink_to(root / "LICENSE")
        with self.assertRaisesRegex(ValueError, "Unexpected"):
            prep.verify(root)

    def test_no_publication_on_graph_failure(self):
        with patch.object(subprocess, "check_output", return_value="winit v0.30.13\tx11\n"):
            with self.assertRaisesRegex(ValueError, "Unexpected path"):
                prep.prepare(self.dest)
        with patch.object(subprocess, "check_output", return_value="wayland-client v0.31.15\t\n"):
            with self.assertRaisesRegex(ValueError, "Linux dependency graph"):
                prep.prepare(self.dest)
        self.assertEqual(list(self.dest.parent.iterdir()), [])

    def test_preexisting_paths_and_missing_cache(self):
        parent = self.dest.parent
        with patch.object(prep, "cargo_home", return_value=parent / "empty"):
            for path in (parent, prep.ROOT / "new", parent / "empty/new", self.dest):
                with self.subTest(path=path), self.assertRaises(ValueError):
                    prep.prepare(path)
        self.assertEqual(list(parent.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
