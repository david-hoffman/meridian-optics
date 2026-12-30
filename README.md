# Meridian Optics

An open-source optical design workbench with a double-precision CPU engine and a file-based design workflow. Meridian is a working name. The initial target is sequential imaging on Linux and macOS, from a single lens through an optimized multi-element design.

[![Meridian 1.0 · 13 of 13 milestones passed · All release milestones passed](docs/progress.svg)](ROADMAP.md#milestones-and-exit-tests)

**[Optimize the achromat](Design.html)** · [Compare focus and contrast](Quality.html) · [Singlet and achromat](Comparison.html) · [Roadmap and focus lab](Meridian.html) · [Milestones](ROADMAP.md) · [Task tracker](TRACKER.md) · [Architecture](docs/architecture.md)

Download an HTML file and open it in a modern browser with JavaScript enabled. Each runs offline with no server, external assets or network requests. Repository hosting sites may show the source until you download it.

## Run the native workbench

**[M6 passed for source builds](docs/release-report.md).** On Linux or
macOS install [rustup](https://rustup.rs/) and the [platform prerequisites](prototypes/workbench/README.md#run-from-source).
From the repository root, launch the Rust desktop app with

```sh
cargo run --release --locked --manifest-path prototypes/workbench/Cargo.toml
```

The app opens a singlet. Select **Best RMS** to bring the spot radius
from 39.263 to 13.108 µm. [Build the lens from scratch](docs/build-singlet.md)
or [export and reopen a comparison](docs/imaging-study.md#reopen-a-study).
The workbench and command line run without Python. See
[offline builds and upgrades](#build-from-source) to keep a local copy.

## Design a triplet

Choose **File → Design studio** or add `-- --studio` to the launch
command. [Build the Cooke triplet](docs/studio.md) or open its
[Studio file](examples/studio/triplet.json). Compare three fields and
three wavelengths. **Apply focus** reduces weighted RMS radius from
20.051 to 2.615 µm. [Optimizing the front crown](docs/studio-controls.md)
reduces it to 2.418 µm while increasing axial color.

Inspect the [off-axis PSF and MTF](docs/field-quality.md), rotate a
[folded asphere](docs/studio-geometry.md), try a [coating](docs/films.md)
or [exchange a supported ZMX prescription](docs/zmx.md). Save a new
Studio JSON to retain surface shapes, materials, geometry and films.
Classic projects remain separate. Source builds run locally.

## Migrate a project

To convert a compatible 1.0 project to a 1.1 imaging study, choose new
output directories and run

```sh
cargo run --release --locked -- migrate examples/singlet.json --out my-study-copy
cmp examples/singlet.json my-study-copy/backup.json
cargo run --release --locked -- analyze my-study-copy/project.json --out my-results
```

The [migration](docs/project-versions.md#r02--migrate-with-an-exact-backup)
keeps the editable source, writes an exact backup and checks every area
ray before creating the study. Open `my-study-copy/project.json` in
the imaging study. Inspect the exported `my-results/summary.json` and
`my-results/rays.csv` alongside the saved prescription.

## Optimize the achromat

**[M5 passed](ROADMAP.md#design-tools-acceptance).** Open the [design
report](Design.html) to compare the original, refocused and optimized
lens. Weighted RMS radius drops from 27.67 to 21.72 µm, at the cost of
a larger spot on axis. Try trial 1 with and without detector motion,
then inspect trial 11, which still misses the 22 µm limit after refocus.
Use **Apply candidate** or **Undo candidate** to choose which prescription
to download. The original stays available.

To [reproduce the study](docs/design-tools.md), choose a new output directory.

```sh
cargo run --release --locked -- optimize examples/achromat.json examples/design/optimize.json \
  --tolerance examples/design/tolerance.json --out my-study
cargo run --release --locked -- tolerance my-study/candidate.json my-study/tolerance.json
```

## Inspect image quality

**[M4 passed](ROADMAP.md#image-quality-acceptance).** Open the
[achromat comparison](Quality.html) at 100 cycles/mm. Moving the
detector to common RMS focus reduces the all-field spot from 27.67
to 22.54 µm. On axis, the sampled contrast falls from 30.26% to
1.29% and the pattern reverses. Choose **Signed OTF · real** to
see the change of sign. Switch colors to inspect the PSF and
wavefront, then download either detector's prescription to retrace it.

Generate an [offline report](docs/image-quality.md) for a saved
1.1 study with an axial field and a clear first-surface stop.

```sh
cargo run --release --locked -- quality examples/crown.json --report crown.html
cargo run --release --locked -- quality examples/achromat.json --report focus.html
```

## Try the native workbench

**[M3 imaging beta passed](ROADMAP.md#imaging-beta-acceptance).**
Compare the crown singlet and cemented achromat at −3°, 0°, +3° and +6°.
Switch between F, d, C and their weighted mixture. The [independent
replay](docs/trace-evidence.md) checks the saved examples and a refocused
pair.

[![Native workbench with the singlet, calibrated layout, through-focus curve and detector samples](docs/screenshots/workbench.png)](prototypes/workbench/README.md)

For a longer prescription, download the [offline row 200 check](Desktop-check.html)
and open it in a browser. It supplies a lens and compares the original and
your saved copy locally. The editing steps require the workbench.

Start with the example or [build the singlet from one plane](docs/build-singlet.md).
Edit the prescription and pin the original spot. Use **Sweep…** to
[inspect a range of detector gaps](docs/focus-curve.md#u144--explore-a-range-without-changing-the-lens).
Choose **Best RMS** to move the detector. Save to a new JSON file and reopen it. Follow the
[desktop tutorial](prototypes/workbench/README.md) for controls and limitations.
The workbench [checkpoints unsaved edits](docs/recovery.md), including
pending cell and beam text, in a private local directory in plaintext.
Choose **File → Study this lens** to [check and export an unsaved
edit](docs/imaging-study.md#study-this-lens) at the current detector.
Use **File → Crown and achromat examples** to [inspect color correction](docs/imaging-study.md)
without replacing the lens you are editing. Pin **Crown** and switch to
**Achromat** to compare [both spots at one scale](docs/screenshots/study-pair-axis.png).
[Export the pair and reopen it](docs/imaging-study.md#reopen-a-study)
from one portable file to recompute both designs at the saved field and
wavelength in **Spot** or [**Ray fan**](docs/screenshots/study-reopen-fan.png).
In **Fields…**, [change the field angles and weights on a copy](docs/imaging-study.md#i32--try-different-fields).
Use **Spectrum…** to [choose the spectral weights and reference line](docs/imaging-study.md#i33--change-spectral-weights-and-the-reference-line).
In **Focus…**, [try one detector for all fields](docs/imaging-study.md#i36--focus-a-study-copy)
and see which spots grow as the weighted radius falls.
If the spot reports 100% sampled flux, [check the rim probes](docs/imaging-study.md#i28--check-the-rim-when-the-spot-reports-100)
before assuming the aperture is clear.
The editor supports on-axis constant-index projects. Spectral projects open read-only.
See [Run the native workbench](#run-the-native-workbench) for launch instructions.

[Check the reference traces](docs/trace-evidence.md) for the crown and
doublet or inspect a particular launch, surface hit or signed detector
difference in the [v1 archive](data/validation/v1).

## Focus a saved lens

Edit [the singlet prescription](examples/singlet.json), run a trace and reopen its best-focus copy.

```sh
cargo run --locked -- analyze examples/singlet.json --out focus-run
cargo run --locked -- analyze focus-run/refocused.json --out check-focus
```

The first run exports the original design, a refocused copy, first-order properties, spot statistics and ordered ray paths. The second verifies the new detector position. Choose fresh output directories. See the [file format and tutorial](docs/prescriptions.md) and [independent checks](docs/validation.md).

Use [study-copy](docs/project-versions.md#u80--create-a-checked-study-copy)
to inspect the same singlet in the spectral workspace. The command
writes a new file after comparing both CPU traces at the original detector.
In the desktop application, **Study this lens** also shows a
[signed ray fan](docs/imaging-study.md#i27--inspect-the-ray-fan-of-an-edited-lens)
for the current edit without saving a copy.

## Compare color correction across the field

Open the [interactive study](Comparison.html) and [follow the guide](docs/comparison.md) to inspect spot diagrams and ray fans at four detector positions on a shared scale.

The [100 mm comparison](docs/achromat.md) uses three wavelengths and four
fields. At the same detector plane, adding a flint element reduces on-axis
RMS radius from 20.86 to 1.03 µm. At 6° the radius enclosing half the
geometric energy actually increases. Inspect both blur and contrast before
drawing conclusions about resolution. A separate [two-color diffraction
example](docs/sampled-diffraction.md#w24--contrast-from-two-colors)
shows how opposite shifts can cancel contrast. It uses idealized pupils.
[Trace phase at all three colors](docs/dispersive-pupil.md) in both saved
lenses. With the saved color weights, [on-axis scalar diffraction](docs/dispersive-pupil.md#w31--contrast-at-the-saved-detector)
predicts 12.63% contrast transfer for the crown and 30.24% for the
achromat at 100 cycles/mm. In red alone, the crown reverses contrast.
[At 187.5 cycles/mm](docs/dispersive-pupil.md#w32--which-colors-still-carry-contrast)
only the blue line still carries modulation in either lens.

```sh
cargo run --locked -- analyze examples/crown.json --out crown-run
cargo run --locked -- analyze examples/achromat.json --out doublet-run
cargo run --locked -- focus examples/achromat.json --criterion rms
```

[Preview a detector change](docs/prescriptions.md#preview-a-detector-change)
for your own lens. Use `--criterion paraxial` to compare the reference
line's back focal length. Add `--out NEW.json` to keep a focused copy.

## Try the offline experiment

Select **Focus lab** and switch between **Paraxial focus** and **Minimum RMS**. A spherical lens brings rays near its rim to a focus slightly sooner than rays near the axis. Moving the detector about 0.53 mm toward the lens reduces the geometric RMS spot radius by about two thirds.

| 10 mm parallel beam | Gap behind lens | RMS spot radius |
| --- | ---: | ---: |
| Paraxial focus | 49.153 mm | 39.26 µm |
| Minimum RMS | 48.625 mm | 13.11 µm |

The offline viewer projects rays precomputed by the Rust tracer. The prescription is fixed. The CPU library supports arbitrary forward rays through centered spheres and planes with circular clear apertures and wavelength-specific indices. The original file example uses a collimated on-axis disk. The original CLI experiment uses 128 equal-area rings. See [the independent calculation](docs/optics.md) for conventions and error budgets.

The CPU library can report a ray’s [optical path to the detector](docs/optics.md#w17--optical-length-to-the-detector).
The 5 mm marginal ray travels an optical length of 57.658423 mm through
the example singlet. This includes propagation before and after the glass.
To compare [signed phase on a common plane](docs/wavefront-reference.md#w18--signed-phase-on-a-traced-plane),
run `cargo run --locked -q -p meridian-core --example wavefront`. The
CSV shows how moving the reference focus changes phase across the beam.
The [launch disk example](docs/wavefront-reference.md#w19--modes-over-the-launch-disk)
reports piston, both tilts, defocus and residual RMS in waves.
To evaluate phase at the [exit pupil](docs/wavefront-reference.md#w20--phase-at-the-exit-pupil),
run `cargo run --locked -q -p meridian-core --example exit_pupil`.
The singlet's virtual pupil is at z = 1.551724 mm. Two observation
planes give the same projected phase to within 10⁻⁸ waves.

[Compare contrast at three focus settings](docs/singlet-contrast.md).
At 587.5618 nm the modeled singlet transfers about 11.36% of the
modulation at 100 cycles/mm at minimum RMS. At 48.75 mm the stripes
reverse contrast. This scalar calculation uses a traced on-axis pupil.

The CPU library also [traces conics and even aspheres](docs/conics.md#w01--trace-an-aspheric-lens).
Run `cargo run --release --locked -p meridian-core --example aspheric_lens`
for the detector coordinates and optical paths of three rays through two
aspheres. The project schemas still use planes and spheres.

This source beta is experimental. [Physical Linux testing](https://github.com/david-hoffman/meridian-optics/issues/414)
is deferred. An [intermittent Mac test capture](docs/mac-readback.md)
remains a known issue. Off-axis diffraction
and physical GPU qualification remain open. Do not rely on this beta for fabrication decisions.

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

Launch `prototypes/workbench/target/release/meridian-workbench` in a desktop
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

## Development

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

The headless workflow passed Linux and macOS CI. The separate [200-row grid experiment](prototypes/grid/README.md) uses synthetic data. The [M2 desktop acceptance](ROADMAP.md#desktop-alpha-acceptance) records the platform coverage. [Binary distribution](docs/workbench-licenses.md) is deferred.
