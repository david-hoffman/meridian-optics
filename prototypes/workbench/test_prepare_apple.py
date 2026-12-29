"""U77 offline checks. Requires locked Linux and both Darwin Cargo caches."""
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import tomllib
import unittest
from unittest.mock import patch

import prepare_apple as prep


class Preparation(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.dest = Path(scratch.name).resolve() / "private source"

    def test_locked_delta_and_active_features(self):
        root = prep.prepare(self.dest)
        with patch.dict(os.environ, {"CARGO_HOME": os.path.relpath(prep.cargo_home())}):
            second = prep.prepare(root.with_name("other"))
        self.assertEqual(prep.tree_digest(root), prep.tree_digest(second))
        fixture = Path("data/validation/critical-angle.json")
        self.assertEqual((root / fixture).read_bytes(), (prep.ROOT / fixture).read_bytes())
        self.assertFalse((root / prep.APP / "target").exists())
        self.assertFalse(any(p.name == ".cargo" or p.suffix == ".crate" for p in root.rglob("*")))

        def packages(base):
            return tomllib.loads((base / prep.APP / "Cargo.lock").read_text())["package"]

        expected = packages(prep.ROOT)
        expected.remove(next(p for p in expected if p["name"] == "dispatch"))
        foundation = next(p for p in expected
                          if p["name"] == "objc2-foundation" and p["version"] == "0.2.2")
        self.assertEqual(foundation.pop("checksum"), prep.ARCHIVE_SHA256)
        self.assertTrue(foundation.pop("source").startswith("registry+"))
        deps = foundation["dependencies"]
        deps[deps.index("dispatch")] = "dispatch2"
        self.assertEqual(packages(root), expected)

        for target in (*prep.APPLE, prep.LINUX):
            output = subprocess.check_output(
                ["cargo", "tree", "--locked", "--offline", "--target", target, "--color", "never",
                 "--edges", "normal,build", "--prefix", "none", "--format", "{p}\t{f}"],
                cwd=prep.ROOT / prep.APP, text=True,
                env=dict(os.environ, CARGO_HOME=str(prep.cargo_home())),
            )
            stock = set()
            for line in output.splitlines():
                name, features = line.removesuffix(" (*)").split("\t")
                stock.add(" ".join(name.split()[:2]) + "\t" + features)
            if target in prep.APPLE:
                stock.remove("dispatch v0.2.0\t")
            self.assertEqual(prep.graph(root, target), stock, target)

    def test_private_inputs_and_preserved_bindings(self):
        archive, = prep.cargo_home().glob(f"registry/cache/*/{prep.CRATE}.crate")
        self.assertEqual(sha256(archive.read_bytes()).hexdigest(), prep.ARCHIVE_SHA256)
        with tarfile.open(archive) as tar:
            original = {str(Path(m.name).relative_to(prep.CRATE)): tar.extractfile(m).read()
                        for m in tar}
        original.pop("Cargo.lock")
        root = prep.prepare(self.dest) / prep.FOUNDATION
        staged = {str(p.relative_to(root)): p.read_bytes() for p in root.rglob("*") if p.is_file()}
        changes = staged.pop("MERIDIAN-CHANGES.txt").decode()
        for term in (prep.REVISION, prep.ARCHIVE_SHA256, "LICENSE.txt", "dispatch2", "Apple SDK"):
            self.assertIn(term, changes)
        self.assertEqual(sha256(staged.pop("LICENSE.txt")).hexdigest(),
                         "e353f37b12aefbb9f9b29490e837cfee05d9bda70804b3562839a3285c1df1e5")
        for name in ("Cargo.toml", "Cargo.toml.orig", "Cargo.modified.toml"):
            original.pop(name)
            manifest = tomllib.loads(staged.pop(name).decode())
            self.assertEqual(manifest["features"]["dispatch"], ["dep:dispatch2"])
            self.assertNotIn("dispatch", manifest["dependencies"])
            self.assertEqual(manifest["dependencies"]["dispatch2"], {
                "version": "=0.3.1", "optional": True, "features": ["alloc", "objc2"],
                "default-features": False,
            })
        thread = original.pop("src/thread.rs")
        new = staged.pop("src/thread.rs")
        start = thread.index(b"    if let Some(mtm)", thread.index(b"pub fn run_on_main"))
        suffix = thread[thread.index(b"\n}", start):]
        self.assertTrue(new.startswith(thread[:start]) and new.endswith(suffix))
        body = new[start:-len(suffix)]
        self.assertIn(b"dispatch2::run_on_main(|_| MainThreadMarker::new().map(f))", body)
        self.assertNotIn(b"unsafe", body)
        self.assertEqual(sum(p.startswith("src/generated/") for p in original), 168)
        self.assertEqual(staged, original)

    def test_drift_or_link(self):
        root = prep.prepare(self.dest)
        for relative in ("LICENSE", prep.ATSPI / "LICENSE-MIT", prep.APP / "Cargo.toml",
                         prep.APP / "Cargo.lock", prep.FOUNDATION / "src/thread.rs",
                         prep.FOUNDATION / "src/generated/NSThread.rs", prep.FOUNDATION / "Cargo.toml",
                         prep.FOUNDATION / "LICENSE.txt", prep.FOUNDATION / "MERIDIAN-CHANGES.txt"):
            path = root / relative
            raw = path.read_bytes()
            path.write_bytes(raw + b" ")
            with self.subTest(path=path), self.assertRaises(ValueError):
                prep.verify(root)
            path.write_bytes(raw)
        (root / prep.FOUNDATION / "link").symlink_to(root / "LICENSE")
        with self.assertRaisesRegex(ValueError, "Unexpected"):
            prep.verify(root)

    def test_pin_before_parsing_and_check_revision(self):
        manifest = (prep.ROOT / prep.APP / "Cargo.toml").read_bytes()
        lock = (prep.ROOT / prep.APP / "Cargo.lock").read_bytes()
        for inputs in ((manifest + b" ", lock), (manifest, lock + b" ")):
            with self.assertRaises(ValueError):
                prep.pair(*inputs)
        with patch.object(tarfile, "open", side_effect=AssertionError), self.assertRaises(ValueError):
            prep.patched(b"unverified")
        with patch.object(prep, "REVISION", "unknown"), self.assertRaisesRegex(ValueError, "provenance"):
            prep.prepare(self.dest)
        self.assertEqual(list(self.dest.parent.iterdir()), [])

    def test_abort_on_unexpected_paths_or_features(self):
        with patch.object(subprocess, "check_output", return_value="objc2-foundation v0.2.2\tdispatch\n"):
            with self.assertRaisesRegex(ValueError, "Unexpected path"):
                prep.prepare(self.dest)
        graph = prep.graph
        for target in (*prep.APPLE, prep.LINUX):
            def changed(root, t):
                return graph(root, t) | ({"changed"} if t == target else set())

            with patch.object(prep, "graph", changed), self.assertRaisesRegex(ValueError, target):
                prep.prepare(self.dest)
        self.assertEqual(list(self.dest.parent.iterdir()), [])

    def test_destinations_and_cache(self):
        parent = self.dest.parent
        cache = parent / "empty"
        with patch.object(prep, "cargo_home", return_value=cache):
            for path in (parent, prep.ROOT / "new", cache / "new", self.dest):
                with self.subTest(path=path), self.assertRaises(ValueError):
                    prep.prepare(path)
            for name in ("a", "b"):
                folder = cache / "registry/cache" / name
                folder.mkdir(parents=True)
                (folder / f"{prep.CRATE}.crate").touch()
            with self.assertRaisesRegex(ValueError, "one cached"):
                prep.prepare(self.dest)
        self.assertEqual(list(parent.iterdir()), [cache])


if __name__ == "__main__":
    unittest.main()
