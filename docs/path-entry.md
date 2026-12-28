# Confirm a project path

Use **File → Open by path** or **Save as by path**. The shortcuts
are Ctrl + Alt + O and Ctrl + Alt + S. On macOS use Command and Option.
A folder and filename such as `Lenses/Étalon.json` are relative to the
working directory. Use a full path if you are unsure which directory
the launcher uses. No shell expands a tilde or variable.

1. Enter a name. If an input method offers candidates, confirm one or
   dismiss it. A candidate remains separate from the confirmed text.
2. Check the complete name. Press Enter in the field or Tab to the action
   and press Space. Cancel or Escape dismisses the dialog. An input method
   may consume the first Escape to cancel composition.
3. A rejected paste leaves your previous text in place. Edit the field
   to clear the warning. Undo stays within this instance of the dialog.

![A selected Unicode name in Save As after a Pinyin commit](screenshots/path-entry.png)

The image shows the filename before adding `.json`. Rendering Chinese
characters needs an installed [system font](ime.md). The typed field
accepts at most 4,096 UTF-8 bytes. Blank names, control characters,
line and paragraph separators and bidirectional formatting controls
are rejected. Ordinary spaces and Unicode letters are preserved. An
operating system can reject a shorter name. The native chooser is
separate. The existing [file safeguards](storage.md) still apply after
either route selects a path.

## U128 · Return to an unfinished edit

If Open asks about unsaved changes, **Keep editing** returns to the
current draft. **Discard and continue** lets you choose a file. The
old lens and draft stay in place until the new project opens. If you
cancel or Open fails, continue typing in the original field. Use
Select All and Copy to inspect the text, or Escape to abandon the draft.

The [X11 keyboard check](../prototypes/workbench/smoke-x11.py) starts at
minimum RMS and pastes `−8.125 mm` and `42.8e+ µm` into the rear radius
and gap. The incomplete exponent rejects both cells. Cancel Open by
path, try a missing file, then try the version 1.1 crown study through
the single-lens editor. Each time the focused entry must still identify
the gap error, Copy must return both fields with their tab, and the
recovery file must be unchanged. Reopening the original singlet clears
the draft, returns RMS from 13.108 to 39.263 µm and leaves the source
bytes intact. Run with AT-SPI and `--rapid-only`.

## U121 · Which project will Save update?

If you have two files named `Lens.json`, choose **File → Show project
path**. The shortcut is **Ctrl+Alt+P** on Linux or **Command+Option+P**
on Mac. Finish or cancel a cell edit first. Press Escape to return to
the selected cell after using the shortcut.

1. Save a new copy as `Alpha/Lens.json`. Check the path.
2. Save another copy as `Beta/Lens.json`. Use Save As once more with
   the occupied `Alpha/Lens.json`. Meridian refuses the overwrite.
3. Check the path again. It should still end in `Beta/Lens.json`.

The dialog shows the full path recorded by the last successful Open
or Save As. Folder links have already been resolved. The dialog does
not check whether another program has since moved or replaced the file.
The [save safeguards](storage.md) still apply. An unnamed project
prompts you to use Save As. If a native name cannot be represented
exactly in the one-line format above, the dialog explains the limitation.

Opening the dialog leaves the clipboard and the last file report alone.
The path is visible to screen readers while the dialog is open. Use
synthetic names when recording or sharing your screen.

