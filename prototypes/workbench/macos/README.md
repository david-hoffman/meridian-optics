# Workbench window check on macOS

Run from a macOS graphical session with WindowServer, OpenGL, Python 3 and the repository toolchain.

```sh
cd prototypes/workbench
cargo build --locked
rustfmt --edition 2024 --check macos/probe.rs macos/launcher.rs
python3 macos/smoke.py
```

After a successful run, archive `prototypes/workbench/target/macos-smoke/` in CI. If `CARGO_TARGET_DIR` is set, look for `macos-smoke/` there instead. The application has a 45-second timeout. On an isolated Linux display the same harness can be checked with `python3 macos/smoke.py --linux-control`, which writes separate output to `target/linux-control/`.

The script compiles the workbench entry module as a temporary library with a probe child module. In that temporary copy, a guard before dialog dispatch rejects positive choices except for the exact typed fixture submitted with Enter. It runs even when a native response arrives in the initial update. A changed dispatch site stops the build for review. The other modules and built-in example come from the checkout. The child drives `Bench::update` in a native eframe window. It supplies egui input and shortcuts inside the process and reads only the app's own framebuffer. Native panels may take focus. Run the default checks unattended in an isolated session. The [grid helper](../../grid/macos/smoke.py) converts RGB data to PNG using Python's standard library.

| Capture | Expected workbench state |
| --- | --- |
| `initial.png` | The CPU worker traced 2,048 rays. The gap is 49.152542373 mm and the RMS radius is 39.262813488 µm. |
| `best-rms.png` | Command + Shift + F applies the 48.625407767 mm gap. Reprojecting cached exits yields 13.108175889 µm. Undo is available and the document has unsaved edits. |
| `undo.png` | Command + Z restores the original gap, RMS radius and saved state. Redo is available. |
| `dark.png` | Command + Option + D changes the panel colors. The same optical result remains current. |
| `narrow.png` | A native resize to 770 × 600 points shows the compact lens view. |

