"""U49 and U65 offline checks. Requires the original locked Linux Cargo cache."""
from hashlib import sha256
import io
import json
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
        misc = next(p for p in expected if p["name"] == "wayland-protocols-misc")
        self.assertEqual(misc["version"], "0.3.12")
        self.assertEqual(misc.pop("checksum"), prep.MISC_ARCHIVE_SHA256)
        self.assertTrue(misc.pop("source").startswith("registry+"))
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

    def test_misc_retains_the_other_protocols_and_notices(self):
        archive, = prep.cargo_home().glob(f"registry/cache/*/{prep.MISC_CRATE}.crate")
        self.assertEqual(sha256(archive.read_bytes()).hexdigest(), prep.MISC_ARCHIVE_SHA256)
        with tarfile.open(archive) as tar:
            original = {Path(m.name).relative_to(prep.MISC_CRATE): tar.extractfile(m).read()
                        for m in tar}
        original.pop(Path("Cargo.lock"))
        original.pop(Path("protocols/server-decoration.xml"))
        lib = original.pop(Path("src/lib.rs"))
        root = prep.prepare(self.dest) / prep.MISC
        staged = {p.relative_to(root): p.read_bytes() for p in root.rglob("*") if p.is_file()}
        changes = staged.pop(Path("MERIDIAN-CHANGES.txt")).decode()
        for term in (prep.MISC_REVISION, prep.MISC_ARCHIVE_SHA256,
                     "LICENSE.txt", "server-decoration.xml"):
            self.assertIn(term, changes)
        header, body = staged.pop(Path("src/lib.rs")).split(b"\n", 1)
        self.assertIn(b"Modified by Meridian U65", header)
        self.assertEqual(body, lib[:lib.index(b"pub mod server_decoration {")])
        self.assertEqual(staged, original)
        self.assertEqual({p.name for p in staged if p.suffix == ".xml"},
                         {"gtk-primary-selection.xml", "input-method-unstable-v2.xml",
                          "virtual-keyboard-unstable-v1.xml"})
        self.assertEqual(sha256(staged[Path("LICENSE.txt")]).hexdigest(),
                         "1cb6f4dee8c649f175736380495f0af0c753c87f22d50931692968bb24bf2161")
        self.assertEqual(json.loads(staged[Path(".cargo_vcs_info.json")]),
                         {"git": {"sha1": prep.MISC_REVISION}, "path_in_vcs": "wayland-protocols-misc"})
        with patch.object(prep, "MISC_REVISION", "unreviewed"):
            with self.assertRaisesRegex(ValueError, "provenance"):
                prep.patched_misc(archive.read_bytes())

    def test_pins_before_parsing(self):
        manifest = (prep.ROOT / prep.APP / "Cargo.toml").read_bytes()
        lock = (prep.ROOT / prep.APP / "Cargo.lock").read_bytes()
        for inputs in ((manifest + b" ", lock), (manifest, lock + b" ")):
            with self.assertRaises(ValueError):
                prep.pair(*inputs)
        for prepare in (prep.patched, prep.patched_misc):
            with patch.object(tarfile, "open", side_effect=AssertionError):
                with self.assertRaises(ValueError):
                    prepare(b"unverified")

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
                         prep.WINIT / prep.WAYLAND / "window/state.rs", prep.MISC / "src/lib.rs",
                         prep.MISC / "LICENSE.txt", prep.MISC / "MERIDIAN-CHANGES.txt",
                         prep.MISC / "protocols/input-method-unstable-v2.xml"):
            path = root / relative
            raw = path.read_bytes()
            path.write_bytes(raw + b" ")
            with self.assertRaises(ValueError):
                prep.verify(root)
            path.write_bytes(raw)
        removed = root / prep.MISC / "protocols/server-decoration.xml"
        removed.write_bytes(b"restored")
        with self.assertRaisesRegex(ValueError, "wayland-protocols-misc"):
            prep.verify(root)
        removed.unlink()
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

    def test_missing_or_ambiguous_misc_archive(self):
        cache = self.dest.parent / "cache"
        registry = cache / "registry/cache"
        for name in ("one", "two"):
            (registry / name).mkdir(parents=True)
        (registry / "one" / f"{prep.CRATE}.crate").touch()
        with patch.object(prep, "cargo_home", return_value=cache):
            with self.assertRaisesRegex(ValueError, "one cached wayland-protocols-misc"):
                prep.prepare(self.dest)
            for name in ("one", "two"):
                (registry / name / f"{prep.MISC_CRATE}.crate").touch()
            with self.assertRaisesRegex(ValueError, "one cached wayland-protocols-misc"):
                prep.prepare(self.dest)
        self.assertEqual(list(self.dest.parent.iterdir()), [cache])

    def test_preexisting_paths_and_missing_cache(self):
        parent = self.dest.parent
        with patch.object(prep, "cargo_home", return_value=parent / "empty"):
            for path in (parent, prep.ROOT / "new", parent / "empty/new", self.dest):
                with self.subTest(path=path), self.assertRaises(ValueError):
                    prep.prepare(path)
        self.assertEqual(list(parent.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
