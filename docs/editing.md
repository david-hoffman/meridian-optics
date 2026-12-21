# Prescription transactions

The `meridian_project::editor` module lets an editor validate a cell or a pasted rectangle without changing the design that produced the visible results. This is the headless model behind the [native desktop workflow](workbench.md). The workbench supplies the grid, selection, clipboard, keyboard controls and worker scheduling.

## Editing a singlet

Open the [singlet](../examples/singlet.json) with `Editor::load`. It starts in millimetres. The two optical interfaces occupy rows 0 and 1 in the API. Users see rows 1 and 2. The detector distance is the gap **after** the last interface.

1. Use `text(0, Column::Radius)` to get the exact editable value. Stage `+8 mm` and try to commit. The radius cannot span a 10 mm clear semi-diameter. Keep the original lens and its results visible, label them as the last valid design and display the retained draft with its diagnostic.
2. Cancel the draft. Enter `4000 µm` for the first clear semi-diameter and commit. The 10 mm beam now overfills the 8 mm aperture diameter. The uniform-area prediction is (4/5)² or 64% transmission. The 128-ring sample passes 82 rings. Undo to restore the original lens.
3. Stage detector gaps in row 1 during a drag. Request a preview for selected intermediate positions. Commit once on release at `48.625 mm`. The geometric RMS radius is about 13.11 µm. A single undo retrieves the full original gap of 49.152542372881356 mm. Redo restores the committed focus.

The API supports the same actions from any client.

```rust
use meridian_project::editor::{Column, Editor};
use std::sync::atomic::AtomicBool;

fn main() -> Result<(), meridian_project::job::JobError> {
    let mut e = Editor::load(&std::fs::read_to_string("examples/singlet.json")?, 1)?;
    e.stage(1, Column::Gap, "48.7 mm")?;
    let preview = e.preview()?;
    assert_ne!(preview.revision(), e.design().revision());
    e.stage(1, Column::Gap, "0.048625 m")?;
    assert!(e.commit()?);
    let run = e.design().analyze(&[], &AtomicBool::new(false))?;
    let radius = run.report.spot.current.unwrap().rms_radius_m;
    assert!((radius - 13.1084e-6).abs() < 2e-9);
    assert!(e.undo()?);
    assert!(e.redo()?);
    Ok(())
}
```

## U149 · Read a shortened number

An ellipsis in a number means digits are hidden. The grid keeps the leading
digits, including the sign and any exponent. Select the cell to read the
full value below the table, or hover over it. Very long decimal expansions
use scientific notation there. Copy, Enter and the accessible cell value
use the original editable number in file units.

Try the [critical-angle lens](../data/validation/critical-angle.json).
It opens with an unresolved trace at the rear. Edit **Medium** in row 1.
At 1280 × 820 and 1024 × 642 the two values below used to appear as
`1.500000` in the cell. The number of digits that fit depends on scale
and window size.

| Enter | Grid at 1024 × 642 | Confirmed rays | RMS radius at 12 mm |
| --- | --- | ---: | ---: |
| 1.49999999 | 1.49999… | 32/96 | 7871.197 µm |
| 1.50000001 | 1.50000… | 16/96 | 482.374 µm |

![Medium reads 1.49999… with the full index below the grid and 32 transmitted rays](screenshots/critical-below.png)

![Medium reads 1.50000… with the full index below the grid and 16 transmitted rays](screenshots/critical-above.png)

