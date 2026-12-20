"""Check the Git index without modifying partially staged changes."""

import os
import subprocess
import sys


def staged_sources():
    # Read blob IDs directly. A rename is a deletion and an addition.
    raw = subprocess.check_output(
        [
            "git",
            "diff",
            "--cached",
            "--raw",
            "--no-abbrev",
            "--no-renames",
            "--diff-filter=AMT",
            "-z",
        ]
    )
    fields = iter(raw.rstrip(b"\0").split(b"\0") if raw else ())
    for header in fields:
        name = os.fsdecode(next(fields))
        _, mode, _, blob, _ = header.split()
        if mode.startswith(b"100") and name.endswith((".rs", ".py")):
            yield name, subprocess.check_output(["git", "cat-file", "blob", blob])


def check(name, source):
    if name.endswith(".py"):
        try:
            compile(source, name, "exec", dont_inherit=True)
        except (SyntaxError, ValueError) as error:
            print(f"{name}: {error}", file=sys.stderr)
            return False
        return True

    if name.startswith("prototypes/shared/accesskit_atspi_common/"):
        return True  # Keep the vendored upstream source separate.
    # With stdin, rustfmt 1.90 can print a diff and exit zero under --check.
    # Compare its output instead. Never traverse modules in the working tree.
    result = subprocess.run(
        ["rustfmt", "--edition", "2024", "--config", "skip_children=true"],
        input=source,
        stdout=subprocess.PIPE,
    )
    if result.returncode or result.stdout != source:
        print(
            f"{name}: check the staged source with rustfmt --edition 2024",
            file=sys.stderr,
        )
        return False
    return True


def main():
    clean = subprocess.run(["git", "diff", "--cached", "--check"]).returncode == 0
    for name, source in staged_sources():
        if not check(name, source):
            clean = False
    return int(not clean)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
