"""U65 diagnostic controls, using only the original locked Linux cache."""

from hashlib import sha256
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import audit_linux as audit
import notices
import prepare_linux as prep


MISC_UNIT = "wayland_protocols_misc-0123456789abcdef"


class LinuxAudit(unittest.TestCase):
    def test_application_sources_are_bound_to_full_git_revision(self):
        with tempfile.TemporaryDirectory() as tmp:
            scratch = Path(tmp)
            root = prep.prepare(scratch / "prepared")
            repository = scratch / "source repository"
            repository.mkdir()

            def git(*args):
                # Never write to the caller's repository, worktree or index.
                return subprocess.check_output(
                    ["git", "-c", "user.name=Audit test", "-c", "user.email=audit@example.invalid", *args],
                    cwd=repository, text=True,
                    env={"PATH": os.environ["PATH"], "HOME": tmp, "GIT_CONFIG_NOSYSTEM": "1"},
                ).strip()

            def snapshot():
                git("add", "--all", "--force")
                git("commit", "-qm", "source snapshot")
                return git("rev-parse", "HEAD")

            git("init", "-q", "--object-format=sha1")
            fixture = Path("data/validation/critical-angle.json")
            self.assertEqual((root / fixture).read_bytes(), (prep.ROOT / fixture).read_bytes())
            inputs = [*prep.APPLICATION_FILES, *prep.TEST_FILES, prep.APP / "Cargo.toml", prep.APP / "Cargo.lock"]
            for folder in prep.APPLICATION_TREES:
                inputs.extend(p.relative_to(prep.ROOT) for p in (prep.ROOT / folder).rglob("*.rs"))
            for name in inputs:
                (repository / name).parent.mkdir(parents=True, exist_ok=True)
                (repository / name).write_bytes((prep.ROOT / name).read_bytes())
            commit = snapshot()

            def check(revision=commit):
                return audit.verify_application(root, revision, repository=repository)

            with patch.dict(os.environ, GIT_DIR=str(scratch / "absent")):
                self.assertEqual(check(), len(inputs))
            # A historical release-only preparation had no test fixture.
            (root / fixture).unlink()
            (repository / fixture).unlink()
            historical = snapshot()
            self.assertEqual(check(historical), len(inputs) - 1)
            for folder in (root, repository):
                (folder / fixture).write_bytes((prep.ROOT / fixture).read_bytes())
            with self.assertRaisesRegex(ValueError, "Missing application inputs"):
                check(historical)
            for path in ("data/glass/records.csv", fixture, "examples/singlet.json",
                         prep.APP / "src/main.rs", prep.APP / "Cargo.lock"):
                staged = root / path
                original = staged.read_bytes()
                with self.subTest(path=path, change="same size"), self.assertRaises(ValueError):
                    staged.write_bytes(bytes([original[0] ^ 1]) + original[1:])
                    check()
                staged.unlink()
                if path == fixture:
                    # A release-only tree may omit this test-only file.
                    self.assertEqual(check(), len(inputs) - 1)
                else:
                    with self.subTest(path=path, change="missing"), self.assertRaises(ValueError):
                        check()
                staged.write_bytes(original)

            rust = prep.APP / "src/main.rs"
            (root / rust).unlink()
            (root / rust).symlink_to(repository / rust)
            with self.assertRaisesRegex(ValueError, "link"):
                check()
            (root / rust).unlink()
            (root / rust).write_bytes((repository / rust).read_bytes())

            for path in ("src/unexpected.rs", "build.rs", ".cargo/config.toml"):
                extra = root / prep.APP / path
                extra.parent.mkdir(parents=True, exist_ok=True)
                extra.write_bytes(b"")
                with self.subTest(extra=path), self.assertRaisesRegex(ValueError, "Unexpected"):
                    check()
                extra.unlink()

            target = root / prep.APP / "target/release/ignored.rs"
            target.parent.mkdir(parents=True)
            target.write_bytes(b"")
            for revision in (commit[:12], "HEAD", "not-a-revision", git("rev-parse", "HEAD^{tree}")):
                with self.subTest(revision=revision), self.assertRaises(ValueError):
                    check(revision)

            # A dirty checkout or newer HEAD must never substitute for the requested commit.
            source = repository / rust
            source.write_bytes(source.read_bytes() + b"\n// revised\n")
            self.assertEqual(check(), len(inputs))
            newer = snapshot()
            self.assertEqual(check(), len(inputs))
            with self.assertRaisesRegex(ValueError, "src/main.rs"):
                check(newer)

    def test_prepared_inventory_preserves_retained_notices(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = prep.prepare(Path(tmp) / "test stage")
            audit.inventory(root)
            original = notices.collect

            def without_gtk(pkg, checksum):
                texts, credits, assets = original(pkg, checksum)
                if pkg["name"] == notices.MISC[0]:
                    del texts["protocols/gtk-primary-selection.xml"]
                return texts, credits, assets

            with (patch.object(notices, "collect", without_gtk),
                  self.assertRaisesRegex(ValueError, "changed prepared Linux inventory")):
                audit.inventory(root)
            with (patch.object(prep, "MISC", prep.WINIT),
                  self.assertRaisesRegex(ValueError, "local origin.*wayland-protocols-misc")):
                audit.graph(root, True)
            (root / prep.APP / "Cargo.lock").write_bytes((prep.ROOT / prep.APP / "Cargo.lock").read_bytes())
            with self.assertRaisesRegex(ValueError, "Plasma in prepared lockfile"):
                audit.inventory(root)

    def test_notices_bind_the_audited_elf_and_reproduce_all_records(self):
        root, executable, deps = self.make_output("release", prepared=True)
        # Reuse a real verified inventory for the renderer and artifact controls.
        mit, records = audit.inventory(root)
        sample = b"\x7fELF\x02\x01" + bytes(10) + b"\x03\0\x3e\0" + b"\0".join(audit.PROTOCOLS)
        candidate = deps / "meridian_workbench-123"
        with (patch.object(audit, "inventory", return_value=(mit, records)) as verified,
              patch.object(audit.subprocess, "check_output") as inspect):
            inspect.side_effect = lambda cmd: (b" .symtab SYMTAB " if cmd[0] == "readelf"
                                               else b"\n".join(audit.SYMBOLS))
            for raw in (sample, sample + b"changed"):
                executable.write_bytes(raw)
                candidate.write_bytes(raw)
                data = audit.prepared_notices(root, executable)
                verified.assert_called_with(root)
                line, body = data.split(b"\n", 1)
                self.assertEqual(line, b"Executable SHA-256  " + sha256(raw).hexdigest().encode())
                self.assertEqual(sha256(body).hexdigest(), audit.NOTICE_BODY_SHA256)
            self.assertNotIn(bytes(root), data)
            self.assertNotIn(bytes(prep.ROOT), data)
            self.assertNotIn(bytes(prep.cargo_home()), data)
            text = body.decode()
            for required in (mit, "Redistribution review pending", "Meridian U30",
                             "Meridian U49", "Meridian U65", audit.INVENTORY_SHA256):
                self.assertIn(required, text)
            for key, features, checksum, terms, authors, texts, credits, assets in records:
                for value in (" ".join(key), checksum, terms, *features, *authors, *credits, *assets,
                              *texts, *texts.values()):
                    self.assertIn(value, text)
            with (patch.object(audit, "NOTICE_BODY_SHA256", "0" * 64),
                  self.assertRaisesRegex(ValueError, "notice body")):
                audit.prepared_notices(root, executable)
            candidate.write_bytes(b"other build")
            with self.assertRaisesRegex(ValueError, "matching Cargo output"):
                audit.prepared_notices(root, executable)
            candidate.write_bytes(raw)
            inspect.side_effect = None
            inspect.return_value = b"stripped"
            with self.assertRaisesRegex(ValueError, "Missing ELF symbol table"):
                audit.prepared_notices(root, executable)
            (deps / f"{MISC_UNIT}.d").unlink()
            with self.assertRaisesRegex(ValueError, "mixed build origins"):
                audit.prepared_notices(root, executable)

    def test_misc_archive_edits_and_provenance(self):
        original = audit.graph(notices.ROOT, False)[0][notices.MISC]
        checksum = notices.locked_sources()[notices.MISC]
        with tempfile.TemporaryDirectory() as tmp:
            directory = prep.prepare(Path(tmp) / "stage") / prep.MISC
            self.assertIn(checksum, audit.misc_sources(original, directory, checksum))
            with self.assertRaisesRegex(ValueError, "Unexpected misc archive"):
                audit.misc_sources(original, directory, "0" * 64)
            for name in ("LICENSE.txt", ".cargo_vcs_info.json", "protocols/virtual-keyboard-unstable-v1.xml",
                         "src/lib.rs", "src/protocol_macro.rs", "MERIDIAN-CHANGES.txt"):
                with self.subTest(file=name):
                    path = directory / name
                    raw = path.read_bytes()
                    path.write_bytes(b"changed")
                    with self.assertRaises(ValueError):
                        audit.misc_sources(original, directory, checksum)
                    path.write_bytes(raw)
            lib = directory / "src/lib.rs"
            raw = lib.read_bytes()
            for edit in [raw.partition(b"\n")[2], raw + b"pub mod server_decoration {}\n"]:
                lib.write_bytes(edit)
                with self.assertRaisesRegex(ValueError, "misc module"):
                    audit.misc_sources(original, directory, checksum)
            lib.write_bytes(raw)
            (directory / audit.SERVER_XML).touch()
            with self.assertRaisesRegex(ValueError, "misc file selection"):
                audit.misc_sources(original, directory, checksum)

    def test_only_plasma_is_removed(self):
        old = {notices.PLASMA: {"client,wayland-client"},
               notices.MISC: {"client,wayland-client"},
               audit.WINIT: {"wayland,wayland-protocols-plasma,x11"},
               notices.ATSPI: {""}}
        new = {audit.WINIT: {"wayland,x11"}, notices.ATSPI: {""}, notices.MISC: old[notices.MISC]}
        audit.compare_features(old, new)
        for wrong in (old, {audit.WINIT: {"wayland,x11"}, notices.ATSPI: {""}},
                      {**new, notices.MISC: {"client"}}, {**new, audit.WINIT: {"x11"}}):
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

    def make_output(self, profile, *, prepared=False):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name).resolve() / "private copy"
        if prepared:
            prep.prepare(root)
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
        src = str(root / prep.MISC / "src").replace(" ", "\\ ")
        inputs = f"{src}/lib.rs {src}/protocol_macro.rs"
        depfile = deps / f"{MISC_UNIT}.d"
        depfile.write_text(
            f"{depfile}: {inputs}\n\n"
            f"{deps}/lib{MISC_UNIT}.rlib: {inputs}\n\n"
            f"{deps}/lib{MISC_UNIT}.rmeta: {inputs}\n\n"
            f"{src}/lib.rs:\n{src}/protocol_macro.rs:\n", encoding="utf-8")
        return root, binary, deps

    def test_misc_requires_both_local_rust_sources(self):
        root, binary, deps = self.make_output("release")
        depfile = deps / f"{MISC_UNIT}.d"
        raw = depfile.read_bytes()
        depfile.unlink()
        with self.assertRaisesRegex(ValueError, "mixed build origins"):
            audit.artifact(root, binary)
        for changed in (raw.split(b"lib.rs")[0] + b"lib.rs\n",
                        raw.replace(b"/src/lib.rs", b"/registry/src/lib.rs"),
                        raw.replace(b"/src/protocol_macro.rs", b"/registry/src/protocol_macro.rs"),
                        raw.replace(b"/lib.rs", b"/lib.rs /protocols/server-decoration.xml", 1)):
            depfile.write_bytes(changed)
            with self.assertRaisesRegex(ValueError, "mixed build origins"):
                audit.artifact(root, binary)
        depfile.write_bytes(raw)
        (deps / "wayland_protocols_misc-456.d").write_bytes(b"target: /registry/src/lib.rs\n")
        with self.assertRaisesRegex(ValueError, "mixed build origins"):
            audit.artifact(root, binary)

    def test_misc_rejects_incomplete_or_mixed_output_rules(self):
        for profile in ("release", f"{prep.TARGET}/release"):
            root, binary, deps = self.make_output(profile)
            depfile = deps / f"{MISC_UNIT}.d"
            raw = depfile.read_bytes()
            dep, lib, meta, leaves = raw.split(b"\n\n")
            for changed in (dep + b"\n", raw.replace(bytes(depfile), b""),
                            raw.replace(lib, lib.replace(b"/src/lib.rs", b"/old/lib.rs")),
                            raw.replace(meta, lib), raw.replace(b".rmeta:", b".old:"),
                            raw.replace(leaves, b""), raw + b"/registry/src/lib.rs:\n"):
                depfile.write_bytes(changed)
                with self.assertRaisesRegex(ValueError, "mixed build origins"):
                    audit.artifact(root, binary)
            depfile.unlink()
            renamed = MISC_UNIT.split("-")[0] + "-stale"
            (deps / f"{renamed}.d").write_bytes(raw.replace(MISC_UNIT.encode(), renamed.encode()))
            with self.assertRaisesRegex(ValueError, "mixed build origins"):
                audit.artifact(root, binary)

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
                             deps / "winit-123.d", deps / "accesskit_atspi_common-123.d",
                             deps / f"{MISC_UNIT}.d"):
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
