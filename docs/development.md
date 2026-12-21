# Developer checks

## Before committing

Run `make precommit` from the root. It checks Git whitespace, parses
staged Python without executing it and compares staged Rust against
Rustfmt from the pinned toolchain. It skips deleted files, symlinks
and formatting the upstream AccessKit fork. Unstaged edits are left
alone. No check stages or rewrites files.

To run the same check automatically, inspect `git config --get core.hooksPath`
and your existing hooks first. If neither is in use, opt in for this
checkout with `git config --local core.hooksPath .githooks`. Remove that
setting with `git config --local --unset core.hooksPath` to return to
the default. An existing hook manager can call `make precommit` instead.

## Static checks

The root `make check` uses Rustfmt and Clippy with warnings denied.
Grid, workbench and GPU prototypes have separate manifests and CI jobs.
For instance, run these from `prototypes/workbench` after installing
its native dependencies.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
rustfmt --edition 2024 --check macos/probe.rs macos/launcher.rs macos/foundation_probe.rs
```

For Python, CI installs [Ruff](https://docs.astral.sh/ruff/) (MIT) in a
temporary developer environment. To reproduce from the repository root
with a virtual environment active, run the following.

```sh
python3 -m pip install --only-binary=:all: -r tools/requirements-lint.txt
make lint-python
```

Lint covers Python across the repository. The formatting check covers
the staged-file and README progress tools and the exit pupil reference.
Use `ruff format path/to/file.py` for new
files and add them to the format list in the Makefile. Keep large
format-only conversions separate from numerical changes. Ruff and the
test runner below are development tools. Neither ships with the app.

## When to use nextest

[Cargo nextest](https://nexte.st/) can isolate a crashing test and
report its time separately. A focused run after installing it looks
like this.

```sh
cargo nextest run --locked -p meridian-project --lib \
  -E 'test(abrupt_) | test(scanning_during_rename)'
```

Keep `cargo test --workspace --locked` in the acceptance suite. It runs
doctests and can expose interactions between tests in one process, such
as the [U108 file-lock race](recovery.md#u108--keep-crash-tests-independent-of-file-locks).
Use the same failing command to verify a repair. Avoid automatic retries.

On Linux x86-64 at `f333c25`, Rust 1.90.0, nextest 0.9.154 and a
four-CPU quota, these commands ran the same 234 tests across 10 binaries.
One fixture-dependent test was ignored by both. After a warm-up pair,
six paired runs with alternating order gave median wall times of 3.297 s
for Cargo and 2.947 s for nextest, including startup. All three doctests
passed separately. These local times exclude compilation, Python checks
and desktop workflows. Re-measure before changing CI.

```sh
cargo test --tests --workspace --locked --offline
cargo nextest run --no-fail-fast --workspace --locked --offline
cargo test --doc --workspace --locked --offline
```
