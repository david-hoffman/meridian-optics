# U36 · Keep row 200 in view

The [fixture generator](../tools/long_prescription.py) puts 198 air-to-air
planes in front of the [singlet](../examples/singlet.json). Each has a 5 mm
clear radius and a 0.125 mm gap. They transmit the entire 4 mm beam without
changing direction. Both powered surfaces and the detector move forward by
24.75 mm. The stop remains on the front lens surface at row 199.

## U100 · Check a saved copy without a toolchain

Open a local copy of [Desktop-check.html](../Desktop-check.html) in a
browser with JavaScript enabled. The page includes both references.
Use **Download long.json** and follow the steps in a running workbench.
In the last gap, try zero, cancel the error and paste
`48.93712567890123 mm`. Undo and redo once. Use **Save as by path**
to create a new file. Open both files in the workbench before selecting
them on the page. Neither Python nor Cargo is needed on the test desktop.

The 41,457-byte input comes from the U36 generator. The expected
42,266-byte copy comes from the CLI after the same edit. The page
compares every byte, including whitespace. A mismatch can indicate
a formatting change even if the displayed gap looks correct.
Reselect the files to repeat the comparison. Keep originals for review.
Only use these checks for this fixture.

The [generator](../tools/desktop_check.py) runs the independent
optical comparison below and checks the edited CLI output against the
digest observed on Linux at 1× and 2×. The Mac probes check the same
digest for the copy and compare the Unicode copy with it byte for byte.
Record the OS, build, display scales, input device and any focus or
speech issues separately. These files cannot establish keyboard access,
screen reader behavior or installation on a clean desktop.

## U01 · Test the installed workbench on each desktop

