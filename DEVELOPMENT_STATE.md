# Development state · 15 December 2026

## Current checkpoint

M1 passed both target CI platforms. M2 desktop toolkit qualification is
active alongside M3 comparison work. The [tracker](TRACKER.md) owns task state, and
[the roadmap](ROADMAP.md) defines exit tests. The target remains an
offline MIT 1.0 release candidate through M6, with a separately measured
GPU decision. The Lab rows remain parked.

## Working and verified locally

* M1 passed `make check`, the license audit and locked release tests on
  Debian 13 x86-64. The final run had 50 Rust checks including doctests and 10
  Python tests. An independent reviewer repeated the offline build, checked
  malformed files and numerical boundary cases and approved the source.
* M0 was green at `0d1a21f` on x86-64 Debian 13 with Rust 1.90.0. The fixed
  offline [focus lab](Meridian.html#focus) remains a separate experiment.
* D01–D05, D07 and D08 implement [prescription 1.0 and CPU bundles](docs/prescriptions.md).
  On Linux the 128 × 16 singlet transmitted 2,048 rays. Moving the detector
  from 49.152542 to 48.625408 mm reduced the centroid RMS radius from
  39.262813 to 13.108176 µm. The exported best-focus copy was reopened.
* The [independent Python calculation](docs/validation.md) checks 2,880
  launches over seven designs, including clipped, afocal and diverging
  cases, total internal reflection and a mathematically optimal detector
  inside glass. Review exposed exact sphere tangencies being classified as
  misses or transmissions and a coincident pupil rim losing only some
  azimuths. D07 and D08 have regression tests. The loader also checks the
  formatted size limit and rejects positional arrays masquerading as objects.

## Architecture and remaining risks

`meridian-core` has no dependencies. It owns SI geometry, first-order
matrices, sampling and the scalar f64 backend. `meridian-project` owns the
validated source and immutable revision, CPU jobs and exports. A physical
detector must clear all cap edges. Exports use a new directory, stream
bounded path chunks and write the summary last. Interrupted exports may
leave an incomplete directory. See [third-party notices](docs/third-party.md)
for the audited headless graph.

The file workflow uses constant indices and on-axis collimated input.
An internal aperture tie can still depend on accumulated roundoff after
refraction. The [oblique grazing tolerance](docs/batch.md) covers unresolved
near-tangencies. No fabrication accuracy, end-user installation, real Mac
desktop or device acceleration is certified. Keep CPU f64 scientific output.
GPU benchmarking needs I03 workloads and real Vulkan and Metal devices
before a routing decision under [the compute gates](docs/compute.md).

## Branches, issues and next steps

* M1 [PR #11](https://github.com/david-hoffman/meridian-optics/pull/11)
  merged into `main` as `821f7f7`. The original Ubuntu and macOS export
  failure at `95c3cae` was resolved by the shared compensated norm in D09.
  Both OSes passed the [push](https://github.com/david-hoffman/meridian-optics/actions/runs/49722653329)
  and [PR](https://github.com/david-hoffman/meridian-optics/actions/runs/49722660402)
  suites at `635d739`. The offline board passed Chromium checks in memory
  at 390 and 1366 px, covering Ready, search, both presets and arrow keys.
* U01 and U06 (#5) use branch `development/desktop-grid` and [PR #14](https://github.com/david-hoffman/meridian-optics/pull/14). The isolated
  [grid](prototypes/grid/README.md) passed four Rust tests, strict Clippy
  and X11 smoke checks at 1× and 2×, including native clipboard, pointer,
  draft recovery, accented text and focused-cell AT-SPI queries. The
  accessibility client logged a cache warning. This synthetic grid has
  no file or solver integration. Check the [current PRs](https://github.com/david-hoffman/meridian-optics/pulls)
  and its desktop CI. Repeat on Wayland and macOS, verify candidate-list
  input, speech and native dialogs before a toolkit decision. CI builds
  alone cannot resolve those gates.
* On `development/imaging`, I01 (#8) and I02 (#10) passed Linux tests
  and independent review. [Two CC0 records](docs/glass.md) are pinned by
  source revision and digest. The [field solver](docs/field.md) uses
  paraxial seeds and a damped local iteration. It reports unresolved
  aiming separately from physical vignetting. Six stationary-path reference
  rays and a 54,000-target review sweep checked placement. These are library
  APIs. Project integration is in progress.
* I03 (#13) follows with saved crown and achromat comparisons through
  one common detector. Check three colors at four fields, including
  distortion and encircled energy. Then prepare G01 (#6) measurements.
  Keep hardware routing disabled pending both device platforms.

## Resume from a fresh checkout

1. Read [AGENTS.md](AGENTS.md), this file, README, ROADMAP and TRACKER.
   Inspect `git status -sb`, `git branch -avv`, remote PRs, issues and
   current CI runs. Preserve any in-flight edits and use the latest verified
   branch. Never overwrite remote work or assume an earlier run covered a new commit.
2. Fetch the locked dependencies with `cargo fetch --locked`. Run
   `make check` and `cargo test --workspace --release --locked`. Run the
   [saved design walkthrough](docs/prescriptions.md) in fresh directories.
3. Resume the earliest active or ready item, split independent tests from
   implementation and seek independent review for physics. Record test
   evidence, update this file and TRACKER, then run `make preview` and both
   verification commands. Commit and push coherent increments. Merge only
   after independent review and successful required CI. Signing and
   publication need separate authorization.
