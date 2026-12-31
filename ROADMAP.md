# Meridian roadmap

**First product goal** — Open a lens, change its prescription, understand the effect on the image and save a reproducible design on Linux or macOS. A collimated beam and a single spherical lens give us a result we can check by hand. The next design is a two-glass achromat that tests color correction and off-axis performance.

**M0–M12 passed.** On 30 December 2026 the owner accepted
source distribution for M6, with cloud Linux and macOS CI as platform
evidence. The native Rust workbench uses egui/eframe.

### Design Studio acceptance

[Build a Cooke triplet from blank](docs/studio.md) or open the
[saved example](examples/studio/triplet.json). Compare geometric spots,
[wavefronts and directional MTF](docs/field-quality.md) at three fields.
Refocus from 20.051 to 2.615 µm RMS. [Fit one radius](docs/studio-controls.md)
to reach 2.418 µm and inspect the color penalty and compensated yield.

Use the [folded asphere](docs/studio-geometry.md) for 3D inspection,
[exchange a sequential ZMX subset](docs/zmx.md) and export a manufacturing
review. [Inspect films and polarization](docs/films.md) along a ray and
propagate a Gaussian in the exit medium. The [verification record](https://github.com/david-hoffman/meridian-optics/issues/426)
covers independent calculations and automated platform evidence.

### Distribution qualification

[Build from the locked sources](README.md#build-from-source), follow the
[singlet tutorial](docs/build-singlet.md) and [export and reopen a comparison](docs/imaging-study.md#reopen-a-study).
A [compatible 1.0 lens](docs/project-versions.md#r02--migrate-with-an-exact-backup)
can become a 1.1 study while retaining a byte-exact backup. Neither the
desktop app nor the CLI requires Python.

The [numerical report](docs/release-report.md) and
[platform results](https://github.com/david-hoffman/meridian-optics/issues/423)
cover the source workflow. Binary redistribution, signing and notarization
are deferred. The [dependency review](docs/distribution-review.md) and
[physical Linux follow-up](https://github.com/david-hoffman/meridian-optics/issues/414)
remain separate from M6.

### Design tools acceptance

The [achromat study](Design.html) reduces weighted RMS radius from
27.67 to 21.72 µm. Check the tradeoff between the axis and +6° before
adopting the change. With the example fabrication errors and a 22 µm
limit, 171 of 256 trials pass with a fixed gap and 255 pass after
bounded refocus. The [replay guide](docs/design-tools.md) covers
the independent checks, numerical limits and recovery of the original.
See [verification results](https://github.com/david-hoffman/meridian-optics/issues/421).

### Image quality acceptance

At 100 cycles/mm the [achromat comparison](Quality.html) shows the
effect of moving one detector for all fields. Geometric RMS improves
while axial contrast falls and reverses. Inspect the signed transfer,
PSF, wavefront, grid and alias diagnostics by wavelength. The
[reproduction guide](docs/image-quality.md) records the independent
differences, Airy and sampling checks and axial model limits.
[Sequential aspheres](docs/conics.md#w01--trace-an-aspheric-lens)
use a separate CPU interface. The [verification record](https://github.com/david-hoffman/meridian-optics/issues/419)
tracks the source builds and automated platforms.

### Imaging beta acceptance

[Pin the crown and choose the achromat](docs/imaging-study.md#compare-the-two-examples).
At z = 103.39 mm, the combined on-axis RMS radii are **20.856 and
1.026 µm**. At +6° the F-line radii are **89.363 and 56.981 µm**.
Inspect all four fields and the three wavelengths, switch between
spots and signed fans, then [export and reopen](docs/imaging-study.md#export-a-comparison).
A [focus trial](docs/imaging-study.md#i36--focus-a-study-copy) keeps
the original detector available for comparison.

The [independent tracer](docs/trace-evidence.md) corroborates the
saved projects and the two-plane trial. Nominal glass, centered
surfaces and sampled geometric rays limit the result. The [platform
record](DEVELOPMENT_STATE.md#m3-imaging-beta) covers automated Linux
and macOS verification. Distribution remains source-only.

### Desktop alpha acceptance

Starting from a new lens, paste the two surfaces, undo and redo the edit,
pin the spot and lock its scale. Best RMS moves the detector from
49.152542 to 48.625408 mm. Reopening the two saved lenses reproduces
**39.263 and 13.108 µm** RMS radius with 2,048 detector hits each.
Use the [offline walkthrough](Desktop-check.html#visit) to repeat it.

- **macOS.** The [corrected owner handoff](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-8170350387)
  confirms U01–U05 on the physical M4. The [session record](docs/mac-m2-session.md)
  separates hands-on use, native file dialogs and automated input.
- **Linux.** The owner accepted the [locked X11 build under Xvfb](docs/installed-singlet.md#u05--repeat-from-a-locked-linux-source-build)
  and [native Wayland trials](docs/debian-pilot.md#u146--focus-and-reopen-on-native-wayland).
  These cover keyboard editing, linked plots, file protection and recovery.
  [Physical Linux testing](https://github.com/david-hoffman/meridian-optics/issues/414)
  remains a deferred hardware check.
- **Known issue.** An intermittent transparent Mac capture remains
  unexplained. [U109](https://github.com/david-hoffman/meridian-optics/issues/250)
  is non-blocking. Preserve the first failure and investigate on recurrence
  using the [existing diagnostics](docs/mac-readback.md#keep-the-first-failure).

### Demonstrations and earlier work

Move the detector in the [offline focus lab](Meridian.html#focus) or
run the [file workflow](docs/prescriptions.md).
The [installed Debian trial](docs/installed-singlet.md) built, focused
and reopened a singlet. The [file-version check](docs/installed-singlet.md#u03--which-file-does-save-replace)
follows the Save destination after the editor rejects a study.
The [nested KWin comparison](docs/kde-blur.md#u145--compare-the-clients-under-kwin)
checked both Wayland clients through maximize, restore and reopen.
The [installed Wayland trial](docs/debian-pilot.md#u146--focus-and-reopen-on-native-wayland)
checks the rendered RMS circles and saved lens across upgrade and rollback.
[Check the prescription edges](docs/long-prescription.md#u147--where-the-rows-start-and-stop)
when part of a row is visible under a column heading.
[Build a lens by keyboard at 2×](docs/debian-pilot.md#u148--build-and-reorder-a-lens-at-2)
and verify the corrected row order after rollback.
[Read a long index in a narrow cell](docs/editing.md#u149--read-a-shortened-number)
and see how the last digits change the transmitted ray count.
[Check focus at more than one pupil radius](docs/spot.md#u150--when-one-radius-predicts-zero-blur)
even if the sampled transmission looks right. Use [2× rings](docs/spot.md#u151--check-a-fixed-detector-in-the-editor)
to see how the answer changes at a fixed detector.
The [Mac trial](docs/macos-local-install.md)
replaced and restored two same-version apps. If a capture fails,
[inspect the previous images and graphics log](docs/mac-readback.md#keep-the-first-failure)
before repeating the trial. The [offline desktop
walkthrough](Desktop-check.html#visit) includes a keyboard singlet,
recovery, display checks and a downloadable million-ray lens.
The [native Mac file check](docs/mac-m2-session.md#u16--native-file-dialogs)
verified Save As and Open. The designer reviewed the [double Gauss on Mac](docs/mac-m2-session.md#double-gauss-review--28-december-2026-utc)
and approved the [focus, analysis, cancellation and recovery changes](docs/workflow-review.md#designer-decisions).
U111 completes the review. Implementation of those decisions is deferred.
In the current grid, [enter a plane as infinity](docs/editing.md#u138--enter-a-plane-radius)
or [drag a surface by its row number](docs/editing.md#u139--drag-a-surface-by-its-row-number).
[Wheel zoom](docs/linked-views.md#u140--zoom-a-locked-comparison)
keeps the two detector images at the same physical scale.
[Keyboard zoom](docs/screen-reader.md#u141--read-the-spot-scale-while-zooming)
also exposes the physical range and cropped counts to assistive technology.
After a study, [return to the selected cell](docs/imaging-study.md#u143--choose-a-lens-and-return-to-its-prescription)
even when you started on the compact Plots tab.
[Inspect a range of detector gaps](docs/focus-curve.md#u144--explore-a-range-without-changing-the-lens)
while leaving the saved prescription and current detector in place.

M3 has a [paired imaging study](docs/imaging-study.md),
[signed ray fans for an edited lens](docs/imaging-study.md#i27--inspect-the-ray-fan-of-an-edited-lens) and
[independent replay](docs/trace-evidence.md). The [common focus comparison](docs/common-focus.md)
shows what the on-axis spot gives up when one flat detector serves all fields.
[Try different angles and field weights](docs/imaging-study.md#i32--try-different-fields)
on a copy and reopen the exported study at the same field and wavelength.
[Change the distortion reference](docs/imaging-study.md#i33--change-spectral-weights-and-the-reference-line)
while keeping the plotted wavelength and detector fixed.
[Check the smallest ray weight](docs/prescriptions.md#i34--check-the-smallest-ray-weight)
before tracing either axis at extreme contrast.
[Focus a saved design](docs/prescriptions.md#preview-a-detector-change)
with a fresh trace at the proposed gap.
[Read both choices from the starting trace](docs/common-focus.md#i35--read-both-focus-choices-from-the-same-trace)
even when only one has a physical solution.
[Try a common focus in the workbench](docs/imaging-study.md#i36--focus-a-study-copy)
and reopen the pair with both detector positions intact.
[Follow one chief ray](docs/imaging-study.md#i37--follow-the-chief-ray)
to see how the intercept moves with the detector.
[Move a finite object](docs/first-order.md#i39--where-does-a-finite-object-form-an-image)
past the front focal plane in a CPU example. Check signed magnification
against rays aimed at the actual spherical stop.
[Illuminate the entrance from one point](docs/point-source.md)
and compare power and best focus with an independent rim calculation.
[Preview a point through a saved lens](docs/prescriptions.md#preview-a-finite-object)
and check the detector against an independent integral. An
[uncertain oblique contact](docs/batch.md#i42--can-the-aperture-settle-a-grazing-hit)
stops the preview before it reports transmitted power.
[Inspect unresolved samples](docs/prescriptions.md#diagnose-an-unresolved-ray)
and [recover a valid trace](docs/focus-curve.md#i43--recover-from-an-unresolved-ray)
without applying focus from a previous revision.
[Trace a ring at the critical angle](docs/batch.md#i44--a-ring-at-the-critical-angle)
and check the signed detector limits on either curvature.
[Replay every ray after refocusing](docs/trace-evidence.md#i38--replay-the-refocused-achromat)
to check the unselected colors and the field whose spot grows.
[Compare the saved and focused
copies](docs/imaging-study.md#i31--compare-two-detector-positions-for-the-same-lens)
by detector position in both spots and fans. The solver distinguishes
[a translating spot from a real minimum](docs/common-focus.md#i30--when-every-spot-translates-without-changing-size).
[Two boundary integrals](docs/common-focus.md#i25--a-rear-aperture-can-hide-lost-rays)
show why 64 rings can still miss a clipped edge. The native spot diagram
and CLI [flag failed probes when the area grid misses the loss](docs/imaging-study.md#i28--check-the-rim-when-the-spot-reports-100).
The [offline study](docs/comparison.md)
lets readers compare all four detector choices on the same plot scale.
M4 has [conic geometry](docs/conics.md),
[pure conic intersections](docs/conics.md#w12--locate-a-pure-conic-contact-on-a-segment),
[polynomial contacts](docs/conics.md#w13--find-the-first-contact-with-polynomial-sag),
[aperture comparisons](docs/conics.md#w14--test-the-aperture-at-the-contact),
[refraction controls](docs/conics.md#w16--follow-a-contact-through-refraction),
[optical lengths to the detector](docs/optics.md#w17--optical-length-to-the-detector),
[signed phase on a plane](docs/wavefront-reference.md#w18--signed-phase-on-a-traced-plane),
[launch disk modes](docs/wavefront-reference.md#w19--modes-over-the-launch-disk),
[exit pupil phase](docs/wavefront-reference.md#w20--phase-at-the-exit-pupil),
[finite source phase](docs/wavefront-reference.md#w22--one-finite-object-point),
[clipped pupil power](docs/field-illumination.md#w28--a-thin-crescent-reverses-the-power-centroid),
[a folded pupil](docs/field-illumination.md#w29--two-clear-rays-reach-one-pupil-point)
and [wavelength-specific pupils](docs/dispersive-pupil.md)
with [diffraction references](docs/diffraction-reference.md),
[sampled PSF and OTF](docs/sampled-diffraction.md),
[two-color contrast](docs/sampled-diffraction.md#w24--contrast-from-two-colors),
[traced singlet contrast](docs/singlet-contrast.md),
[contrast in the saved lenses](docs/dispersive-pupil.md#w31--contrast-at-the-saved-detector),
[the cutoff at each wavelength](docs/dispersive-pupil.md#w32--which-colors-still-carry-contrast)
and [axial contrast after common focus](docs/dispersive-pupil.md#w33--axial-contrast-after-common-focus).
Saved projects still use planes and spheres. The [GPU experiment](prototypes/gpu/README.md)
needs physical Vulkan and Metal evidence. Routing stays disabled.
See [current work](DEVELOPMENT_STATE.md), the [task tracker](TRACKER.md)
and [earlier results](DEVELOPMENT_HISTORY.md) for details.

## Milestones and exit tests

The README bar counts the M0–M12 gates marked **Passed** below.
Update a gate only after verifying its release condition. The first
pending gate shows its own task count from [the tracker](TRACKER.md).
This identifies the next gate even while development is paused.
Tasks vary in scope. The count does not estimate time remaining.

| Stage | Gate | Demonstration | Release condition |
| --- | --- | --- | --- |
| M0 · Feasibility | Passed | Move the image plane on a fixed singlet. | CLI, interactive study and independent calculations agree to the stated precision on Linux. |
| M1 · Headless design | Passed | Edit a text prescription, trace, refocus and export a bundle of results. | A clean Linux and macOS checkout reproduces the reference file and reports a deliberately invalid design precisely. |
| M2 · Desktop alpha | Passed | Build that singlet without writing code. | [Source builds](#desktop-alpha-acceptance) on physical macOS and automated Linux (Xvfb/X11 and Wayland) demonstrate edit, undo, spot comparison, save and reopen. |
| M3 · Imaging beta | Passed | Compare a singlet and an achromat at three wavelengths and several fields. | A second tracer corroborates the agreed cases. Anyone can reproduce the comparison from the saved projects. |
| M4 · Image quality | Passed | Check whether a sharper geometric spot also improves image contrast. | Wavefront, PSF and MTF pass analytic and sampling-convergence tests with conventions visible. |
| M5 · Design tools | Passed | Optimize the achromat, then estimate yield under fabrication errors. | A seeded run reproduces its evidence and the original remains recoverable. |
| M6 · Distribution | Passed | Build from source, follow the tutorial, export results and upgrade safely. | Locked Rust builds pass native workflows on cloud Linux and macOS CI. Verify compatibility, backup, rollback and the [numerical report](docs/release-report.md). |
| M7 · Spectral design | Passed | Build a Cooke triplet in the native workbench. | Edit real glasses, fields and wavelengths, inspect spots, refocus and reproduce results from a saved project. |
| M8 · Spatial geometry | Passed | Trace a tilted fold and an asphere. | Check surface intersections, breaks, decenter, reflection and physical paths. |
| M9 · Field diffraction | Passed | Compare image contrast across the field. | Validate wavefront, PSF and tangential and sagittal MTF with independent calculations. |
| M10 · Design controls | Passed | Improve a design and measure sensitivity. | Interactive optimization and tolerancing preserve the source and repeat the results. |
| M11 · Exchange | Passed | Exchange a lens and inspect its layout. | Verify ZMX round trips, 3D inspection and manufacturing reports. |
| M12 · Physical optics | Passed | Add a film stack, inspect polarization and propagate a beam. | Verify power, phase and diffraction against analytic cases. |
| GPU · Parallel track | Parallel | Accelerate large geometric previews on qualified devices. | Meet the accuracy, failure and speed gates in [compute](docs/compute.md) or leave acceleration disabled. |
| Lab · Longer term | Parked | Explore additional optical regimes. | Require a use case, public reference problem, cost estimate and separate decision before expanding scope. |

## Working rules

[TRACKER.md](TRACKER.md) owns status and dependencies. The [offline board](Meridian.html) is generated from it.
After an explicit owner restart, pick a ready task, update its row, attach tests and commit the result. Split tasks before work if they cannot be verified in one change. Record a reason and a path to unblock stalled work. The [agent guide](AGENTS.md) defines the handoff.

Each milestone needs one saved example or demonstrable workflow, automated checks, a short user-facing explanation of limits and a recorded platform result. Each platform needs its own evidence. Dates and throughput estimates wait for measured development and hardware data.

## Scope decisions

- Distribute free and open-source software as [source](prototypes/workbench/README.md#run-from-source). Keep [binary redistribution review](docs/workbench-licenses.md) (U17) and [screen reader listening](docs/screen-reader.md) (U23) parked. Retain keyboard navigation, accessibility regression tests and release safeguards.
- Preserve centered 1.x files. Use Studio for sequential coordinate breaks, reflections, even aspheres and coatings.
- Use open prescriptions, published equations and independently built UX. Native commercial file compatibility needs a rights and fidelity review. No proprietary catalog or application is required.
- Keep local projects usable offline. No server, account, cloud compute or external telemetry is required. Python automation and GPU hardware stay optional.
- The largest schedule risks are silent optical convention errors, editing large prescriptions smoothly, redistributing material data and validating on real Mac hardware. Address these with fixtures, an early grid test, source records and a dual-platform release gate.