The probe waits for matching editor, worker and plot revisions. It checks the [128-ring reference](../../../docs/validation.md#error-budgets) within 10⁻⁸ mm in gap and 10⁻⁶ µm in RMS radius, allowing for rounding of the tabulated values. It checks for the masthead, panel colors and visible spot samples in the wide view. `probe.txt` records revisions, ray counts, optical results, window geometry and physical pixel sizes. Review all images for readability.

## U40 construction from a new project

After the original five frames and file checks, the automated harness
restores the wide window and sends Command + N. It checks the afocal
plane, clicks **+ Insert**, focuses the new gap through an in-process
accessibility event and navigates to the first radius. It pastes
[two rows](../../../docs/build-singlet.md) and captures `constructed.png`
after committing them. The worker must report 2,048 rays and 39.262813488 µm
RMS. The harness saves the new prescription, starts another project and
reopens the saved one. It checks each optical input and the recomputed
result. The bundled probe also runs this workflow. Manual acceptance
keeps the original five frames.

## I10, I11, I14 and I15 imaging study

Before saving the constructed lens, the automated probe sends
Command + Shift + I. It waits for the crown singlet's on-axis RMS
radius of 20.856 µm, cancels **Focus…**, clicks **Achromat** and
checks for 1.026 µm. Command + Shift + P opens the
[I36 focus choices](../../../docs/imaging-study.md#i36--focus-a-study-copy).
The probe checks both gaps, presses Enter and waits for 27.6723 → 22.5446 µm
overall and 1.026 and 16.172 µm on the two plots. Keeping the original
pinned, it reopens the dialog and compares the paraxial plane. It checks
27.6723 → 27.2350 µm overall and 1.026 and 1.375 µm on axis. It then
unpins and reloads the saved example.
Command + Right twice selects +6° with 1,536 hits and 58.092 µm RMS.
Command + Down selects F at 486.1327 nm with 512 hits and 56.981 µm RMS.
The values follow the [independent calculation](../../../docs/achromat.md)
at 32 annuli and 16 azimuths. The probe checks the displayed values and
blue samples in `study.png`. It pins the crown at +6°, switches to
the achromat and checks 61.419 and 58.092 µm at ±200 µm. Selecting F
keeps that scale. The `paired-study.png` capture requires two
separate visible groups of blue samples. The probe checks 89.363 and
56.981 µm. It exports the pair by typed path into the private test area.
The Python check verifies the selected indices, prescriptions and counts,
and reduces the F-line ray coordinates independently to check both RMS
radii. The probe unpins, changes the selection to +3° and all lines,
then opens the exported study.json. The paired capture is taken only
after the saved +6° F selection, role labels, fresh calculation message
and both radii return. It then chooses **Back to editor**. The prescription,
revision, undo and dirty state must survive before the save and reopen
checks continue. The bundled probe verifies the same exports. The manual
picker checks are unchanged.

## U82 · Verify three study exports

The automatic run captures twelve frames. It keeps one unsaved
two-surface lens through three visits to the imaging workspace. Each
return must restore the same prescription, revision, current result,
Undo state and empty file binding. The probe also checks egui focus on the
selected cell at each return. This is an app-local focus check. Native
VoiceOver still needs a listener. The ordinary save then writes the
original version 1.0 design.

* **Study this lens** uses Command + Option + I. The test expects
  **Untitled** and 2,048 hits at **39.263 µm** in `lens-study.png`.
  The exported **Lens study** contains the checked 1.1 copy, a single
  0° field, the combined spectrum and no reference.
* **Pinned pair** retains the +6° F-line comparison and reopening
  checks above.
* **Glass pair** changes S2 from N-BK7 to N-F2 in Crown. Both titles
  still say Crown. The probe checks the glass names and the two
  F-line results in `glass-trial.png`. The on-axis field has zero-based
  index 1 because the prescription begins at −3°. Line 0 is F.
  Expect **37.431 µm** on the left and **782.604 µm** on the right.
  [Inspect the Linux control at 1024 × 642](../../../docs/screenshots/glass-f-control.png).

The Python check reads fixed paths in the disposable test directory.
It compares each embedded and standalone prescription with the expected
input and checks the complete set of field and line metrics. It counts
area, chief and fan rows separately. For the selected entries it computes
the centroid and RMS radius from the equal-area detector hits with
`math.fsum`. Compare each of the five radii to the summary and CSV at
relative tolerance 10⁻¹⁰ and to the display within 0.0005 µm.

For **Pinned pair**, [I20](../../../docs/trace-evidence.md#i20--check-the-desktop-comparison)
also checks all 12,816 ray records and 32 metrics rows against the
independent v1 trace. The combined spots use F, d and C weights
of 1, 2 and 1. The private probe copies the verification scripts,
manifest and compressed reference into its test directory after the
release launch. These files stay outside the application bundle.

Both the regular and private Foundation builds must capture all twelve
frames. A Linux control verifies these events and exports locally. Require
separate Apple execution before attributing the result to macOS.

## U53 long prescription

The final step of the automated run opens an independently generated
[200-surface singlet](../../../docs/long-prescription.md) after the
constructed project and comparison checks. Both automated probes load
this fixture. The manual picker procedure omits it.

The test clicks the **air002** name, sends End and Right, then resizes
to 770 × 600. It checks that the last gap stays entirely visible and
has keyboard focus. An edit of zero must report a positive-length
error on row 200 without changing the current trace. Escape, a paste
of 48.93712567890123 mm, undo and redo exercise both traces. Each
must have all 128 rays and the expected RMS radius within 10⁻¹¹ µm
of the tabulated reference. `row-200.png` captures the corrected gap
and 3.769 µm result after redo. The final capture precedes Save As.
The probe checks the saved copy, retained undo and unchanged original.

## U106 · Scrub the detector

After reopening the constructed singlet, the probe finds the detector
handle and performs [two drags](../../../docs/linked-views.md#u106--preview-a-detector-move-cancel-and-commit).
Read the five U106 lines in `probe.txt`. Check for the independent
meridional verification in the command output. The displayed gaps
depend on the native layout scale.

## U105 · Follow a rejected ray

After reopening the Unicode copy, the window opens the 4 mm front
aperture fixture. Check the [linked selection and coordinates](../../../docs/linked-views.md#u105--check-a-rejected-path-in-a-native-window)
in `rejected-path.png`. Browsing with End must leave the rear row
selected. Enter on ray 2047 must select S1 in the plots and grid.

## U144 · Read a detector interval

On the same clipped lens, the probe opens [Sweep](../../../docs/focus-curve.md#u144--explore-a-range-without-changing-the-lens)
with Command-Shift-T. The endpoint RMS radii should read 18.929 and
6.726 µm. The current gap is above both limits. Escape must leave
the file, detector and clean history intact. Look for one
`U144 verified 48.5 and 48.8 mm` line in the log. This sequence uses
egui events in the window and adds no readbacks.

## U103 · Recover the rejected gap in a new process

The automated walkthrough also runs the [interruption check](../../../docs/recovery.md#u103--restore-the-last-gap-on-row-200).
It allows 30 seconds for a private checkpoint, interrupts only the
test process that created it and gives a fresh process 45 seconds
to open a copy, cancel the rejected draft, save and reopen the lens.
Check for `U103 verified` in the command output. Only the original
walkthrough writes the twelve archived frames.

For a reader failure, compare [the recovery and graphics reports](../../../docs/mac-readback.md#when-the-recovery-reader-fails).
The disposable probe observes the actual **Open a copy** button response
and returns its click result unchanged. Read `phase=release` for the
click and `phase=ready` or `phase=timeout` for the four lens checks.
The five-second wait for the recovered lens starts after release.

## U126 · Read a checkpoint from the other build

Run `python3 -B macos/switch_app.py` from the workbench directory
under the [local Mac pilot requirements](../../../docs/macos-local-install.md).
The two U103 checks above still run independently. After both pilots,
the existing debug probes exchange the row 200 journal in both directions.
Each direction has its own home and source file. Compare the two
`U126 recovery probe SHA-256` values. The executables must differ.
The U126 copy digest must match the canonical row 200 edit, including
the full detector gap, and both interrupted checkpoints must survive.

This cross-check runs before the regular bundle replacement. Only
the test executables support the interruption and restore commands.
A release-bundle recovery trial with physical input is still needed.

## U112 · History while tracing

The automatic walkthrough runs [a separate history process](../../../docs/foreground.md#u112--keep-the-previous-ray-during-history)
after recovery. Look for four `U112 lens=` lines with plot 1, separated
by Command-Z, Shift-Command-Z and Command-Z. The last line must report
lens 5 and plot 5. The `--rapid-history` argument belongs to the test
binary. Only that process holds prepared results. It adds no screenshots.

## U93 · AppKit history shortcuts

For the last row, the Mac probe sends **Command-Z** and then
**Shift-Command-Z** through the visible smoke window’s content view.
The [helper](panels.m) calls `keyDown:` and `keyUp:` with local
ANSI Z events and clears the modifier state. It runs on the main
queue outside the current frame. It never posts input, activates a
window or reads the pasteboard.

Check `probe.txt` for both `Row 200 AppKit` messages, once each in
order. For each shortcut, winit and egui must deliver Z with the
physical Z key, Command and the expected Shift state. A repeated
press, an unexpected key, reordered events or a missing release
fails the run. There is a five-second timeout. Undo must restore
revision 3 and 2.463 µm RMS. Redo must reach revision 4 and
3.769 µm RMS before Save As. The Linux control supplies the event
pair at the egui boundary and prints `Row 200 Linux control`.

Apart from the history and project path shortcuts and the text
composition callbacks below, keystrokes and paste start at egui.
First-responder and menu routing, physical keyboards, non-US
layouts, system clipboard delivery, input source selection and moving
between physical displays need separate checks.

## U98 · Compose a path on the Mac

The extended probe keeps the 200-row lens open after saving
`Long copy.json`. In a second typed Save As, it pastes **Lens**
and drives the smoke window’s `NSTextInputClient` on the main queue.
Look for these five lines in order in `probe.txt`.

```text
Path AppKit ni hao verified
Path AppKit cancel verified
Path AppKit guang xue verified
Path AppKit commit verified
Path AppKit reopen verified
```

The first `setMarkedText` must show **Composing  ni hao** beside
the field. After `unmarkText` the label must disappear and the
path must still read **Lens**. Mark **guang xue** next. Only
`insertText` should extend the path to **Lens光学**. Each phase
checks the incoming egui events, the text painted in the dialog
and that the file worker stays idle. A separate paste supplies
**.json** and Return submits the exact name. The saved file must
match the earlier edited copy byte for byte. Reopening it must
restore the same prescription and clear Undo.

Run `python3 macos/smoke.py` on a Mac. The Linux control supplies
the corresponding egui events and reports **Linux control**.
The automated source and bundle probes run these steps. The manual
picker uses its original file paths. The callbacks
exercise the app’s text client without opening a candidate window
or changing the user’s input source. Check real candidate selection
and placement separately under U01.

## U122 · Distinguish two project folders

The extended probe selects the rear gap on row 200 of the reopened
`Lens光学.json`. It sends **Command+Option+P** to the smoke window’s
content view. The press and release must reach egui as logical and
physical P with Command and Option. The painted path and the native
Close button’s accessibility help must match the full file path.
Escape must remove the path from the accessibility tree and return
to the same cell with **48.93712567890123 mm**.

Next the probe saves `Set 2/Lens光学.json`, tries to save over the
first file and requires the existing-file error. Repeating the
shortcut must identify the copy in **Set 2** and preserve the error.
Both files and `Long copy.json` must have distinct file identities
and identical bytes. All 128 rays must still reach the detector at
3.768847229154 µm RMS. The dialog must never request a clipboard copy.

In `probe.txt`, look for five `U122 AppKit` lines in order. They cover
opening and closing the first path, rejecting the collision, then
opening and closing the second path. A **focused** result requires
both native focus queries to identify Close or the gap cell. With
**not-key** the window is inactive and native focus remains unverified.
The Linux control reports **local** for the egui checks. Use a physical
Mac to check keyboard routing and VoiceOver speech separately.

## U23 native accessibility

After the five frames, the Mac probe reads `accessibilityChildren` on its own content view. The first read can return a placeholder while AccessKit requests a tree from egui. The probe waits up to five seconds per phase. It requires eight native cell roles and checks the rear gap title, help and full value of 49.152542372881356 mm.

The helper calls `setAccessibilityFocused:` on that cell. Only a matching AccessKit focus event may enter the probe. F2 opens the gap text field and Escape must restore the cell, clean document and redo history. Both actions use in-app events. Check the `AppKit gap` lines in `probe.txt`.

When the probe window is key, its `accessibilityFocusedUIElement` and the target's `isAccessibilityFocused` must agree. Otherwise that phase reports `native focus unverified`. The tree, action and local state checks still run. The probe never forces activation or uses system-wide accessibility APIs. It does not establish VoiceOver speech, navigation or actual key translation. The Linux control skips the AppKit checks.

## U16 file dialogs

In the automatic run, the Mac probe then opens both native pickers through the workbench's Command + O and Command + Shift + S handlers. The temporary launcher links a small [AppKit helper](panels.m) built with Xcode command-line tools. It checks the visible sheet's class and message, checks the Open settings or proposed Save As name, then sends `cancel:` to that panel on the main queue. Each cancellation must return through the application's asynchronous picker and leave the unnamed project and redo history intact. A missing panel or immediate backend failure fails the check. The test never grants desktop permissions, sends system events or reads other applications' windows.

On both operating systems the probe also cancels a typed path with Escape, saves to a fresh file in its temporary working directory, checks the exact project text and reopens it through the path dialog. Verify the cancellation lines and both typed path results in `probe.txt`. The Linux control omits AppKit checks.

## Optional manual acceptance

Apple documents that [the OK action](https://developer.apple.com/documentation/appkit/nssavepanel/ok%28_%3A%29) cannot be triggered programmatically on macOS 10.15 and later. Both [Save](https://developer.apple.com/documentation/appkit/nssavepanel) and [Open](https://developer.apple.com/documentation/appkit/nsopenpanel) run in a separate system process. The [Open selection](https://developer.apple.com/documentation/appkit/nsopenpanel/urls) is exposed through a getter-only property.

To check affirmative choices in a graphical Mac session, run this separately from CI and the application bundle pilot.

```sh
python3 macos/smoke.py --manual-native
```

1. Manual mode skips the two automatic cancellation sheets. Wait for the terminal to print **Manual Save As** and the private folder. The probe has applied Best RMS to the original project.
2. In the Save sheet, press Command + Shift + G, enter that exact folder and press Return. Keep the proposed name `Meridian.json` and save. Cancel if prompted to replace a file.
3. At **Manual Open**, choose `Bench 01.json` from the same folder. This is the original project with its longer detector gap.

The test uses a separate instance of the production `Dialogs` picker. It compares each returned path to the exact fixture path before submitting the expected file to the production worker. A different path or cancellation fails the test. Save As must preserve undo and the 48.625407767 mm gap. Open must clear undo and restore 49.152542373 mm. Both checks compare the project text on disk to the editor.

The probe has four minutes after building. Check `target/macos-manual/probe.txt` for `Native Save As verified` and `Native Open verified`. The temporary projects are deleted on exit. This procedure needs no Accessibility, Automation or Screen Recording permission. It leaves actual app shortcut translation, desktop focus, clipboard, IME and VoiceOver for separate checks.

The automatic probe checks every picker handoff before forwarding it
to a file worker. A typed Enter must match the exact fixture for that
step. Examples include `Bench 01.json`, `Constructed singlet.json`,
`Pinned pair/study.json`, `Long singlet.json` and `Set 2/Lens光学.json`.
A temporary test library inserts the guard at the production dispatch
point and rejects a missing or ambiguous insertion site. The installed
application contains no probe code. Private Linux tests with a synthetic
picker passed two positive flows and rejected twelve unexpected choices,
including an immediate affirmative response in cancellation mode and
alternative spellings of the requested paths. A system-call trace showed
no access to the unexpected fixture. The hosted Mac passed automatic
cancellation and typed paths. The [attended M4 run](../../../docs/mac-m2-session.md#u16--native-file-dialogs)
verified both affirmative selections on macOS 27.3.

## U109 · Investigate a missing window header

The [first private build run](https://github.com/david-hoffman/meridian-optics/actions/runs/50658886732/job/156316995128)
on `f333c25` passed the optical checks for the constructed lens
at revision 3. The 1,024 × 642 image failed the masthead check.
The stock Mac pass succeeded in the same job. The failure log
had neither a count nor the failed image. The cause remains unknown.
See [#250](https://github.com/david-hoffman/meridian-optics/issues/250).

The [stock Mac run at 0a6b1fb](https://github.com/david-hoffman/meridian-optics/actions/runs/50693931075/job/156427276662)
reproduced the failure at step 43. The matching image arrived in frame
61 after a request in frame 59. The passes were 69 and 71, with a
175.154 ms interval. The image was uniform across the whole 1,024 × 642
buffer. There were zero header pixels in the expected color. The window
dimensions, revision 3 and 39.262813488 µm RMS were correct. The first
five captures passed. The evidence does not establish why the readback
was uniform.

The constructed lens is the first captured view after restoring the
wide window. The probe now submits a draw-free egui_glow callback on
the first complete layout with that lens. Require one callback with the
expected screen dimensions, then a later complete frame with the same
design before requesting the screenshot. The callback witnesses a
renderer pass and the screen size supplied by the window. Only the
returned pixels can verify the picture.

For each step, inspect the `U109` lines together with the geometry
in the job output. The native probe follows this sequence.

1. If egui has already marked the layout for discard, request a fresh
   repaint before sending a screenshot command.
2. Give the request a distinct egui user-data token and record its frame
   and pass. Require the reply to carry that very token in the root
   viewport. Reject an unsolicited or duplicate image. Check that
   collection occurs in a later frame. The elapsed time measures the
   interval to consumption in the probe, including scheduling.
3. Count pixels in the first sixteenth of the buffer within three
   levels per RGB channel of (20, 41, 63). Require strictly more than
   five times the physical width in pixels. On failure report the frame
   name, dimensions, threshold, count, first RGBA value and whether
   all pixels are equal.
   A failed pixel check stops the run. It never requests another image.

On Debian 13, five 1,024 × 642 controls with the original command
sequence each counted 37,948 pixels for the constructed lens.
The instrumented probe returned 37,948 of 41,088 pixels at that size
and 234,870 of 262,400 at 1,280 × 820 and 2×. Both runs passed all
12 captures.

For negative controls, modify only a temporary copy of the probe.
Keep all input files synthetic. Issue the screenshot command with a
new `egui::UserData::new(self.step)` while retaining the original token.
The initial response must fail as mismatched even though the step
numbers agree. Restore the command. In the constructed image only,
copy the buffer and paint its first sixteenth black before validation.
Expect a missing masthead with count zero. Then color the first
`5 × width` pixels in that region (20, 41, 63). At 1,024 pixels wide,
5,120 must still fail. All three controls failed as expected on Linux.
The probe does not store a failed buffer or collect other windows.
For a failed automated capture check the [completed frames and
readback log](../../../docs/mac-readback.md#keep-the-first-failure)
in the corresponding `*-failed-smoke` directory. An existing failure
directory is kept intact. Use `--failure-output` with a new directory
for a separate automated smoke.py experiment.

Two further Linux controls disconnected the paint callback from its
receiver and replaced the entire returned image with transparent black.
The former stopped before requesting the constructed image. The latter
reported a uniform buffer and first RGBA [0, 0, 0, 0]. The token,
empty header and threshold controls still failed. With valid inputs,
the 1,024 × 642 Linux image was byte-identical before and after the
paint check, with 37,948 header pixels. Keep monitoring both Mac
builds and preserve the first failure log if it recurs.

### U109 · Read target and buffer contents

After the stock run, use `python3 macos/smoke.py --readback inspect`
to record the GL target, errors and byte classification for all 12
captures. The [private diagnostic and controls](../../../docs/mac-readback.md#reproduce-the-private-readback)
use a temporary reader and write to a separate directory. The
[Foundation debug probe](../../../docs/mac-readback.md#inspect-the-private-foundation-build)
uses the same diagnostic in its own temporary project. Keep
[the issue](https://github.com/david-hoffman/meridian-optics/issues/250)
open until the Mac failure is explained.

### U109 · Which paint preceded the readback?

The [post-merge job](https://github.com/david-hoffman/meridian-optics/actions/runs/50700930812/job/156449381780)
at `28f05f7` failed at **study**, after the constructed lens and
lens-study frames passed. The selected F line showed 512 of 512 hits
and 56.981 µm. The step 68 request started on frame 97 and pass 109.
It returned on frame 99 and pass 111 after 194.265 ms. At 1× the
1,024 × 642 buffer was entirely transparent black. Neither resizing
back to the wide layout nor the constructed view alone explains
both failures. The [same commit on another run](https://github.com/david-hoffman/meridian-optics/actions/runs/50700930812/job/156453055542)
passed all 29 requests. Each study header counted 31,017 pixels.

For the locked [eframe 0.33.3 Glow backend](https://docs.rs/crate/eframe/0.33.3/source/src/native/glow_integration.rs),
the integration handles viewport commands after swapping buffers.
On the following frame it paints the primitives, processes the
pending screenshot with `read_screen_rgba` and then swaps. It returns
the image as a subsequent input event. Recheck that ordering before
updating the backend. [egui_glow](https://docs.rs/crate/egui_glow/0.33.3/source/src/painter.rs)
starts with a zero-filled byte vector and calls `read_pixels`. An
all-zero result alone cannot establish why the data are missing.

The [probe](probe.rs) now places a second kind of callback in the
frame **after** each screenshot request. A discarded egui pass can
be replaced before paint. The final callback records the size supplied
by the renderer. For each `U109 readback` line require the following.

* The callback ran once in a frame between the request and collection.
  Its pass is newer than the request pass.
* Its physical size matches the returned image exactly and agrees with
  the logical viewport and scale to within two pixels.
* The original request token, viewport and pixel checks still pass.
  The callback never reads or paints pixels. There is one screenshot
  per view, without retries.

A missing callback points to the frame sequence or render submission.
A completed callback followed by a transparent image narrows the search
to drawing, the framebuffer or the read itself. A callback cannot
certify GPU completion or visibility to a person.

On Debian 13 under Xvfb, the sequence passed twice at 1,024 × 642
and once at each of 1,280 × 820 and 2,560 × 1,640 physical pixels.
For the compact desktop control, change the requested initial inner
size in a temporary copy to `[1024., 642.]`. Run the Linux control
above. Restore the original source for the two larger runs and set
`WINIT_X11_SCALE_FACTOR=2` for the last one. Use a large enough
virtual display for the full window.

All 48 requests had an intervening paint with the expected size and
a matching response token. At 1,024 × 642, the first study request
went out on frame 102, painted on frame 103 and returned on frame 104.
Its 31,016 header pixels matched the prior Linux build. In both runs
11 of 12 PNGs matched that build byte for byte, including **study**.
Only the two-pixel-wide scrollbar at x = 1010–1011 in **lens-study**
differed, by at most three levels per channel.

For separate fault trials, use the same temporary size and change only
the study step. Each of these six controls stopped on the first request.

1. Skip installing the pending paint observation.
2. Disconnect its size record from the callback.
3. Report the original request frame as the paint frame.
4. Compare a 1,025-pixel paint width against the 1,024-pixel image.
5. Clear every pixel in a copy of the response to transparent black.
6. As above, then set exactly 5,120 pixels in the header to (20, 41, 63).

The last two reached the original pixel check after a valid callback.
Both failed. Keep [#250](https://github.com/david-hoffman/meridian-optics/issues/250)
open and preserve the first failing log if this recurs on the Mac.