The [second part of the offline page](../Desktop-check.html#visit)
includes the [keyboard singlet](installed-singlet.md#build-it-with-the-keyboard)
as two rows you can copy with their tabs. A new prescription uses
2,048 rays. Its two focus checks are **39.263 and 13.108 µm**. The
128-ray reference at the top of the page uses a different beam.

Use a private test profile, disposable files and an approved local
installation. Record the OS, build, installation method and first
unexpected result. Keep development tools off the test desktop.
The page also supplies the [million-ray input](foreground.md) and
a report outline. Leave anything you could not observe untested.

* Report installation, keyboard, clipboard, composition at different
  scales, themes, dense trace response and focus in [#5](https://github.com/david-hoffman/meridian-optics/issues/5).
* Record actual dialog choices in [#29](https://github.com/david-hoffman/meridian-optics/issues/29).
  The [Mac manual probe](../prototypes/workbench/macos/README.md#optional-manual-acceptance)
  runs separately on a development Mac. Typed paths and automated
  cancellations do not exercise an affirmative choice in a native sheet.
* Report what a listener could follow with Orca or VoiceOver in
  [#40](https://github.com/david-hoffman/meridian-optics/issues/40).
  Use [#254](https://github.com/david-hoffman/meridian-optics/issues/254)
  for designer feedback on focus, previous plots and recovery.

A [named recovery file](storage.md#saving-a-design) contains the valid
lens only. The [interrupted session](recovery.md) is a separate check
that can recover a rejected draft. Keep all real project names, paths,
files and journals out of public reports.

## Reproduce the optical check

Run from the checkout root with Python 3 and a built CLI. Omitting `--cli`
uses Cargo with the locked dependencies cached for offline use. The generator
writes only to a new path. The optical check needs no display.

```sh
cargo build --locked -p meridian-cli
python3 tools/long_prescription.py --write long.json
python3 tools/long_prescription.py --cli target/debug/meridian
python3 -m unittest discover -s tools -p test_long_prescription.py
```

| Detector gap in mm | Centroid RMS radius in µm |
| ---: | ---: |
| 49.152542372881356 | 2.463196593809 |
| 48.93712567890123 | 3.768847229154 |
| 49.069174375741 (minimum) | 0.821258927550 |

The reference solves scalar Snell refraction at 70 decimal digits in one
meridian. It samples 16 equal-area annuli at the midpoints in squared
radius. Eight azimuths per ring give a zero centroid. For signed
rear-vertex intercepts `c` and exit slopes `s`, the mean squared miss at
gap `g` is the mean of `(c + s g)²`. Its minimum is at `−Σ(c s)/Σ(s²)`.
Both cases check all 128 launches, detector points and 25,600 ordered
interactions. The two 0.01 mm⁻¹ powers separated by 5 mm of index 1.5
give an effective focal length of 3000/59 mm and back focus of 2900/59 mm.

The height solve stops below 10⁻⁶⁴ mm residual. Binary64 comparisons use
absolute tolerances of 10⁻¹⁵ m for coordinates, allowing accumulated spacer
roundoff, and 10⁻¹⁴ m for fitted gaps and derived focal lengths, allowing
division and summation error. The 10⁻¹⁷ m RMS guard covers cancellation
when projecting millimetre-scale rays into micrometre spots. Air-plane
directions and transverse coordinates must match exactly. Each powered
hit and final exit uses the same coordinate budget and a 10⁻¹⁴ absolute
tolerance on each direction cosine after refraction and normalization.
An independent 110-digit vector calculation using sphere intersections
and the tangential refraction condition reproduced both spot values and
the fitted minimum. The worst observed coordinate difference over the
51,200 path records was 2.12 × 10⁻¹⁷ m.

## Exercise the native workbench

1. Open `long.json` at 1280 × 820. Click the first radius. Press End, then
   Right. Resize to 640 × 580. Check that the selected rear gap remains
   visible. Copy it to confirm all digits. Up and Down should reach the
   5 mm front gap and return.
2. Press Enter, type `0` and press Enter again. Expect a positive-length
   error on row 200 and the original RMS. Escape restores the value.
3. Paste `48.93712567890123 mm` and press Enter. Undo and redo should
   alternate between 2.463 and 3.769 µm. Save As `edited.json`. Reopen the
   original, then the copy. Check the last gap and its keyboard focus.
4. Run `python3 tools/long_prescription.py --saved edited.json` to compare
   the copy with the expected edit and the CLI's canonical bytes.

In private Linux Xvfb sessions the original release lost cell focus after
the resize and showed the first rows. A debug build with the fix kept the
selected cell visible at 1× and 2× through the resize, return to wide mode,
height reduction to 570 and shrink to 510 × 570. Clipboard reads, exact
Save As bytes and direct AT-SPI queries for focus, bounds, errors and RMS
passed at both scales. The AT-SPI GetItems cache warning persisted.
Physical monitors, speech and macOS remain separate checks.

The [510 × 570 frame](screenshots/row-200.png) shows row 200 with the
entire edited gap directly beneath the selected cell. The UI preserves
an intentional scroll away from the selected row when a footer appears
or the pane changes. A partially visible row at the edge of a scroll area
can show a fragment of its label.

## U147 · Where the rows start and stop

Open the [public 200-row file](#u100--check-a-saved-copy-without-a-toolchain)
at 1280 × 820 and 1× in the light theme. Select the first radius.
Press **End** and **Right**. Row 200 shows the last gap. The visible
strip above row 195 belongs to row 194. Scroll up to see its full name.

1. Start dragging the number **196**. Move to the visible strip
   just below **Surface**. The preview should say **Move row 196
   before row 194**. Keep the button down.
2. Move two pixels up into the column heading. The preview should
   change to **Drag row 196 onto another row**. Release. Check
   **Revision 1**, **Saved** and the original detector gap.
3. Click the **Gap** heading near its lower edge. The readout should
   still show the detector gap. Click just inside the partial row
   instead. Copy the value and check **0.125**. Press **End** and
   copy again to read **49.152542372881356**.
4. Save a copy by path. Compare the complete model with the original,
   including the order of air193 through air197. Formatting can change
   when saving the generated file for the first time.

[Dropping on the heading before the fix](screenshots/row-header-before.png)
offered a move and wrote air196 ahead of air194. [After the fix](screenshots/row-header-after.png)
the same drop leaves the order intact. The X11 pilot repeats the test
with a real release at y = 208 after the preview at y = 210.
Press **Home** to test the lower edge. Drag row 2 over the visible
part of row 7 at y = 463, then release at y = 465. The preview
should clear and row 2 should stay in place. A click just inside
the grid still selects row 7.

The grid clips each row to the viewport for drawing, cell bounds
and the release position. Tight clipping alone allowed a click on
the heading to reach the nearest visible cell. The heading and the
space below the rows now take direct pointer hits without adding Tab
stops. In-process tests cover both edges, including valid clicks and
drops one point inside. This rule is local to the prescription.

```sh
cd prototypes/workbench
cargo test --locked partial_row
cargo build --release --locked
AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --blank-only --binary target/release/meridian-workbench
```

See the [installed Wayland check](debian-pilot.md#u147--reopen-the-200-row-project)
for a separate test of the painted heading, full-precision clipboard
and project history.

## Compact windows

At 770 × 600, both singlet rows now fit with the detector controls in
view. In a short window the detector legend moves beside its heading,
and the table gives the active row priority when an editor needs space.
The prescription still scrolls for longer systems. Returning to **Lens**
from **Plots** reveals the selected cell and restores keyboard navigation.

![Both singlet rows and detector controls in dark mode at 770 × 600](screenshots/compact-lens.png)

To reproduce the keyboard check, apply **Best RMS** and select the rear
gap. Copy its full precision. Resize to 770 × 600, switch to **Plots**
and back to **Lens**. Without clicking a cell, press Left and copy the
rear radius (−50 mm). Press Up and copy the front radius (+50 mm).
Press Down, Right and Enter. Replace the gap with 7, then cancel with
Escape. Copy the gap again. It must exactly match the first copy.

The [Linux walkthrough](../prototypes/workbench/smoke-x11.py) samples
two 32 × 18 pixel regions inside the radius cells of the same dark
frame. The contrast check detects missing text without requiring an
exact screenshot hash. At scale 1 on a private X11 display, the rear
region's normalized standard deviation was zero before this change
and 0.210 afterwards. Both regions must exceed 0.08. The copy check
also failed in a separate control with only focus restoration disabled.
This pixel test assumes the specified size, theme and display scale.

### Rapid selection

Click **Insert** and then a radius. Copy should return the radius without
starting a draft, even if the clicks came less than 300 ms apart. Two
quick clicks on the same value still edit it. The workbench checks the
cell and prescription revision in addition to the configured double-click
interval. Test this with `cargo test --locked click` from
`prototypes/workbench`. The tests include adjacent cells, an intervening
toolbar action, an intentionally shortened interval and keyboard entry.

## U53 integrated window check

The [app-local probe](../prototypes/workbench/macos/README.md#u53-long-prescription)
uses this same fixture and two independent gap references. After opening
the long lens it clicks the **air002** name, sends End and Right
and resizes to 770 × 600. It requires the whole selected cell to be
visible. It enters a zero gap, confirms a row 200 error, presses Escape
and applies the edit above. Each undo and redo must preserve the
expected revision, detector gap and RMS for all 128 transmitted rays.

![Row 200 and the edited gap after redo in a compact Linux control](screenshots/row-200-compact.png)

The screenshot shows the ninth frame of the Linux control. Both the
exact value below the table and the rounded status at bottom right
remain visible. The harness checks the original file byte for byte,
the corrected copy against the expected model, and undo history after
Save As. Initial 1280 × 820 runs at scales 1, 1.25 and 2 and 1024 × 642
runs at scales 1 and 2 passed on Linux.

![Hosted Apple Silicon window after redo, with the full detector gap below row 200](screenshots/row-200-macos.png)

The [Apple Silicon run](https://github.com/david-hoffman/meridian-optics/actions/runs/49768918517/job/153322365265)
at `e988ffc` passed all nine frames and Save As. The ninth frame
shows 128 of 128 rays and 3.769 µm RMS at 770 × 600 and 1×.
Before the edit the probe measured 2.463196593810 µm. Redo restored
3.768847229153 µm. Both agree with the independent calculation within
10⁻¹¹ µm. This version started from a Plane cell. The later
[U93 test](../prototypes/workbench/macos/README.md#u93--appkit-history-shortcuts)
starts from **air002** and checks translation of Undo and Redo from
the Mac window’s content view. Physical keyboard input and mixed-density
monitor tests remain open.

## U54 and U56 · Editing by surface name

Click a surface name to move to that row in the current column. Click
**air002** in the long example with the Radius column active. End, then
Right should focus the detector gap on **rear**. Copy should return
`49.152542372881356`. With a draft open, clicking a different row or
value keeps the original draft active until you commit or cancel.

For the short singlet, try these checks on a disposable copy.

1. Click the front radius, then click the rear **name** and start typing
   `-29` immediately. Press Enter. The front must stay at 50 mm and the
   rear must become −29 mm. Undo should restore −50 mm, then Redo should
   return to −29 mm. Repeat with a click on the rear **radius**.
2. Start again. Double-click the front radius, type `51.125` and press
   Enter. Repeat using **Edit**. Copy the committed value, save a new
   file and verify that only the intended radius changed.
3. Enter a zero radius and try to apply it. Click the other surface.
   Check that typing still goes to the original draft. Escape discards
   that draft and refocuses the corresponding cell.

### Rapid input

Before U54 a surface name selected the row but left the keyboard
without a focused cell. Double-clicking a value and pressing **Edit**
could also open a draft without accepting text. The grid now transfers
focus after the new control has processed the click. An accessibility
activation of a surface interrupts any double-click sequence.

A separate ordering defect could place a sign on the wrong surface or
lose the sign entirely. For example, one failed test put +29 on the
front when the intended edit was −29 on the rear. The grid now handles
input before a primary button release using the existing focus. It waits
for the actual click target before consuming the following keys. With
multiple releases in one input pass, egui reports only one click target.
The grid declines to apply the ambiguous text. Check the cell before
continuing if the application stalled during rapid clicking.

Run the deterministic packet tests from `prototypes/workbench`.

```sh
cargo test --locked --offline -- prescription::tests
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --blank-only
```

The Linux X11 run checks native name clicks, focused AT-SPI cells and
clipboard values on rows 2 and 200. Independent X11 trials repeated
the navigation at 1280 × 820, 770 × 600 and 510 × 570. Additional runs
sent events without a delay or queued them while only the disposable
application was paused. Saved prescriptions matched all expected fields
after edits, undo and redo. The Rust tests determine which events share
a single input pass. The desktop trials only observe the result.

## U61 · Rapid entry across cells

Select the front radius of the example singlet. Type **55**, press
**Tab**, type **6** and press **Enter**. The radius should be 55 mm
and the front gap should be 6 mm. One Undo restores only the 5 mm gap.
The next Undo restores the 50 mm radius. Redo each step and save a
copy. The other surface and all remaining prescription fields stay
unchanged.

![The front radius is 55 mm and the selected gap is 6 mm](screenshots/rapid-pair.png)

Before this fix the workbench could join the digits as 556 mm and
leave the gap at 5 mm. The error reached saved files and the trace.
It affected eight of the sixteen ways to divide these five keystrokes
between redraws. If you entered values rapidly in an earlier build,
check each saved value against the original design.

The grid now passes each group of input through the native text editor
up to the next Tab, Enter or Escape. It finishes that edit before
processing the next group. Undo and Redo follow the same order. Escape
cancels the draft. An invalid entry such as a zero radius keeps its
text and diagnostic, even if followed immediately by Tab and another
number. The grid ignores the rest of that group on failure or when Tab
would take it out of the grid. Complete the edit and repeat any file
or beam shortcut pressed in the same redraw as typing. No input waits
to be replayed into another document.

From `prototypes/workbench` after the ordinary Linux debug build, run

```sh
cargo test --locked --offline -- prescription::tests
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --rapid-only
```

The X11 test queues input while its private child is paused, then
resumes it. It checks the complete document after each edit sequence,
Undo, Redo and cancellation. The Rust tests control individual frame
boundaries. Independent Linux trials also covered metres, micrometres,
rectangular paste, Shift+Tab and the unpaused window.

### U63 · Know which values are saved

After saving the 55 mm and 6 mm pair, start editing the radius again.
As soon as **Unsaved** appears, the **Project saved** confirmation
disappears. Enter zero and try Tab. The invalid draft stays editable.
The plots still represent the last valid prescription. Escape cancels
the draft and restores the saved status. File errors, recovery warnings
and external change alerts remain visible when you start editing.

![Unsaved radius draft with the zero still in the editor](screenshots/rapid-invalid.png)

## U66 and U67 · Keep a draft while changing focus

Start a radius edit and enter **51**. Select the draft, type **57**
and immediately click **Open**. If a confirmation appears, choose
**Keep editing**. The radius draft should read 57. Press Enter in the
field and save a copy. Earlier builds could silently keep 51. Deleting
the final 5 in 515 immediately before New could similarly leave 515.

The grid processes the edit first when both actions reach one redraw.
Finish the edit and repeat the toolbar command if it did not open.
A command that starts first keeps its own activation keys. Switching
focus through accessibility controls follows the same rule. The grid
does not queue text for a future dialog.

Try entering zero instead and press Enter. With the error still visible,
open **File** and press Escape. The menu closes. The zero, error and
**Unsaved** remain. Pressing Escape while inspecting a ray also leaves
the draft alone. Return to the field to cancel or correct it. Pressing
Enter while the plot has focus cannot submit a value in the background.

The [rapid entry check](#u61--rapid-entry-across-cells) verifies the
saved lens after Backspace followed by New, and again after dismissing
File with a rejected zero. The Rust tests control the order of text,
clipboard, history, pointer and accessibility events in a single redraw.
Independent Linux desktop trials compared the full saved prescription
and undo history. See also [composing a value](ime.md#u68--compose-a-prescription-value).

## U71 and U73 · Undo before saving

If you entered a design in an earlier build, check its saved values
before using the results. Two quick Undo commands could reverse just
one edit. Save immediately after Undo could write the previous
prescription. A paste following an accessibility action on a row
name could reach the row you were leaving.

Open a disposable copy of the singlet. Set the front radius to
**55 mm** and the front gap to **6 mm**, then save. With the gap
selected, press Copy, Undo and Save in quick succession. The clipboard
should contain `6`. Reopen the saved copy to verify a **55 mm** radius
and **5 mm** gap. To check the history without reopening, press Redo.
Two Undo commands should now give **50 mm** and **5 mm**. Two Redo
commands restore **55 mm** and **6 mm**.

The editor takes each leading Undo, Redo, navigation and Copy command
in order. A command reads the selection and prescription at that
point. A draft retains its text history. Save starts a file operation
and temporarily disables editing. Wait for **Project saved** before
continuing. If a row is removed or moved, choose the intended cell
again before typing or pasting.

### Select a cell through accessibility

On the original singlet, select the front gap and activate the
**rear** surface name. Paste `45` and press Enter. Only the detector
gap should become 45 mm. Undo should restore its full value. Then
focus the rear radius directly, paste `-57` and press Enter. Check
that the front radius stays at 50 mm.

![Rear gap set to 45 mm through AT-SPI with the front gap still at 5 mm](screenshots/accessible-gap.png)

Activating a surface name preserves the selected column. Merely
focusing the name leaves the grid selection alone. The grid waits for
the intended control to accept the action before giving it the next
keystrokes. An ambiguous transfer or a missing target cannot claim a
paste. Finish any existing draft before moving to another cell.
If a new edit and Save As arrive together, finish the edit and repeat
Save As.

On Linux use the [X11 prerequisites](../prototypes/workbench/README.md)
and run these commands from `prototypes/workbench` after building.

```sh
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --rapid-only
cargo test --locked --offline history_packets
cargo test --locked --offline accessible_
```

The X11 test pauses only its own disposable process to queue history
commands, checks the clipboard and compares saved files. The separate
AT-SPI test activates the rear name and requests cell focus through
the accessibility service. It compares each saved prescription and
the result after Undo and Save. The service and keyboard may deliver
input on separate frames. The Rust tests also force a single redraw
and check all four ways of grouping focus, paste and Enter. Neither
check evaluates the intelligibility of screen reader speech.

## U74 · Undo when a row disappears

In a named copy of the singlet, change the front radius to **55 mm**.
Insert a plane and select that new row. Two quick Undo commands and
Save should remove the plane and restore the original **50 mm** radius
on disk. A single Undo before Save should keep the **55 mm** radius.
Copy or paste addressed to a removed cell cannot reach its neighbour.

After a focus change, the grid confirms that it reached Save and
identifies the design revision before the file worker starts. If the
target is ambiguous or a new dialog is required, look for **Project
not saved**. Check which cell is selected, finish any pending edit
and repeat Save. A concurrent trace error stays visible alongside
the warning.

## U76 · Edit after a row command

Choose a radius, then **+ Insert**. The blue outline moves to the
new plane. **Copy** now reads `Plane` immediately. **Enter** edits
the new radius. To use the keyboard alone, press **Shift+Tab** until
**+ Insert** has focus, activate it with **Space**, then press **Enter**.
An earlier build could insert another plane with that last key.

After **Move up**, **Move down**, **Set stop** or **Delete**, check
the selected surface before editing. Keyboard focus follows the
resulting cell in the same column. An unsuccessful command leaves
the original selection intact.

## U78 · Resume editing after Save

Select the rear radius in the example. Open **Save As** by keyboard,
then press **Esc**. Immediately copy the cell. The clipboard should
contain `-50`. Repeat using **Tab** to reach **Cancel** and press
**Space**. Try a new destination and activate **Save** by keyboard.
**Enter** in the grid now edits the rear radius again.

A keyboard **Save** on a named project also returns to its originating
cell. A new pointer target, another dialog, a replacement lens or a
pending edit takes precedence. Check the save status separately.
Cell focus alone does not confirm that the file was written.

## U101 · Read the selected radius in both themes

Open the U100 example. In the radius column press **End** to reach
the rear surface. Copy the value. It should be `-50`. Change to dark
mode and back with **Ctrl+Alt+D** on Linux, checking the selection
each time. Press **Enter**, **0**, **Enter**. The editor retains
the invalid zero. The cell above still shows the committed value
with a red outline. Check both themes again. **Escape** restores
focus to the radius. **Up** reaches the stop on the front surface.

In the light theme, the blue text over the selected row and cell
measured 4.442:1. The error fill lowered it to 4.358:1. A darker
blue for the number preserves the existing focus outline. The STOP
label now uses a darker teal in light mode. The row number and dark
palette are unchanged.

| Selected value | Light | Dark |
| --- | ---: | ---: |
| Valid radius | 5.879:1 | 4.946:1 |
| Invalid draft, committed radius visible | 5.768:1 | 5.055:1 |

These measurements use the brightest or darkest glyph interior and
the most common background pixel, with the [U52 relative luminance
calculation](path-entry.md#u52-error-and-selection-contrast).
Antialiased edges have intermediate colors. On Debian 13, Xvfb
at 1× and 2× gave the same ratios. AT-SPI followed the radius,
the draft and the stop row. At each scale the two light captures
before editing were identical.

Run `AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --blank-only`
from the [workbench](../prototypes/workbench/README.md) after a
locked build. The Linux check uses ImageMagick on 1280 × 820
screenshots at scale 1. It checks the blue or red outline separately,
then looks inside it for a 4.5:1 peak ratio and at least 12 pixels
at 3:1. Opening the editor moves row 200 up by 52 pixels in this
fixture. Recheck the frames and cell bounds after layout changes.
These measurements cover one value on a virtual display. Physical
scaling, other text roles and speech still need separate checks.
