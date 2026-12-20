"""Subprocess checks for the staged-file pre-commit hook."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("check_staged.py")


def clean_git_env():
    env = {
        key: value for key, value in os.environ.items() if not key.startswith("GIT_")
    }
    env["RUSTUP_TOOLCHAIN"] = "1.90.0"
    return env


class StagedHookTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="staged-hook-")
        self.root = Path(self.temp.name)
        self.env = clean_git_env()
        self.git("init", "--quiet")

    def tearDown(self):
        self.temp.cleanup()

    def git(self, *args):
        return subprocess.run(
            ["git", *args],
            cwd=self.root,
            env=self.env,
            check=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        ).stdout

    def put(self, name, content):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
        return path

    def stage(self, *names):
        self.git("add", "--", *names)

    def run_hook(self):
        return subprocess.run(
            [sys.executable, str(SCRIPT)],
            cwd=self.root,
            env=self.env,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )

    def staged_bytes(self, name):
        return subprocess.run(
            ["git", "show", f":{name}"],
            cwd=self.root,
            env=self.env,
            check=True,
            stdout=subprocess.PIPE,
        ).stdout

    def test_formatted_rust_with_missing_module_passes(self):
        source = "mod not_checked_out;\n\npub fn ready() {}\n"
        self.put("src/lib.rs", source)
        self.stage("src/lib.rs")
        before = self.staged_bytes("src/lib.rs")

        result = self.run_hook()

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.staged_bytes("src/lib.rs"), before)
        self.assertEqual((self.root / "src/lib.rs").read_text(), source)

    def test_invalid_staged_rust_fails_even_if_worktree_is_fixed(self):
        path = self.put("src/lib.rs", "pub fn needs_format( ){ }\n")
        self.stage("src/lib.rs")
        staged = self.staged_bytes("src/lib.rs")
        path.write_text("pub fn needs_format() {}\n", encoding="utf-8")
        working = path.read_bytes()

        result = self.run_hook()

        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.staged_bytes("src/lib.rs"), staged)
        self.assertEqual(path.read_bytes(), working)

    def test_unstaged_python_error_does_not_block_clean_index(self):
        name = "tools/café example.py"
        path = self.put(name, "raise AssertionError('must never run')\n")
        self.stage(name)
        staged = self.staged_bytes(name)
        path.write_text("invalid(\n", encoding="utf-8")
        working = path.read_bytes()

        result = self.run_hook()

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.staged_bytes(name), staged)
        self.assertEqual(path.read_bytes(), working)

    def test_python_syntax_error_in_path_with_spaces_fails(self):
        name = "tools/has space.py"
        self.put(name, "def broken(:\n    pass\n")
        self.stage(name)
        staged = self.staged_bytes(name)

        result = self.run_hook()

        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("has space.py", result.stdout + result.stderr)
        self.assertEqual(self.staged_bytes(name), staged)

    def test_staged_whitespace_is_reported_without_mutation(self):
        name = "notes.txt"
        path = self.put(name, "clean line \n")
        self.stage(name)
        staged = self.staged_bytes(name)
        working = path.read_bytes()

        result = self.run_hook()

        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.staged_bytes(name), staged)
        self.assertEqual(path.read_bytes(), working)

    def test_staged_deletion_is_ignored_without_restoring_file(self):
        name = "tools/retired.py"
        path = self.put(name, "def retired():\n    return None\n")
        self.stage(name)
        self.git(
            "-c",
            "user.name=Staged Hook Test",
            "-c",
            "user.email=staged-hook@example.invalid",
            "-c",
            "commit.gpgSign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--quiet",
            "-m",
            "fixture",
        )
        path.unlink()
        self.git("add", "-u", "--", name)
        self.assertEqual(
            self.git("diff", "--cached", "--name-status").strip(), f"D\t{name}"
        )

        result = self.run_hook()

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertFalse(path.exists())
        self.assertEqual(
            self.git("diff", "--cached", "--name-status").strip(), f"D\t{name}"
        )


if __name__ == "__main__":
    unittest.main()
