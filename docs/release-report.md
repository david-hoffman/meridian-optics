# M6 · Source distribution and numerical report

**Passed for source builds on 30 December 2026.** The owner accepted
cloud Linux and macOS CI. [#423](https://github.com/david-hoffman/meridian-optics/issues/423)
records the tested revisions and platform results. The Rust desktop app
and CLI require no Python installation.

## Repeat the native workflow

1. [Build both locked manifests](../README.md#build-from-source). Launch the
   workbench and follow the [singlet tutorial](build-singlet.md). At 2,048
   hits, switching from **Paraxial** to **Best RMS** changes the RMS radius
   from 39.263 to 13.108 µm. Save and reopen both designs.
2. [Export a comparison](imaging-study.md#export-a-comparison) and reopen
   `study.json`. Check the selected designs, field, line and detector
   positions. Keep the entire export directory together.
3. [Migrate a copy](project-versions.md#r02--migrate-with-an-exact-backup)
   and compare the backup with the input. When changing revisions, use
   separate checkouts and saved copies so the previous build can reopen
   the original.

The [Linux run](https://github.com/david-hoffman/meridian-optics/actions/runs/52641040853/job/162902623070)
verified the exports and recovered both interrupted package changes.
Additional cloud tests covered X11 and native Wayland at 1× and 2×.
The [Apple Silicon run](https://github.com/david-hoffman/meridian-optics/actions/runs/52641040853/job/162918470315)
verified 12 bundled probe frames, three exports and recovery in both
directions. These runs used the application sources from
[e011386](https://github.com/david-hoffman/meridian-optics/commit/e011386ce946c4cc55251c3eba24249a4ca4aa27).

## Reproduce the optical checks

From the repository root run the Rust release tests. The additional
developer checks use Python 3.10+ for independent references and to
exercise the optional client in a fresh virtual environment with pip.

```sh
cargo build --release --locked
cargo test --workspace --release --locked
python3 -B tools/test_python_wheel.py -v
python3 -B tools/trace_evidence.py
python3 -B tools/test_image_quality.py -v
python3 -B tools/test_design_tools.py --all-trials -v
```

| Check | Reference and acceptance |
| --- | --- |
| Incident rays | [Independent v1 detector archive](trace-evidence.md). Preserve signed x and y within 10⁻¹² m each. Status, failure surface and order must match exactly. |
| Reversed array | A [singlet](../examples/singlet.json) with a 4 mm rear opening transmits 1,392 of 2,048 launches. All 656 clips retain their slots and absent coordinates. Require exact agreement with the same host's CLI export. |
| Migration | [Both 1.0 examples](project-versions.md#r02--migrate-with-an-exact-backup) keep all 4,096 area samples in total. Compare IDs, states, weights and detector coordinates exactly. The added chief and fan have zero weight. Require byte-identical backups. |
| Focus | The 128-ring singlet gives 48.625408 mm and 13.108176 µm. [Dense quadrature](optics.md) allows 0.000020 mm in gap and 0.002 µm in RMS for this grid. |
| Image quality | [Independent diffraction tests](image-quality.md) check complex transfer, sampling and normalization. The achromat reverses the axial pattern at 100 cycles/mm after geometric refocus. |
| Optimization | [Seed 20261229](design-tools.md) gives 21.722312 µm weighted RMS, 171/256 fixed and 255/256 compensated passes. Check all offsets and both readings at each trial. Apply the documented sensor, slope and sampling budgets. |

For R01 the installed client sends the independent archive's rays in
reverse order within each case and spectral line. Repeated IDs span
different fields. For launchable fixtures the path to the stop is in
air, so back-project each stop target to the launch plane along its
field angle. The result includes 12,878 detector hits, 66 clips and
8 total internal reflections. The other 54 records describe failed
aims and have no incident launch. The separate archive check covers them.

The largest signed differences (computed minus reference) on Debian 13
were +1.50 × 10⁻¹⁷ m in x and +2.43 × 10⁻¹⁷ m in y. This is numerical
roundoff far below the 10⁻¹² m replay limit. The limit is for comparing
these implementations. Real lens uncertainties and the choice of pupil
sampling are much larger. No optical reference data changed.

## Private installation checks

- On [Debian amd64](debian-pilot.md), rebuild both temporary archives
  and require byte equality. Verify the unpacked inventory, interrupt an
  upgrade and a rollback before configuration, then resume. Open the
  saved lens after each change. Check the three user files after removal.
  Separately run the [clean Debian workflow](debian-pilot.md#u60--clean-debian-13-runtime)
  with distinct trusted release builds. Build a singlet, export a study
  and reopen it after rollback. The test environment has no compiler
  and disables the network before receiving either package.
- On [Apple Silicon](macos-local-install.md), verify the existing
  executable signature, bundle inventory and hashes. Launch the two
  application variants in fresh homes with an empty command search
  directory. Interrupt replacement in both directions and verify both
  bundles and the adjacent projects before retrying. The bundled probe
  exercises the tutorial and three exports separately from the release
  executable. The runner has Xcode installed.
- See the [target inventory](distribution-review.md) for the private
  variants, licenses and data provenance. The [release check](workbench-licenses.md#generate-and-check)
  must still fail while rights questions are open.

## Deferred binary distribution

The [physical Linux walkthrough](https://github.com/david-hoffman/meridian-optics/issues/414)
and a clean Mac installer trial without developer tools remain deferred.
The [redistribution review](https://github.com/david-hoffman/meridian-optics/issues/33)
needs the applicable Apple agreement and final payload. For an authorized
release, bind checksums and notices to the actual signed artifacts and
verify their signing identity, notarization and platform acceptance.
Local integrity checks and disposable packages do not establish those results.
