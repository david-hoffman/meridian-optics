# Focus a lens in the desktop workbench

The workbench opens an untitled copy of the [M1 singlet](../../examples/singlet.json).
It exercises real prescription edits, an asynchronous CPU trace and local
files. Edit on-axis constant-index projects and open a separate read-only
[imaging study](../../docs/imaging-study.md) for multi-field spectral projects.
The offline [three-line comparison](../../docs/comparison.md) pairs the two
built-in designs on the same scale.
The owner approved Rust with egui/eframe for the
[M2 source alpha](../../ROADMAP.md#desktop-alpha-acceptance).
Binary distribution remains deferred. Keep the original design when experimenting.

## Design Studio

Use **File → Design studio** or `cargo run --release --locked -- --studio`.
[Build a Cooke triplet](../../docs/studio.md), edit glasses and fields,
inspect field diffraction, optimize, measure sensitivity and save a copy.
The [guide](../../docs/studio.md#files-and-calculations) explains which
prescriptions fit the Studio, classic and ZMX formats. To check the
triplet on Linux run `cargo build --locked`, then
`AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --studio-only`.

## Inspect fields and wavelengths

Choose **File → Study this lens** or press Control + Alt + I
(Command + Option + I on macOS) to [inspect an unsaved
edit](../../docs/imaging-study.md#study-this-lens). Finish any draft first.
The beam must fit a first-surface stop and have one wavelength.
Run `python3 smoke-x11.py --lens-study-only` on Linux to check export,
reopening, return to the editor and rejection of a rear stop.

Choose **File → Crown and achromat examples** or press Command/Control + Shift + I.
Choose **Fields…** (Command/Control + Shift + F) to [change field angles
and weights on a copy](../../docs/imaging-study.md#i32--try-different-fields).
**Trace copy** keeps the detector and spectrum fixed. Export to keep the trial.

Choose **Spectrum…** (Command/Control + Shift + L) to [set line
weights and the distortion reference](../../docs/imaging-study.md#i33--change-spectral-weights-and-the-reference-line)
separately from the line selected for the plot.

Choose **Focus…** (Command/Control + Shift + P) to [compare two detector
planes](../../docs/imaging-study.md#i36--focus-a-study-copy). **Minimum RMS**
uses the weighted sampled image. **Paraxial** uses the reference line,
even if a different wavelength is on screen. Export to keep the focused copy.

In **Ray fan** (Command/Control + Shift + D), select a wavelength to
[read the chief angle](../../docs/imaging-study.md#i37--follow-the-chief-ray)
in image space. Positive angles point toward +y.

Choose **Glass…** (Command/Control + Shift + G) to [try a glass
change](../../docs/imaging-study.md#try-another-glass) at one interface.
**Pin & compare** keeps the original on the left after the trial succeeds.
Run `python3 smoke-x11.py --glass-only` to exercise this route on Linux.

To compare the two built-in examples, start with **Crown** and
choose **Pin reference**, then **Achromat**.
Both spots now share a scale. Command/Control + Shift + R toggles the
pin. Hold Command/Control and
use Left/Right to change field or Up/Down to change spectrum. In the
study choose **Open** to inspect a version 1.1 project. **Export…**
(Command/Control + Shift + E) writes the [full results](../../docs/study-export.md)
for the displayed design or pair to a new folder. **Open…** inside
the study accepts [study.json](../../docs/imaging-study.md#reopen-a-study)
to retrace the designs and restore the field, wavelength and Spot or
Ray fan diagram. **Back to editor**
or Escape returns to your editable project, including unsaved changes.
See the [walkthrough](../../docs/imaging-study.md) for the scale, units,
sampling and interpretation of the two designs. On Linux,
`python3 smoke-x11.py --study-only` exercises this route after building
the debug workbench. The full walkthrough includes the same checks.

## Run from source

Install [rustup](https://rustup.rs/) and use a graphical session.
The repository selects Rust 1.90.0. Building and using the workbench
requires no Python installation.

- **Linux** needs a C toolchain, OpenGL and an X11 session with the X11
  keyboard library or a Wayland compositor. Use a desktop portal or Zenity
  for the native file chooser.
- **macOS** needs a linker and SDK for the local build. Apple's Command Line
  Tools provide both (`xcode-select --install` if missing).

Run these commands from `prototypes/workbench`. The first command downloads
the locked dependencies for this machine. Subsequent runs work offline.

```sh
cargo fetch --locked --target "$(rustc --print host-tuple)"
cargo run --locked --offline --release
```

Follow the [singlet tutorial](../../docs/build-singlet.md) to check the
first launch. The [CLI and desktop upgrade guide](../../README.md#build-from-source)
covers both manifests. The workbench uses a separate lockfile to keep
the headless CPU workspace free of graphics dependencies.

### Private packaging checks

Binary redistribution remains deferred under the [dependency and font
audit](../../docs/workbench-licenses.md).

For isolated local installation checks see the [Debian package
pilot](../../docs/debian-pilot.md) and the [Apple Silicon app
pilot](../../docs/macos-local-install.md). Both need the development
toolchain and remove the test installations on completion. The separate
[clean Debian trial](../../docs/debian-pilot.md#u60--clean-debian-13-runtime)
installs two different private builds offline in a disposable container
without a compiler. It requires local Docker access on the build host.
Add `--build-singlet` to [construct a lens in the installed
app](../../docs/installed-singlet.md), pin its spot, refocus and reopen it.
Use `--wayland-rollback` separately to [focus and reopen on native
Wayland](../../docs/debian-pilot.md#u146--focus-and-reopen-on-native-wayland)
with the installed launcher and no X server. The same trial checks the
[row 200 clipboard and saved files](../../docs/debian-pilot.md#u147--reopen-the-200-row-project).
Use `--blank-only` in the [X11 test](../../docs/long-prescription.md#u147--where-the-rows-start-and-stop)
to check row selection and dropping on the heading.

The [private Linux diagnostic](../../docs/kde-blur.md#u49--reproduce-the-private-linux-build)
tests a build without the unused KDE blur and server-decoration clients. The default
workbench uses the original winit. Both Debian pilots can also check
[prepared builds and their own notices](../../docs/debian-pilot.md#u69--install-the-private-linux-builds-with-matching-notices).
The [Xfce keyboard trial](../../docs/debian-pilot.md#u91--launch-from-the-xfce-applications-menu)
checks which version appears in Science after each package change.
The [KWin comparison](../../docs/kde-blur.md#u145--compare-the-clients-under-kwin)
runs both clients on Wayland and compares the focused detector pixels
and saved files. Keep the diagnostic source and binaries local.

## Start a new project

Select **File → New** or press Command/Control + N. The
[one-plane starter](../../examples/blank.json) opens without a filename.
Insert a surface before changing the first index. **Enter** now
[edits the selected row](../../docs/long-prescription.md#u76--edit-after-a-row-command)
after a row command. Follow the
[construction tutorial](../../docs/build-singlet.md) to make the lens
with three cell edits and **Paraxial**, or one paste. **File → Reset to singlet example** returns
to the built-in example. Save your work before discarding any edits.

## Walk through the singlet

1. Check the initial detector gap of **49.152542 mm** behind the rear vertex.
   The spot shows **39.263 µm** geometric RMS radius about the centroid. Click
   **Pin baseline** and **Lock scale** to keep the original image for comparison.
   Choose **Sweep…** or press Command/Control + Shift + T to
   [inspect 48.5 to 48.8 mm](../../docs/focus-curve.md#u144--explore-a-range-without-changing-the-lens)
   without moving the detector. Return with Escape.
2. Select **Best RMS** or press Command/Control + Shift + F. The gap becomes
   **48.625408 mm**, with RMS **13.108 µm**. All 2,048 rays still reach the
   detector. [Zoom the comparison](../../docs/linked-views.md#u140--zoom-a-locked-comparison)
   with the wheel over the spot or [use the − and + buttons beside
   Locked](../../docs/linked-views.md#u141--zoom-the-detector-with-the-keyboard).
   **Fit both** restores the full pair.
   Roll over the layout to zoom at the pointer. Its **Fit** also resets pan.
   Drag the detector or the slider to inspect intermediate gaps.
   The [spot scale stays fixed during a drag](../../docs/linked-views.md#u132--compare-spots-during-a-focus-sweep).
   When unlocked, it fits the results again on release. Escape cancels
   a drag. The − and + controls in the detector panel step by 1 µm. When the window
   is tall enough, click the [through-focus curve](../../docs/focus-curve.md)
   to move the detector. Select **Paraxial** or press Command/Control +
   Shift + P for the current lens's signed back focal length. This can
   differ from the saved gap by one binary64 step. Undo restores each
   previous full-precision setting. The [placement check](../../docs/first-order.md)
   requires a current CPU result and clear space beyond every surface.
3. Select the first radius. Clicking a [surface name](../../docs/long-prescription.md#u54-and-u56--editing-by-surface-name)
   keeps the current column. Press Enter on the first radius, replace it
   with `8` and commit.
   The surface cannot cover a 10 mm clear semi-diameter. The draft stays
   available for repair while the previous design remains visible. Escape
   discards it. Arrow keys navigate, Enter edits and Tab advances. You can
   paste a tab-separated rectangle or enter units such as `0.0051 m`.
   For a flat surface enter [`Inf`, `Infinity` or `∞`](../../docs/editing.md#u138--enter-a-plane-radius)
   in Radius. The cell displays **Plane** after you press Enter.
   An [ellipsis in a number](../../docs/editing.md#u149--read-a-shortened-number)
   marks hidden digits. Select the cell to read the full value below the grid.
   [Typing across cells](../../docs/long-prescription.md#u61--rapid-entry-across-cells)
   gives each committed value its own undo step. [Undo before saving](../../docs/long-prescription.md#u71-and-u73--undo-before-saving)
   checks both the clipboard and the saved lens. **Unsaved** also covers
   a draft. [Save by keyboard](../../docs/long-prescription.md#u78--resume-editing-after-save)
   to resume at the selected cell. [Dismiss a menu](../../docs/long-prescription.md#u66-and-u67--keep-a-draft-while-changing-focus)
   without losing a pending value. Finish the edit before issuing a file
   or beam shortcut. A [composition preview](../../docs/ime.md#u68--compose-a-prescription-value)
   stays separate from the recoverable value until you accept it.
4. Change the first semi-diameter to `4 mm`. The 10 mm beam overfills it.
   The calculated transmission is **64.06%** (1,312 of 2,048 sampled rays).
   Choose **Details**, then **Rejected**. Use **Home** and **Enter**
   for sample 1,312 or **End** and **Enter** for 2,047. When the footer
   says [previous plots](../../docs/linked-views.md#u72--inspect-a-previous-trace-safely),
   [compare the revision numbers](../../docs/linked-views.md#u75--compare-the-shown-and-edited-revisions).
   **Pin baseline** keeps the displayed result. Wait for the new trace
   or choose **Retry** after cancellation. Compare the [gold circle
   and white dashes](../../docs/linked-views.md#u79--read-the-two-rms-radii).
   With a current result, the prescription
   highlights the surface where the ray failed. Follow its
   [path to the front aperture](../../docs/linked-views.md). A skew ray is
   projected onto the y–z plane, so its x displacement is hidden.
   The same [keyboard controls](../../docs/linked-views.md#u62--browse-all-trace-records)
   work for **Detector** and **Layout**. End then Tab leaves the list.
5. Undo the aperture edit, set best focus again and choose **File → Save as**.
   Select a **new** name ending in `.json`. Reopen it and check the detector
   gap. Subsequent **Save** actions verify the existing file and leave
   [independent backups](../../docs/storage.md). **Save recovery copy**
   makes a separate checkpoint for a named document. Open that copy explicitly
   for recovery.
6. After an interruption choose **Open a copy** in the startup prompt or
   **File → Recover a session**. Repair or cancel any pending edit and
   save under a new name. Read the [recovery guide](../../docs/recovery.md)
   for the checkpoint interval, local plaintext storage and safe deletion.

Use **File → Show project path** to check which folder holds the
active project. Press Ctrl+Alt+P on Linux or Command+Option+P on Mac.
The [path dialog](../../docs/path-entry.md#u121--which-project-will-save-update)
leaves the clipboard alone. Close it with Escape.

Use **File → Open by path** or **Save as by path** when no native file
chooser is available. The keyboard shortcuts are Command/Control + Alt +
O or S. On macOS use Option for Alt. Enter a full path or a path relative
to the working directory. Spaces in a name are preserved. A typed path is
limited to 4,096 UTF-8 bytes. A file system may enforce a smaller limit.
The field rejects multiline paste, control characters and text direction
overrides. If you see a warning, edit the text and check the full name.

Confirm an input-method candidate first. Then press Enter again or activate
the action button when the path is settled. An edit and Enter in the same
frame cannot submit the new name. Escape cancels a pending composition
first. Closing the dialog discards the text and its undo history.
The [path checks](../../docs/path-entry.md) include recovery from an
invalid paste and an example with Chinese characters.

To [reorder surfaces](../../docs/editing.md#u139--drag-a-surface-by-its-row-number),
drag a row number onto a visible row or use **Move up** and **Move down**.
Check the insertion line before releasing. Escape cancels the drag.

Command/Control + Z undoes, Shift + Z
with the same modifier redoes. While editing a cell, undo first works on its
draft. At narrow widths switch between **Lens** and **Plots**. Returning
to **Lens** brings the selected cell into view and restores keyboard
navigation. The [compact window check](../../docs/long-prescription.md#compact-windows)
uses the two lens surfaces and the last gap in a longer system. Results are
tagged with revision and sample counts. During a pending calculation the
previous plot can remain visible. Use **Cancel** and **Retry** to test it.

In a prescription cell or a typed file path, the insertion point stays
visible while the field has focus. Hold Shift and use the arrow keys to
select text. See the [idle CPU checks](../../docs/idle.md) for both themes.

## Share a file error

After a failed project file operation, open **File**. Review the
[three-line report](../../docs/storage.md#u110--share-a-file-error)
before choosing **Copy file report**. Use this preview for support.
The local error text and recovery data may contain private information.

## Check the sampling

Choose **2× rings** next to Beam to [check the same detector](../../docs/spot.md#u151--check-a-fixed-detector-in-the-editor)
with twice as many rays. Use Control + Alt + R on Linux or Command +
Option + R on Mac. Each step is undoable and saved with the project.
Inspect the current RMS before choosing Best RMS again.

## Change the incident beam

Open **Beam** or press Command/Control + Shift + B. With the example
at its original gap, enter `0.008 m` and press Enter. The 8 mm beam
gives **19.939 µm** RMS. Reopen the field and try `25 mm`. Each clear
semi-diameter is still 10 mm. Only 1,312 rays reach the detector.
Undo restores 8 mm. The [beam walkthrough](../../docs/beam.md) shows
the expected plot and how to recover a pending edit.

## Inspect a dense spot

**Sampled** means the plot draws [representative hits](../../docs/dense-plots.md).
Choose **Details** for the displayed mark count and offscreen count.
Use the table for any transmitted sample or failure, including rays that
share a display cell. The RMS and transmission always use the full
calculation. At high density the chart shows coverage. Counting or
comparing the brightness of the marks does not measure optical flux.

## Reproduce the checks

```sh
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline
cargo build --locked --offline
```

The Linux [X11 test](smoke-x11.py) needs Python 3, Xvfb, xauth, xdotool,
xclip, a D-Bus session launcher, Mesa software OpenGL, libxkbcommon-x11
and ImageMagick. Run `python3 smoke-x11.py`. It starts a private display and
clipboard, tests the workflow and prints the screenshot directory.
The interruption test terminates only a test child after a checkpoint,
restarts it and checks the restored draft, source and separate Save As.
Use `python3 smoke-x11.py --recovery-only` for the interrupted grid edit.
Use `--blank-only` to build the singlet and visit row 200, `--paths-only` for
typed Open and Save As, or `--beam-only` for the diameter workflow.
Use `--sweep-only` for the detector sweep, uncertain hits, critical
angle and fixed-detector refinement checks.
The optional Pinyin check
adds `--ime` and [extra dependencies](../../docs/beam.md). Set
`AT_SPI_PYTHON=/usr/bin/python3` with PyGObject, the Atspi 2.0 typelib,
gdbus and the accessibility service to verify native labels as well.
The separate [GTK chooser check](../../docs/path-entry.md#u92--native-gtk-dialogs)
uses `--gtk-portal-only` with AT-SPI and the Debian portal packages.
With AT-SPI, `--recovery-only` repeats the interruption with
[the unfinished edit behind Plots](../../docs/recovery.md#u90--inspect-plots-with-an-unfinished-edit)
at 770 × 600. Add `--recovery-peer PATH` to [recover in another build](../../docs/recovery.md#u96--recover-in-another-linux-build)
and repeat in reverse. The `--rapid-only` check also covers
[correction after a rejected row move](../../docs/editing.md#u135--correct-a-rejected-row-move)
and [paste after an accessible row change](../../docs/long-prescription.md#select-a-cell-through-accessibility).
Use `--reorder-only` to isolate the button and drag checks.
See the [macOS frame harness](macos/README.md) for its separate procedure.
The [Wayland Pinyin check](../../docs/path-entry.md#u57-and-u58--pinyin-on-wayland)
exercises a radius draft, its recovery file, a real candidate popup,
clipboard and saved project on a
private Sway desktop at 1× and 2×.

On Debian 13 x86-64, the X11 workflow passed with keyboard, pointer, clipboard,
invalid drafts, clipped and clear beams, pinned sample precision, file conflicts,
dark mode and narrow windows. Focused AT-SPI queries returned the expected
counts and radii despite a GetItems cache warning. The separate dialog tests
used private X11 and Wayland sessions with the GTK portal. Further checks
include speech, candidate input, physical monitor changes, native macOS
dialogs and installation on clean machines. The optional
[foreground runner](../../docs/foreground.md) measures dense workloads on Linux.
Run `python3 -B measure-x11.py --rapid-history` to compare
[Undo and Redo during tracing](../../docs/foreground.md#u107--undo-and-redo-during-tracing)
with a control that waits for each result.