The Linux [path test](#u50-verification) checks two equally named files
in different folders, the clipboard and the failed Save As. With AT-SPI
it also checks the focused Close button’s description and the removal
of the path on Escape. A pointer trial at 510 × 570 and 1,280 × 820
also checked the File menu after a missing-folder error and a cancel.
See the [Orca replay](screen-reader.md#u121--identify-the-destination-after-a-failed-save-as).
The [Mac probe](../prototypes/workbench/macos/README.md#u122--distinguish-two-project-folders)
uses two copies of `Lens光学.json` and checks the accessible path
before returning to the detector gap on row 200.

## U50 verification

An Open dialog could restore the contents of a cancelled Save As through
Undo, and the reverse could create a new file. Preedit could enter an
unconfirmed name. A single-line text box could also replace a pasted
newline with a space. The shared [path editor](../prototypes/workbench/src/path_entry.rs)
now owns a fresh text history and checks input before the single-line
widget processes it. Edits, paste and candidate changes block submission
for the frame, including repeated layout passes. A simultaneous Cancel
wins over Enter. Folder replacements use a Unicode character offset
for the insertion point and start a fresh history.

From [the workbench](../prototypes/workbench/README.md), after the debug
build, run the first three commands. The last command adds the
[Pinyin test dependencies](beam.md).

```sh
cargo test --locked --offline -- dialogs::tests path_entry::tests
python3 smoke-x11.py --paths-only
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --paths-only
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --paths-only --ime
```

The Linux walkthrough alternates Open and Save As, waits for an undo
checkpoint, tries to recover a discarded name and rejects multiline
paste. It checks that modified Space cannot submit and plain Space
saves the corrected project. With XIM it also cancels one Pinyin
candidate, commits 光学 and verifies the file `Étalon光学.json` against
the original example. These runs exercise the X11 input path.
The [Mac file check](mac-m2-session.md#u16--native-file-dialogs) verified
both native selections separately. Physical macOS input methods and
VoiceOver still require separate tests.

## U52 error and selection contrast

If an [export](imaging-study.md#export-a-comparison) points to an
existing destination, the dialog keeps the path and shows an error.
Select the text, type a different folder name and press Enter. The
existing folder stays untouched. An operating system appearance
change leaves the selected workbench theme in place.

| Rendered view | Error on dialog | Text on selection |
| --- | ---: | ---: |
| [Light](screenshots/collision-light.png) | 6.35:1 | 5.60:1 |
| [Dark](screenshots/collision-dark.png) | 8.64:1 | 5.89:1 |

The earlier light and dark error colors had nominal ratios of 3.77:1
and 4.31:1. The light selection was 3.97:1. The regression checks
[WCAG 2.2 relative luminance](https://www.w3.org/TR/WCAG22/#dfn-relative-luminance)
for opaque sRGB colors on the actual panel, dialog and selection fills.
It uses the [4.5:1 body text threshold](https://www.w3.org/TR/WCAG22/#contrast-minimum).
Run this command from the workbench directory.

```sh
cargo test --locked dialog_errors_and_selected_text
```

The table shows the strongest glyph pixels on a 1280 × 820 Linux X11
display at 1×. The independent check required at least five columns of
glyph pixels spanning 40 or more pixels above the threshold in each
text strip. AT-SPI confirmed the focused path and error wording.
The Unicode path copied back exactly and the existing directory and
its contents were unchanged. These checks cover these text roles and
backgrounds only.

## U57 and U58 · Pinyin on Wayland

The workbench displays the current input method text beside the field
label. In this example **lens** is confirmed and **guang xue** is still
being composed. The first candidate is **光学**. Number 1 accepts the
candidate. A separate Return saves the completed path.

![The workbench keeps guang xue above the confirmed path and candidate list](screenshots/path-wayland.png)

The earlier hint appeared beneath the field. The candidate list covered
it and recentering the dialog moved the input rectangle by 12 logical
pixels. One busy 2× trial showed only `ni ha` even after the engine sent
`ni hao`. The [path widget](../prototypes/workbench/src/path_entry.rs)
now uses the space to the right of the existing label. Long candidates
can be truncated there. The accessibility tree keeps their full text.
The operating system still controls the popup, which can temporarily
cover instructions below the field.

### Reproduce the check

Build [the workbench](../prototypes/workbench/README.md) on Linux. The
optional [Wayland test](../prototypes/workbench/smoke-wayland.py) uses
Sway, wtype, grim, wl-clipboard, D-Bus, gdbus, PyGObject and the AT-SPI
service and typelib. Install Fcitx 5 with its classic UI, keyboard,
Pinyin, Wayland and D-Bus modules, a system Noto CJK font and Mesa
software rendering. Use a regular user account. From
`prototypes/workbench` run the two scales in sequence.

```sh
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-wayland.py --scale 1
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-wayland.py --scale 2
```

The test starts a headless compositor without XWayland, a private bus,
clipboard, virtual seat and fresh input method profile. Each run prints
a private directory for its screenshots and protocol logs. The parser
expects the libwayland debug format with `#` before object IDs. Inspect
`nihao.png`, `guangxue.png` and the corresponding `after-` images to
check the actual glyphs and placement. The same run first exercises
[the front radius](ime.md#u68--compose-a-prescription-value).
Inspect `radius-nihao.png`, `radius-guangxue.png` and `radius-invalid.png`.
After moving the path caret to the end, the driver waits for Fcitx
to receive the cursor update. Under load a new preedit could otherwise
carry the previous input serial and never reach the application.

On Debian 13, Sway 1.10.1 and Fcitx 5.1.12 the workbench used
`text-input-v3` and the engine used `input-method-v2`. At 1280 × 820
and 2560 × 1640 physical pixels, the client reported the same rectangle
(x 414, y 400, width 452, height 16) in logical pixels. The test waits
for the first composition update before typing the remaining letters.
Each candidate must have a live popup with an attached buffer, the
exact reported composition and an accessible, focused path entry.
Disabling the popup or omitting Escape failed independent negative tests.

Escape after `nihao` left `lens`. Selecting 光学 and appending `.json`
returned `lens光学.json` through the private clipboard. The test checks
for premature writes, then requires a saved model equal to the original
singlet, revision 1 and 39.263 µm RMS. The X11 path test also passed
with Pinyin.

## U89 · Change displays while composing

In Save As, move the workspace between displays while the first
candidate is still highlighted. The letters beside **Project path**
and the candidate window should follow the active field. Press Escape
to discard **ni hao**. The path should still read **lens**. Start
**guang xue**, move back and select the first candidate. The name is
now **lens光学**. Append **.json** and press Return to save.

With the U58 dependencies above, run these commands in sequence.

```sh
python3 -B test_wayland_move.py
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-wayland.py --scale 1 --move
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-wayland.py --scale 2 --move
```

The first run moves from 1× to 2× and back. The second reverses
the order. Each output spans 1280 × 820 logical pixels. Inspect
`nihao-moved.png` and `guangxue-moved.png` alongside the images before
each move. The harness checks the focused field and composition text
through accessibility. It also checks the Wayland logs of the workbench
and Fcitx separately. Both surfaces must leave the old display, enter
the new one, receive its scale and submit a fresh software buffer.
The test rejects a replacement popup or a stale frame. It expects
Sway's headless output names, fractional scale events in units of 1/120
and shared-memory buffers from the software renderer.

On Debian 13 with Sway 1.10.1 and Fcitx 5.1.12 the **guang xue**
popup submitted a 328 × 33 pixel buffer at 1× and 656 × 66 at 2×.
The input rectangle stayed at (414, 400, 452, 16) in logical pixels.
The saved JSON matched the starting singlet in both directions.

The virtual seats exercise Linux input protocols. Physical keyboards,
real mixed-density monitors, other engines and macOS input methods
still need separate checks.

## U97 · Hover after a display change

The U89 trial starts with a double-click on the front **Radius**.
Inspect `saved.png` in the temporary directory printed by each
`--move` run. The script captures the screen and leaves the
tooltip check to the reader. Sway placed the pointer over
**Detector spot**, yet the [old tooltip](screenshots/scale-hover-before.png)
still covered the rear radius and gap. The [same view after the
fix](screenshots/scale-hover-after.png) shows both values again.
The selected front radius stays at 50 mm.

When a display changes scale, the workbench clears an idle hover
until it receives a fresh pointer position. It preserves a held
button and incoming motion, button, departure and touch events.
Keyboard focus and composition stay with the current field.

For a manual check, wait two seconds after saving. Double-click
at the new pointer location without moving it. No grid editor should
open. Move back and double-click the front radius to edit it.
The extra clicks are separate from the U89 commands. Both orders of
the virtual displays passed on Sway. Physical monitors and pointing
devices remain part of U01.

## U59 Copy and Cut

A click in the **Prescription** heading could leave a text cursor
behind. After moving to **Save As** by keyboard, Copy could then put
“Prescription” on the clipboard even when the filename was selected.
The field, accessibility tree and saved file held the intended path.

The workbench now clears pending label copies when a text field gains
focus, reports an edit or a selection, or a widget requests a copy.
Clearing only the visible label selection would leave the pending
write until the end of the frame. Later clicks and drags still select
labels. If an unedited grid cell keeps focus during a drag, Copy can
still return the cell. Click the label first to move focus.

From the workbench directory, run the focused test and the two X11
checks after the [ordinary debug build](../prototypes/workbench/README.md).

```sh
cargo test --offline --locked a_focused_editor_owns_copy_and_cut
python3 smoke-x11.py --paths-only
python3 smoke-x11.py --beam-only
```

The first checks the clipboard commands for Save As, beam diameter and
a radius draft, including F2 and Copy in one frame. The native checks
first copy the heading and then copy, cut and paste each selected
value. A sentinel replaces the clipboard before each Copy or Cut, so
old text cannot satisfy the test. The path includes a Greek letter.
These checks cover Linux X11. Physical Mac shortcuts still need a trial.

## U64 · Read the whole accessibility tree

On Linux a dialog can disappear between counting its accessible children
and reading one of them. This occurred at 2× on Sway after saving
`lens光学.json`. The isolated AT-SPI reader discards the whole traversal
when a node disappears. It waits 80 ms before starting a fresh reader,
up to three attempts in total. A third interruption fails the check.

A complete traversal must satisfy every required label, absent label
and focus assertion on its first reading. Unexpected reader failures
and timeouts still fail the test. From `prototypes/workbench` run
`python3 -B test_accessibility_snapshot.py -v` for the portable Linux
controls, then repeat the native checks at both scales.

## U136 · An object disappears during a redraw

In the [dense X11 workflow](dense-plots.md), Undo moves from the
minimum RMS setting back to 39.263 µm. One Debian 13 release run
failed while reading the role of an object whose name had just been
read. A repeat passed without changes. The first reader exited 1
before the expected optical label could be checked.

To reproduce the interruption separately, open **Open project** by
path. In a disposable AT-SPI reader, after reading the name
**Project path** and before asking for its role, send Escape to the
private workbench window. In the local test a 220 ms delay let the
dialog close. The role request returned a GLib error identifying the
removed object. The original reader stopped with status 1 again.

The [reader](../prototypes/workbench/smoke-x11.py) now discards all
labels and focus observations from the interrupted traversal. It
recognizes the observed `atspi_error` domain with code 1 only when
the message is the current numeric AccessKit node path or
`Unknown object '<path>'` for that same path. The separate missing
cache warning does not match. The [U64 retry limit](#u64--read-the-whole-accessibility-tree)
is unchanged. A different path, unrelated error, timeout, wrong
focus or failed label assertion still fails the check.

The interrupted reader exited 75 with no JSON output. One fresh
worker then found 39.263 µm RMS and neither the dialog nor its entry.
The [portable tests](../prototypes/workbench/test_accessibility_snapshot.py)
exercise both message forms and discard focus recorded before a
later node disappears. These checks cover the test reader. They do
not establish screen-reader intelligibility.

## U92 · Native GTK dialogs

Open the example singlet and press **Ctrl + Shift + F** for best focus.
Cancel **Save As**. Undo should return to the original gap and Redo
should restore best focus. Save a new file called `Optique été 1.json`.
Cancel **Open** and check Undo and Redo again. Open a fresh copy of
`examples/singlet.json`, then reopen the file you just saved.

| Opened project | Gap from rear vertex in mm | Displayed RMS radius |
| --- | ---: | ---: |
| Unmodified singlet | 49.152542372881356 | 39.263 µm |
| Optique été 1.json | 48.62540776710226 | 13.108 µm |

### Repeat on Debian 13

Install the [X11 and AT-SPI test dependencies](../prototypes/workbench/README.md#reproduce-the-checks)
and the Debian packages `xdg-desktop-portal` and `xdg-desktop-portal-gtk`.
From `prototypes/workbench`, with the locked dependencies available, run

```sh
cargo build --offline --locked --release
AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --gtk-portal-only \
    --binary target/release/meridian-workbench
```

For privately unpacked packages, append `--portal-root DIR`. That
directory must contain the packages’ `usr/libexec` and
`usr/share/xdg-desktop-portal/portals` trees. Their runtime libraries,
the D-Bus utilities and the accessibility service must be available.
The check uses one Xvfb display with its own clipboard, a fresh home
and a private D-Bus session. It verifies the owners of the permission
store, GTK backend and portal, then checks the GTK window and focus
before confirming or cancelling each choice. A missing backend fails
this test. The ordinary X11 workflow still uses typed paths.

The script reports a directory containing seven PNGs. Use the chooser
images to inspect the selected names and `gtk-reopened.png` to see
the focused result. The check reads both file names, save states and
RMS values through AT-SPI and copies the detector cell at full precision.
It compares the complete saved project and the original file and checks
that no recovery draft remains.

On Debian 13 x86-64 the run used portal 1.20.3+ds-1 and GTK backend
1.15.3-1. In a negative control, cancelling the first expected Open
left the saved copy’s title visible and failed the test. This check
covers a local GTK portal on X11. It leaves native Wayland interaction,
other portal implementations and affirmative macOS selections to their
own tests.