The [outer transmitting ring](batch.md#i44--a-ring-at-the-critical-angle)
switches to total reflection. The second sample leaves [just one
ring](spot.md#u150--when-one-radius-predicts-zero-blur). The sampling
warning explains why you should check focus at higher resolution.
Undo once to restore the first index and its spot. Undo again to see
the original warning. Redo both edits, save a copy and reopen it. Copy
the selected Medium into a text field to verify all eight decimal places.

The release workbench on Linux X11 passed this sequence at both sizes.
Each saved model matched the original apart from the index. The source
was byte-identical. At 1280 × 820 the old cell had identical pixels
for the two values. The new cell images differ, and Undo recovers the
first image exactly. The X11 test compares the same cell across edits
within a single run. In the rendering tests, 1×, 1.25×, 1.5× and 2×
cover signed radii, very large and small exponents and the minimum
grid width with a scrollbar.

## Input rules

`stage(row, column, text)` stores the exact input. Use a single value or a rectangular block separated by tabs and LF or CRLF. A final line ending is optional. The anchor is the first cell. Adjacent columns follow this order.

| Column | Accepted input |
| --- | --- |
| Radius | Signed nonzero length, `Plane`, `Inf`, `Infinity` or `∞` |
| Gap | Positive axial distance to the next vertex or detector |
| Medium | Positive constant index, `Air` for index 1 or an exact glass name from the [pinned catalog](glass.md) in a v1.1 imaging design |
| Clear semi-diameter | Positive aperture radius |

Lengths accept `m`, `mm`, `um`, `µm` or `μm`. Bare lengths use the file's length unit. Unit conversion adjusts the decimal exponent before rounding once to binary64. Entering `0.0051 m` in place of `5.1 mm` keeps the same value and redo history. The parser accepts a decimal point, scientific notation and either a keyboard minus sign or the typographic minus sign. It rejects non-finite numbers. Only a Radius cell accepts the plane names above. They are case insensitive and take no unit. You can also use the **Plane** button. A zero radius is invalid. The file keeps its original units. Use `text` for exact editing and round only separate display labels.

Each preview or commit applies the draft to a private prescription copy. Parsing collects errors on individual cells. The complete candidate must then pass [project validation](prescriptions.md), including geometry, stop, glass and sensor checks. This allows simultaneous corrections to related parameters. No part of a failed paste enters the committed model. The first error is returned to the caller and `draft().unwrap().diagnostics` retains the list. File validation reports the first model error. Errors outside the editable columns retain their full description.

Staging new text at the same anchor revises the pending transaction. Changing the anchor, modifying row structure or using document history requires commit or cancel first. Route undo in a text field to its own editing buffer. A malformed rectangle, blank cell, unsupported unit or paste beyond existing rows cannot extend or partially update the model. An invalid anchor or input larger than 8 MiB is rejected before replacing any pending draft.

## U138 · Enter a plane radius

Open the singlet and type `Inf` in the first Radius cell. After Enter
the cell and its copied text both read **Plane**. Undo brings back
50 mm. Redo restores the plane. You can also paste `∞` or type
`Infinity`. Save As keeps the original intact. The new file stores
the ordinary plane shape. The stop stays on the first surface.

This change removes the power of the first interface. For index
1.5 followed by air and rear radius −50 mm, the remaining power is
(1 − 1.5)/(−50 mm) = 0.01 mm⁻¹. Both effective and back focal
lengths should read 100.000 mm. The detector stays at its old gap.

![The reopened lens shows Plane on surface s1, the stop, with focal lengths of 100 mm and 2,048 transmitted rays.](screenshots/plane-radius.png)

For a paste check, enter the following two rows starting at the
first Radius cell. Separate the values with a tab.

```text
∞	5.2
Inf	1e
```

The second gap is incomplete. Neither plane takes effect. Completing
the second gap with `48` lets you commit all four values together.
Undo restores the entire prescription. A unit such as `Inf mm`,
`NaN`, a numeric overflow or a zero radius remains invalid.

## Identity and history

- `insert` takes a complete interface with a unique ID supplied by the caller. `reorder` moves an entire interface to its final row with its following gap and medium. The stop follows the ID. Use `set_stop` to select a replacement before deleting a stop. Each structural operation validates and commits atomically.
- `preview` returns a separate immutable design. It consumes a revision without creating history. `commit` publishes a validated change once. An unchanged transaction returns `false` and leaves the redo history available. `cancel` discards the draft. Failed validation leaves the committed model untouched.
- Each new snapshot receives a greater revision than any previously issued by the same editor, including previews, undo and redo. Exhaustion returns an error. The committed model retains its own revision while a draft is pending. Identify a worker result by document, active request and revision. After cancellation ignore outstanding previews even when they have a higher revision than the displayed model.
- Undo and redo each retain up to 128 canonical JSON snapshots, with a 32 MiB serialized budget per direction. The oldest entries expire first. Undo and redo rebuild validated models and preserve full numerical precision. New changes after undo clear the redo branch. History is in memory only.
- `design()` always exposes the last committed state. Check `has_draft()` before saving or exporting. The client must resolve a pending edit before presenting exported results as current. File dialogs, atomic storage and recovery are separate work.

Run `cargo test --locked -p meridian-project editor::` from the repository root. Tests exercise mixed units, optical results, structural identity, failed transactions, catalog provenance, stale preview revisions and history behavior.

## U133 · Paste a two-row prescription

Save the [example singlet](../examples/singlet.json) under a fresh
name in the [workbench](../prototypes/workbench/README.md). Select
the front radius. Paste these two rows with a tab between each
radius and gap.

```text
0.052 m	6250 µm
−51 mm	0.048125 m
```

Before Enter the four values are a draft. Press Enter once. The front
radius and gap should read 52 and 6.25 mm. The rear values should read
−51 and 48.125 mm. Save. One Undo restores both original rows, including
the full detector gap of 49.152542372881356 mm. Redo restores all four
edited cells.

The [workbench test](../prototypes/workbench/src/prescription.rs)
uses a Windows line break, a typographic minus and a micro sign.
It checks that the draft leaves the original JSON untouched and that
Enter creates one revision. On Debian 13, the X11 clipboard,
keyboard and Save workflow reproduced the original file byte for byte
after Undo and the edited file after Redo. Run
`python3 smoke-x11.py --rapid-only` in `prototypes/workbench` after
building the workbench. The [native test instructions](../prototypes/workbench/README.md)
list the Linux prerequisites. This test uses the built-in example and
does not exercise a schema upgrade.

## U135 · Correct a rejected row move

Open the [singlet](../examples/singlet.json) and save a working copy.
Select the rear radius and choose **Move up**. To do this by
keyboard, finish any draft, press **Esc** to leave the grid and
press **Tab** until **Move up** has focus. Press **Space**.
Going straight to **Shift + Tab** from the rear radius selects
the previous row, which cannot move up. See the [installed
walkthrough](debian-pilot.md#u148--build-and-reorder-a-lens-at-2).

The workbench should
explain that the launch plane must precede the clear edge of row 1.
The order, stop and file stay unchanged. Copy should still give
`-50` from the selected cell.

The beam has a 5 mm radius, but validation checks the full 10 mm
clear radius. If the rear surface becomes the first row, its vertex
moves to z = 0. The edge of this negative-radius sphere is at
z = √(R² − 10²) − |R| in millimetres. With R = −50 mm the edge
reaches −1.010205 mm, ahead of the −1 mm launch plane. With
R = −51 mm it reaches −0.990001 mm and the move is valid.

1. Without clicking the grid again, paste `-51`, press Enter and Save.
2. Choose **Move up** and Save. The first row should now be `rear`
   followed by 49.152542372881356 mm of air. The second row should
   be `front`, still the stop, followed by 5 mm at index 1.5.
3. Undo and Save. Compare with the corrected file from step 1.
   Redo and Save. Compare with step 2. Both should match byte for
   byte. Start a blank project, then reopen the moved lens.

![The reopened project shows rear first, front marked STOP second, a 5 mm detector gap and 3421.323 µm RMS.](screenshots/reordered-singlet.png)

The former rear surface now has air on both sides. Only the second
surface bends the rays. An independent check uses the 128 equal-area
rings. For j = 0 through 127, in millimetres,

```text
r = 5 √((j + ½) / 128)
s = 50 − √(50² − r²)
h = r + (5 − s) tan(asin(r / 75) − asin(r / 50))
```

Each ring has 16 equally spaced azimuths. The centroid is on axis,
all 2,048 rays pass, and √mean(h²) is 3,421.323328 µm. The CPU CLI
gave the same result. The Debian 13 X11 workbench showed 3,421.323 µm
after the move, Redo and reopen.

Run `cargo test --locked rejected_move_keeps` and the
[Linux workflow](../prototypes/workbench/README.md#reproduce-the-checks)
with `python3 smoke-x11.py --rapid-only` from `prototypes/workbench`.
The unit test exercises pointer and accessibility activation. Set
`AT_SPI_PYTHON` as described there to check native focus, the error,
row identities and RMS as well as the clipboard and saved bytes.

## U139 · Drag a surface by its row number

Drag the dots or number at the left of a surface. The green line and
the message below the grid show where it will land. Moving up inserts
the surface **before** the target. Moving down inserts it **after**
the target. The surface takes its medium and following gap with it.
The stop stays with its surface ID.

![The highlighted rear surface will move after the front stop. The saved lens and its optical result are still unchanged.](screenshots/reorder-preview.png)

1. On the original singlet, drag row 2 onto row 1. Release. The rear
   surface would extend behind the launch plane. The error should
   leave the source row ready for correction. The file is unchanged.
2. Make the [−51 mm correction](#u135--correct-a-rejected-row-move)
   and use **Move up**. Save the reversed lens. Select its second
   gap, then drag **1** down to **2**. The message reads **Move row 1
   after row 2**. Until release the saved order and plots still apply.
3. Release. The rear row moves to the bottom and the gap column keeps
   focus. Save, Undo, save again, then Redo and save. The two orders
   reproduce the corresponding files byte for byte. Reopen the final
   copy and verify that the first surface is still the stop.

Use **Move up** and **Move down** with the keyboard or assistive
technology. A click on the number or name still selects the surface.
Finish or cancel any draft before dragging. The drop must land on a
visible row. Escape, scrolling, hiding the grid or leaving the window
cancels a pending move. Scroll to the desired rows first.

From `prototypes/workbench`, build the workbench and run
`AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --reorder-only`
with the [Linux dependencies](../prototypes/workbench/README.md#reproduce-the-checks).
The check observes the pending target before releasing the button.
The egui tests also deliver a release and another pointer move in one
frame. Only the position at release determines the drop.
