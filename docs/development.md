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
The installed-wheel tests use Python 3.10+ with venv and pip to exercise the [optional Python client](python.md) offline.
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
the staged-file and progress tools, the pupil, finite-source and singlet contrast
references and the offline browser checks.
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

## Offline browser checks

Run `make check-browser` to exercise the existing HTML after a change.
Use `make preview` first if you edited a template, sample or tracker row.
The command needs Python 3.10 or later, [Playwright for Python](https://playwright.dev/python/)
(Apache-2.0) and a locally installed Chromium. These are optional
developer tools. The application and the usual `make check` need neither
Playwright nor a browser.

With a disposable virtual environment active, prepare the tools once.

```sh
python3 -m pip install playwright==1.62.0
# Only if chromium is absent from PATH and Playwright has no local Chromium
python3 -m playwright install chromium
make check-browser
```

The [runner](../tools/check_browser.py) prefers `chromium` on PATH and
otherwise uses Playwright’s local browser. The check itself downloads
no tools and starts no server. Each page runs in a fresh offline context
at 1,366 × 950 and 390 × 844. For each page Playwright answers the
main document request from the corresponding HTML file. The synthetic
URL under `meridian.invalid` includes spaces, a number sign and a micro
sign in the encoded path. This gives relative links a base address
without exposing neighboring files. Requests for other resources
fail the check. The runner checks the page’s own UTF-8 decoding,
script errors and WebSocket connections.

The board test reloads the bookmarked `#focus` section. The desktop
check saves the downloaded JSON in a private temporary directory.
It supplies this path and separate matching and altered files to the
file inputs. The browser reads the files from disk. Opening HTML via
`file:`, launching from a file manager and using a native file chooser
remain separate checks.

| Page | What the check exercises |
| --- | --- |
| [Board](../Meridian.html) | Tracker counts, Ready and Done filters, search, focus presets, 1 µm arrow steps, return navigation and bookmarked startup |
| [Desktop check](../Desktop-check.html) | Downloaded row 200 lens, reversed files, a one-digit error, both exact matches, keyboard reset and reselection |
| [Design tools](../Design.html) | Achromat tradeoffs, plan details, candidate selection and undo, exported prescriptions, seeded trials, failed limits and bounded refocus |
| [Image quality](../Quality.html) | Saved and common RMS detectors, three spectral lines, signed transfer, PSF scale, wavefront, frequency selection and both prescription downloads |
| [Comparison](../Comparison.html) | Four detector criteria, on-axis and +6° RMS, fixed-scale clipping, keyboard changes, chart names, F-line fan and sample paging |

On macOS 27.3 with Playwright 1.62.0 and headless Chromium 151.0.7922.34,
Down Arrow left **Saved gap** selected on both a plain HTML select and
the comparison page. Neither emitted input or change. Typing `p` on the
focused menu selected **Paraxial d line** and fired both events.
F10 uses this keyboard shortcut on macOS. The test still requires
`paraxial_d` and the updated 25.12 and 1.38 µm radii. Other hosts use
Down Arrow. This leaves native Mac menu arrow behavior untested.
The board's 1 µm arrow steps run on every host.

The first failed expectation stops the run. The last printed page and
size identify the case. Inspect the corresponding template under
`tools/` and regenerate the output. A clean run checks the displayed
values against existing [singlet](optics.md) and [achromat](achromat.md)
references. It does not replace numerical or native workflow tests.

To test the isolation check on a disposable copy, add
`<script src="missing.js"></script>` to the generated board.
Look for `Unexpected script request`. Separately, omit the initial
`route();` call after `window.onhashchange=route;`. Clicking **Focus lab**
still works, but reloading the bookmark must fail the visibility check.
Both faults passed the earlier in-memory test on Debian 13. Chromium 156
also detected an external image, an embedded sibling document and
a Windows-1252 encoding declaration in separate controls. Regenerate the original files with `make preview`.
