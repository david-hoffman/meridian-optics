# Meridian Optics

**Design Studio** is Meridian's desktop workspace for sequential optical design
on Linux and macOS. Build a lens, trace rays through it in 3D, and compare
spot diagrams, wavefronts and contrast as you change the prescription.
Meridian is open source and runs locally on a double-precision CPU engine.

[Run Design Studio](#run-the-native-workbench) · [Build a triplet](docs/studio.md) · [Explore offline examples](#offline-examples) · [Build from source](#build-from-source) · [MIT license](LICENSE)

[![Design Studio tracing 17 rays through the Cooke triplet to the detector at 8° and 587.5618 nm](docs/screenshots/studio-layout.png)](docs/screenshots/studio-layout.png)

## Run the native workbench

Install [rustup](https://rustup.rs/) and the [platform prerequisites](prototypes/workbench/README.md#run-from-source).
From the repository root, launch Design Studio in a desktop session.

```sh
cargo run --release --locked --manifest-path prototypes/workbench/Cargo.toml -- --studio
```

If the workbench is already open, choose **File → Design studio**.
The desktop app and command line both run without Python.

## Design a triplet

1. Choose **Cooke triplet** to load the [example prescription](examples/studio/triplet.json).
   It uses a 10 mm beam, three fields (0°, 4°, 8°) and the F, d and C
   lines with weights of 1, 2 and 1.
2. In **Spots**, select **8°** and **587.5618 nm** (d). Keep **All wavelengths**
   checked. Choose **Apply focus** to move one detector for all three fields.
   The gap changes from 79 to 78.435893 mm. The weighted RMS spot radius
   across all fields and wavelengths falls from **20.051 to 2.615 µm**.
3. Drag the lens in **3D layout** to inspect the ray paths. Switch to
   **Diffraction** with the **128²** pupil grid and **Weighted spectrum**
   off to see the d-line wavefront, point spread function (PSF) and
   modulation transfer function (MTF).

| Spots at 8° · all three lines | Diffraction at 8° · d line |
| --- | --- |
| [![Three color spots around their common centroid with a white RMS circle](docs/screenshots/studio-spots.png)](docs/screenshots/studio-spots.png) | [![Wavefront, PSF and sagittal and tangential MTF curves at the refocused detector](docs/screenshots/studio-diffraction.png)](docs/screenshots/studio-diffraction.png) |
| The white circle marks the **2.693 µm** RMS radius at this field. | The sampled Strehl ratio is **0.90316** at this wavelength. |

**Save as…** writes a Studio JSON file to a new path. Reopen it to
recompute the result at the saved field, wavelength and detector gap.
Save explicitly before quitting. The classic editor's [crash recovery](docs/recovery.md)
covers only its own lens.

Next, [fit the front crown and test fabrication tolerances](docs/studio-controls.md)
on the original triplet. Compared with refocusing alone, the fit reduces
the weighted RMS radius from 2.615 to 2.418 µm, but the 8° radius grows
from 2.693 to 2.739 µm and axial color increases.
[Compare all three designs](docs/studio.md#compare-design-choices) before
applying the candidate.

## What Studio can model

- **Prescription.** Edit fields, spectral weights and surfaces. Choose from
  [101 glasses](docs/glass.md) or try **Folded asphere** to trace a
  [90° mirror fold](docs/studio-geometry.md). Studio JSON preserves aspheres,
  tilts, decenters, mirrors and coating layers.
- **Image quality.** [On-axis and off-axis diffraction](docs/field-quality.md)
  uses a scalar model near focus. Check the sampling warnings and compare
  pupil grids. [Films & polarization](docs/films.md) tracks power along a
  selected ray. Coating losses are excluded from the spot and diffraction plots.
- **Design tools.** Optimization and tolerancing require a centered, uncoated
  prescription that can be exported to the classic 1.1 format. Classic 1.x
  files support planes and spheres. Importing one into Studio makes a
  [working copy](docs/studio.md#files-and-calculations) and requires a front
  stop, planar for off-axis fields.
- **Exchange.** Import or export the [supported sequential ZMX subset](docs/zmx.md)
  or export a text report with nominal dimensions. Verify mechanical
  clearances, glass availability and tolerances before fabrication.

## Classic editor and imaging studies

Omit `-- --studio` from the [launch command](#run-the-native-workbench) to
open the [classic editor](prototypes/workbench/README.md) with a singlet.
Edit on-axis, constant-index projects or [build the lens from scratch](docs/build-singlet.md).
Choose **Best RMS** to reduce its spot radius from 39.263 to 13.108 µm.
The editor checkpoints unsaved edits, including pending text, in a private
local directory in plaintext.

Choose **File → Study this lens** to [inspect an unsaved edit](docs/imaging-study.md#study-this-lens)
or **File → Crown and achromat examples** to [compare the two lenses](docs/imaging-study.md)
at −3°, 0°, +3° and +6°. Classic spectral studies open read-only.
Try changes to fields, spectrum and focus on a copy, then
[export and reopen the comparison](docs/imaging-study.md#reopen-a-study)
to reproduce the spot diagrams and ray fans. The [independent replay](docs/trace-evidence.md)
includes [signed ray differences](data/validation/v1) for both designs.

## Offline examples

Download any of these HTML files and open it in a browser with JavaScript
enabled. Each page works offline without a server.

| Example | What to try |
| --- | --- |
| [Focus lab and roadmap](Meridian.html) | Switch from paraxial focus to minimum RMS. Moving the detector about 0.53 mm toward the singlet cuts the spot radius by two thirds. |
| [Crown and achromat](Comparison.html) | Compare spots and ray fans at four detector positions on a shared scale. [Follow the guide](docs/comparison.md). |
| [Focus and contrast](Quality.html) | Choose **Signed OTF · real** at 100 cycles/mm. The achromat's on-axis contrast reverses at common RMS focus. [Inspect the calculation](docs/image-quality.md). |
| [Optimize the achromat](Design.html) | Compare the original and optimized lenses. Weighted RMS drops from 27.67 to 21.72 µm while the on-axis spot grows. [Reproduce the study](docs/design-tools.md). |
| [Long prescription](Desktop-check.html) | Edit row 200 in the native workbench and compare the original and saved files locally. |

## Command-line examples

Run these from the repository root. Use fresh output paths for each run.

### Focus a saved lens

Trace [the singlet](examples/singlet.json) and verify the refocused copy.
The [analysis output](docs/prescriptions.md) includes first-order properties,
spot statistics and ordered ray paths.

```sh
cargo run --locked -- analyze examples/singlet.json --out focus-run
cargo run --locked -- analyze focus-run/refocused.json --out check-focus
```

### Migrate a project

[Convert a compatible 1.0 project](docs/project-versions.md#r02--migrate-with-an-exact-backup)
to a 1.1 imaging study, compare the backup byte for byte and trace the study.

```sh
cargo run --release --locked -- migrate examples/singlet.json --out my-study-copy
cmp examples/singlet.json my-study-copy/backup.json
cargo run --release --locked -- analyze my-study-copy/project.json --out my-results
```

### Compare color correction across the field

Trace the [100 mm pair](docs/achromat.md), preview a detector change and
generate an [on-axis image quality report](docs/image-quality.md).

```sh
cargo run --locked -- analyze examples/crown.json --out crown-run
cargo run --locked -- analyze examples/achromat.json --out doublet-run
cargo run --locked -- focus examples/achromat.json --criterion rms
cargo run --release --locked -- quality examples/achromat.json --report focus.html
```

### Optimize the achromat

Save the candidate and rerun its [tolerance trials](docs/design-tools.md).

```sh
cargo run --release --locked -- optimize examples/achromat.json examples/design/optimize.json \
  --tolerance examples/design/tolerance.json --out my-study
cargo run --release --locked -- tolerance my-study/candidate.json my-study/tolerance.json
```

## Build from source

The CLI and desktop app use Rust 1.90.0 and separate lockfiles. With
[rustup](https://rustup.rs/) and a system C linker installed, run these
commands at the repository root. The two fetches populate the dependency
cache while online. The release builds then work offline.

```sh
cargo fetch --locked --target "$(rustc --print host-tuple)"
cargo fetch --locked --manifest-path prototypes/workbench/Cargo.toml --target "$(rustc --print host-tuple)"
cargo build --locked --offline --release
cargo build --locked --offline --release --manifest-path prototypes/workbench/Cargo.toml
```

Launch `prototypes/workbench/target/release/meridian-workbench --studio` in a desktop
session or run `target/release/meridian` in a terminal. To upgrade, save
and close the app, keep your projects outside the checkout and build the
new revision in a second directory. Open a copy of a saved project and
compare the results before retiring the old build. To roll back, close
the new build and reopen the original with the previous build.
Opening a project leaves its [format](docs/project-versions.md) unchanged.

Try the command-line singlet demo from the repository root.

```sh
cargo run --locked
cargo run --locked -- --gap-mm 48.625
cargo run --locked -- --samples > rays.csv
```

`--samples` outputs radial launch heights, exit heights, exit z relative to the rear vertex (all metres) and dimensionless slope. The final row is the marginal ray, excluded from RMS. The original singlet demo accepts detector gaps of 0 through 100 mm.

## Validation and limits

Meridian ships as [source](docs/release-report.md). Native checks cover
cloud Linux (X11 and Wayland) and macOS CI. [Physical Linux testing](https://github.com/david-hoffman/meridian-optics/issues/414)
is deferred. An [intermittent macOS test capture issue](docs/mac-readback.md)
remains open. GPU tracing is disabled pending [hardware qualification](docs/compute.md).
[Binary distribution](docs/workbench-licenses.md), signing and notarization
are deferred.

Meridian is experimental. Independently verify results before fabrication.
See the [triplet checks](docs/studio.md#verification), [field diffraction validation](docs/field-quality.md#independent-numerical-checks)
and [optical conventions and error budgets](docs/optics.md).

## Development

[![Meridian 1.0 · 13 of 13 milestones passed · All release milestones passed](docs/progress.svg)](ROADMAP.md#milestones-and-exit-tests)

Developer checks (`make check`) and page generation (`make preview`) use
Make and Python 3.10+ with venv and pip. The [optional Python client](docs/python.md)
calls the same native CLI for ray batches.

See [developer checks](docs/development.md) for the optional pre-commit
hook, Python linting and focused Rust tests with nextest. Git is needed
for the hook fixtures in `make check`. Run [`make check-browser`](docs/development.md#offline-browser-checks)
with Playwright to exercise the five offline pages in Chromium.

- [Roadmap and exit tests](ROADMAP.md) · [Tasks and prerequisites](TRACKER.md) · [Current handoff](DEVELOPMENT_STATE.md)
- [Architecture decisions](docs/architecture.md) · [GPU feasibility and benchmarks](docs/compute.md)
- [Desktop workflows](docs/workbench.md) · [Optical tests](docs/optics.md) · [Upstream research](docs/references.md)
- [Contribution and agent handoff](AGENTS.md) · [MIT license](LICENSE)
