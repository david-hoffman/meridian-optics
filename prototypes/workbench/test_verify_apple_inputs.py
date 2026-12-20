"""U51. Exercise the pinned rustc dep-info grammar without an Apple SDK."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import verify_apple_inputs as verify


class AppleInputs(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        temp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(temp.cleanup)
        cls.app = Path(temp.name).resolve() / "work bench"
        cls.artifacts = cls.app / "target/debug"
        deps = cls.artifacts / "deps"
        deps.mkdir(parents=True)
        (cls.app / "src").mkdir()
        (cls.app / "src/main.rs").write_bytes(b"fn main() {}")
        cls.exe = cls.artifacts / "meridian-workbench"
        cls.exe.write_bytes(b"fixture")
        cls.output = cls.app / "Cargo.toml"
        cls.output.write_text("")
        crate = "objc2-app-kit-0.2.2"
        cls.src = cls.app / "registry/src/sample" / crate
        cls.archive = cls.app / "registry/cache/sample" / (crate + ".crate")
        cls.archive.parent.mkdir(parents=True)
        (cls.src / "src/generated").mkdir(parents=True)
        (cls.src / "examples").mkdir()
        sources = {
            "Cargo.toml": "",
            "examples/text.rs": "An example",
            "src/lib.rs": ('#![doc = include_str!("../examples/text.rs")]\nmod generated;\n'
                           'pub const TARGET: Option<&str> = option_env!("MACOSX_DEPLOYMENT_TARGET");\n'),
            "src/generated/mod.rs": '#[path = "One.rs"] mod one;\n',
            "src/generated/One.rs": "// Example source\n",
            "src/generated/Other.rs": "// Not read\n",
        }
        with tarfile.open(cls.archive, "w:gz") as tar:
            for name, content in sources.items():
                file = cls.src / name
                file.write_text(content)
                tar.add(file, arcname=f"{crate}/{name}")
        stem = "objc2_app_kit-f0123456789abcde"
        cls.dep = deps / (stem + ".d")
        lib = cls.src / "src/lib.rs"
        subprocess.run(["rustc", "--crate-name", "objc2_app_kit", "--crate-type", "lib",
                        "--emit=dep-info,metadata,link", "--out-dir", deps,
                        "-Cextra-filename=-f0123456789abcde", lib], check=True)
        cls.original = cls.dep.read_bytes()
        cls.release_dir = cls.app / "target" / verify.TARGET / "release"
        shutil.copytree(cls.artifacts, cls.release_dir)
        (cls.release_dir / "deps" / cls.dep.name).write_bytes(
            cls.original.replace(bytes(cls.artifacts), bytes(cls.release_dir)))
        cls.package = verify.REGISTRY + "#objc2-app-kit@0.2.2"
        cls.prediction = {
            "crate": "objc2-app-kit", "version": "0.2.2", "features": ["One"],
            "archive_sha256": sha256(cls.archive.read_bytes()).hexdigest(),
            "paths": ["src/generated/One.rs", "src/generated/mod.rs"], "packaged": 3,
        }
        cls.binding = dict(
            reason="compiler-artifact", package_id=cls.package,
            manifest_path=str(cls.src / "Cargo.toml"), features=["One"],
            target=dict(name="objc2_app_kit", kind=["lib"], src_path=str(lib)),
            profile=dict(test=False), fresh=True,
            filenames=[str(deps / f"lib{stem}.{extension}") for extension in ("rlib", "rmeta")])
        cls.application = dict(
            reason="compiler-artifact", package_id="path+file:///sample#meridian-workbench@0.1.0",
            target=dict(name="meridian-workbench", kind=["bin"]),
            manifest_path=str(cls.output), profile=dict(test=False), executable=str(cls.exe))
        cls.done = dict(reason="build-finished", success=True)

    def check(self, *messages):
        payload = b"".join(json.dumps(row).encode() + b"\n" for row in messages)
        return verify.compare([self.prediction], payload, self.app, self.artifacts)

    def release(self, library=None, workbench=None, profile=None):
        root = self.release_dir
        flags = dict(test=False, opt_level="3", debug_assertions=False, overflow_checks=False)
        artifact = dict(self.binding, profile=flags,
                        filenames=[str(root / "deps" / Path(f).name) for f in self.binding["filenames"]])
        app = dict(self.application, profile=flags, fresh=False, executable=str(root / verify.APP),
                   filenames=[str(root / verify.APP)], package_id=f"path+{self.app.as_uri()}#{verify.APP}@0.1.0",
                   target=dict(name=verify.APP, kind=["bin"], src_path=str(self.app / "src/main.rs")))
        payload = b"".join(json.dumps(row).encode() + b"\n" for row in
                           (artifact | (library or {}), app | (workbench or {}), self.done))
        return verify.compare([self.prediction], payload, self.app, profile or root, release=True)

    def test_private_dispatch2_requires_the_actual_callback(self):
        crate = self.src.with_name("dispatch2-0.3.1")
        shutil.copytree(self.src, crate)
        (crate / "src/lib.rs").write_text("mod generated; mod main_thread_bound; mod queue; mod utils;\n")
        for stem in ("main_thread_bound", "queue", "utils"):
            (crate / f"src/{stem}.rs").write_bytes(b"// implementation\n")
        files = {p.relative_to(crate): p.read_bytes() for p in crate.rglob("*") if p.is_file()}
        deps = self.release_dir / "deps"
        stem = "dispatch2-0123456789abcdef"
        subprocess.run(["rustc", "--crate-name", "dispatch2", "--crate-type", "lib",
                        "--emit=dep-info,metadata,link", "--out-dir", deps,
                        "-Cextra-filename=-0123456789abcdef", crate / "src/lib.rs"], check=True)
        event = dict(self.binding, manifest_path=str(crate / "Cargo.toml"), fresh=False,
                     target=dict(name="dispatch2", kind=["lib"], src_path=str(crate / "src/lib.rs")),
                     filenames=[str(deps / f"lib{stem}.{ext}") for ext in ("rlib", "rmeta")])
        record = dict(self.prediction, crate="dispatch2", version="0.3.1")
        with patch.object(verify, "archive", return_value=files.items()):
            self.assertEqual(verify.binding(event, record, deps, self.app), event["filenames"][0])
            helper = crate / "src/main_thread_bound.rs"
            helper.write_bytes(b"// replaced\n")
            with self.assertRaisesRegex(verify.Drift, "locked archive"):
                verify.binding(event, record, deps, self.app)
            helper.write_bytes(files[Path("src/main_thread_bound.rs")])
            dep = deps / f"{stem}.d"
            dep.write_bytes(dep.read_bytes().replace(b"src/utils.rs", b"Cargo.toml"))
            with self.assertRaisesRegex(verify.Drift, "dispatch2"):
                verify.binding(event, record, deps, self.app)

    def test_private_foundation_requires_exact_sources_and_thread_input(self):
        # Use real rustc dep-info. The pinned archive and tree hashes are
        # replaced by small offline fixtures only in this test.
        prep = verify.prep
        root = self.app / "private, study"
        crate = root / prep.FOUNDATION
        shutil.copytree(self.src, crate)
        (crate / "src/lib.rs").write_text("mod generated;\nmod thread;\n")
        thread = crate / "src/thread.rs"
        thread.write_text("// Modified thread source\n")
        source = {p.relative_to(crate).as_posix(): p.read_bytes()
                  for p in crate.rglob("*") if p.is_file()}
        cache = root / "registry/cache/sample"
        cache.mkdir(parents=True)
        (cache / f"{prep.CRATE}.crate").write_bytes(b"archive")
        deps = self.release_dir / "deps"
        stem = "objc2_foundation-0011223344556677"
        subprocess.run(["rustc", "--crate-name", "objc2_foundation", "--crate-type", "lib",
                        "--emit=dep-info,metadata,link", "--out-dir", deps,
                        "-Cextra-filename=-0011223344556677", crate / "src/lib.rs"], check=True)
        event = dict(self.binding, manifest_path=str(crate / "Cargo.toml"), fresh=False,
                     target=dict(name="objc2_foundation", kind=["lib"], src_path=str(crate / "src/lib.rs")),
                     filenames=[str(deps / f"lib{stem}.{ext}") for ext in ("rlib", "rmeta")])
        record = dict(self.prediction, crate="objc2-foundation", archive_sha256=prep.ARCHIVE_SHA256)
        with patch.object(prep, "cargo_home", return_value=root), \
                patch.object(prep, "patched", return_value=source), \
                patch.object(prep, "FOUNDATION_SHA256", prep.tree_digest(crate)):
            self.assertEqual(verify.binding(event, record, deps, root), event["filenames"][0])
            for private in (None, root.parent):
                with self.assertRaises(verify.Drift):
                    verify.binding(event, record, deps, private)
            for path in [thread, crate / "src/generated/One.rs", crate / "Cargo.toml"]:
                original = path.read_bytes()
                path.write_bytes(original + b" ")
                with self.assertRaises(verify.Drift):
                    verify.binding(event, record, deps, root)
                path.write_bytes(original)
            dep = deps / f"{stem}.d"
            dep.write_bytes(dep.read_bytes().replace(b"src/thread.rs", b"src/generated/Other.rs"))
            with self.assertRaisesRegex(verify.Drift, "thread implementation"):
                verify.binding(event, record, deps, root)

    def test_release_dep_info_and_exact_identities(self):
        lib = self.release_dir / "deps" / Path(self.binding["filenames"][0]).name
        self.assertEqual(self.release(), {str(lib): "objc2-app-kit 0.2.2"})
        bad = {"profile": dict(test=False, opt_level="0", debug_assertions=True, overflow_checks=True)}
        for changes in [
            dict(library=dict(profile=[])), dict(workbench=dict(profile=None)),
            dict(profile=self.artifacts), dict(library=bad), dict(workbench=bad),
            dict(library=dict(features=[])), dict(library=dict(package_id=self.package + "0")),
            dict(library=dict(filenames=self.binding["filenames"])),
            dict(library=dict(filenames=[str(lib).replace("/deps/", "/./deps/"),
                                         str(lib.with_suffix(".rmeta"))])),
            dict(workbench=dict(executable=str(self.exe))), dict(workbench=dict(fresh=True)),
            dict(workbench=dict(filenames=[str(self.exe)])),
            dict(workbench=dict(package_id="path+file:///other#meridian-workbench@0.1.0")),
            dict(workbench=dict(target=dict(name=verify.APP, kind=["bin"], src_path="/other/main.rs"))),
        ]:
            with self.subTest(changes=changes), self.assertRaises(verify.Drift):
                self.release(**changes)

    def test_release_requires_its_own_verified_inputs(self):
        dep = self.release_dir / "deps" / self.dep.name
        original = dep.read_bytes()
        try:
            dep.write_bytes(self.original)  # Stale debug output rules.
            with self.assertRaises(verify.Drift):
                self.release()
        finally:
            dep.write_bytes(original)
        path = self.src / "src/generated/One.rs"
        original = path.read_bytes()
        try:
            path.write_bytes(original + b" ")
            with self.assertRaises(verify.Drift):
                self.release()
        finally:
            path.write_bytes(original)
        deps = dep.parent
        alternate = deps.with_name("other")
        deps.rename(alternate)
        try:
            deps.symlink_to(alternate)
            with self.assertRaises(verify.Drift):
                self.release()
        finally:
            deps.unlink()
            alternate.rename(deps)

    def test_real_dep_info_and_unrelated_stale_artifact(self):
        stale = self.dep.with_name("objc2_app_kit-deadbeefdeadbeef.d")
        stale.write_text("different compile")
        self.check(self.binding, self.application, self.done)

    def test_optional_rustc_environment_trailer(self):
        raw, env = self.original.rsplit(b"\n\n", 1)
        self.assertTrue(env.startswith(b"# env-dep:MACOSX_DEPLOYMENT_TARGET"))
        self.dep.write_bytes(raw + b"\n")
        try:
            self.check(self.binding, self.application, self.done)
        finally:
            self.dep.write_bytes(self.original)

    def test_require_exact_successful_build_and_package_identity(self):
        a, b, done = self.application, self.binding, self.done
        for events in [
            (a, done), (b, done), (b, a), (b, b, a, done), (b, a, a, done),
            (b, a, dict(done, success=False)), (b, a, done, done),
            (dict(b, features=[]), a, done), (dict(b, filenames=b["filenames"][:1]), a, done),
            (dict(b, package_id=b["package_id"] + "9"), a, done),
            (dict(b, profile=dict(test=True)), a, done), (dict(b, target=dict(name=None)), a, done),
            (dict(b, manifest_path=str(self.app / "Cargo.toml")), a, done),
        ]:
            with self.assertRaises(ValueError):
                self.check(*events)

    def test_incomplete_malformed_duplicate_and_changed_rules(self):
        for data in [
            b"", self.original[:-1], self.original + self.original,
            self.original + b"unexpected:\n",
            self.original.replace(b"One.rs", b"Other.rs", 1),
            self.original.replace(b"One.rs", b"Other.rs"),
            self.original.replace(b"generated/One", b"generated/../generated/One"),
            self.original.replace(b"generated/One", b"generated/mod"),
        ]:
            self.dep.write_bytes(data)
            try:
                with self.assertRaises(ValueError):
                    self.check(self.binding, self.application, self.done)
            finally:
                self.dep.write_bytes(self.original)

    def test_changed_input_or_archive(self):
        for path in [self.src / "src/lib.rs", self.src / "src/generated/One.rs", self.archive]:
            raw = path.read_bytes()
            try:
                path.write_bytes(raw + b" ")
                with self.assertRaises(ValueError):
                    self.check(self.binding, self.application, self.done)
            finally:
                path.write_bytes(raw)

    def test_missing_or_linked_dependency_record(self):
        other = self.dep.with_suffix(".copy")
        self.dep.rename(other)
        try:
            with self.assertRaises((ValueError, OSError)):
                self.check(self.binding, self.application, self.done)
            self.dep.symlink_to(other)
            with self.assertRaises(ValueError):
                self.check(self.binding, self.application, self.done)
        finally:
            other.replace(self.dep)


if __name__ == "__main__":
    unittest.main()
