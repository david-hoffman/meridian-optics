# M2 · Local Mac qualification

The [owner’s corrected handoff](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-8170350387)
on 29 December confirms **U01–U05 complete on the physical M4**.
The owner approved Rust with egui/eframe and requested higher dark-mode
contrast. The [M2 acceptance record](../ROADMAP.md#desktop-alpha-acceptance)
also covers Linux. The observations below distinguish hands-on use from
automated events. Cross-display candidate placement remains unverified.

## Development Mac · 23 December 2026 UTC

Tested source `5f18921a2ae66ddbb656e57c567e155c4c399e1b` on an Apple M4
with 16 GiB of memory, macOS 27.3 (26C62), arm64 and one built-in
2,560 × 1,664 display. The native workbench reported 2 pixels per point.
This was a development Mac with Xcode and SDK 27.3, Rust 1.90.0 and
Python 3.13.12. The application version was 0.1.0, local build 1.
All projects were synthetic.

## U01, U02, U03 and U04 · What the window showed

From `prototypes/workbench` run the [stock and instrumented probes](mac-readback.md#reproduce-the-private-readback).
The [native driver](../prototypes/workbench/macos/README.md) supplies
keyboard and pointer events inside the process. It uses AppKit directly for
selected shortcuts, text composition and accessibility focus.

* Started from a plane, inserted a row, pasted the singlet and reopened it.
  All 2,048 rays reached the detector. The initial and refocused windows
  showed 49.152542 mm and 39.263 µm, then 48.625408 mm and 13.108 µm.
  Undo restored the first pair. Independent command-line analysis of the
  example and its refocused copy agreed to display precision.
* At 1,280 × 820 points, the spot axes auto-fitted from ±80 to ±30 µm.
  Compare the numbers or lock the scale before judging the spot by eye.
  Light and dark views showed the negative rear radius and units.
  At 770 × 600 points the selected rear gap on row 200 ended in an
  ellipsis. The full 48.93712567890123 mm was visible below the grid.
  The zero-gap error, correction, AppKit Undo and Redo passed with
  128 rays and 2.463 then 3.769 µm. The original and edited bytes passed.
* A 4 mm front clear radius passed 1,312 of 2,048 rays. Ray 2047 selected
  S1 in the grid and trace details. Five detector drag states matched the
  independent meridional calculation. During rapid edits the probe retained
  plot 1 through lens revisions 2–5, then settled on plot 5.

## U01–U04 · Additional native window trials

A disposable optimized driver wrapped the same workbench update loop.
It sent egui key, pointer and paste events, read the app's own frames
and compared saved files in isolated test homes. The worker ran at
normal speed. These observations are separate from the stock bundle,
the 41 automated captures below and a person's use of the desktop.
The driver and journals stayed local.

* Followed the [keyboard walkthrough](installed-singlet.md#build-it-with-the-keyboard)
  and repeated it with pointer selection. From New, the first Tab reached
  the theme button. Continuing to **+ Insert** took seven Tabs in total.
  Space, Home and the two-row paste built the singlet. Undo restored the
  afocal planes and Redo restored 39.263 µm. Both saved files matched the
  [Debian reference](installed-singlet.md#evidence-from-20-december-2026)
  byte for byte. The [locked comparison](screenshots/mac-m2-locked.png)
  kept the axis at ±80 µm with both radii visible. Reopening the original
  and the focused Unicode copy reproduced both readings.
* The [mixed-unit paste](editing.md#u133--paste-a-two-row-prescription)
  gave 52 and 6.25 mm in row 1, −51 and 48.125 mm in row 2.
  Undo and Redo matched both complete prescriptions. After undoing the
  paste, moving the −50 mm rear surface up left the lens unchanged.
  Replacing it with −51 mm made the move valid. Redo and reopen matched
  the reordered lens with a 5 mm gap and 3,421.323 µm radius.
* Reopened both 200-row files and checked the edited copy with
  `tools/long_prescription.py --saved`. Copy returned the full
  49.152542372881356 mm entry before, during and after 120% application
  zoom. The driver intercepted the copy output and pasted it back without
  touching the system clipboard. The display stayed at 2× throughout.
* Opened the [million-ray example](../Desktop-check.html#visit).
  The theme changed with the worker busy and the earlier plot visible.
  After Undo and another Insert, [Cancel](screenshots/mac-m2-cancelled.png)
  kept plot 3 beside lens 4. Best RMS did not change the cancelled lens.
  Retry showed plot 4 with 1,048,576 hits at 388.281 µm. In this single
  run, the first update reporting cancellation followed the queued button
  release by 12 ms. The first current result followed the queued Retry
  release by 1.91 s. These intervals include polling and rendering work.
  They do not measure physical input or screen latency.
* In the [two-plane reorder](linked-views.md#u116--follow-the-aperture-through-a-reorder),
  the cancelled plot still showed ray 728320 clipping at S2 rear.
  Retry cleared the selection. Picking again showed S1. Both orders
  transmitted 670,720 rays at 2,827.650 µm. Undo restored the original.
* Repeated the [Save destination check](installed-singlet.md#u03--which-file-does-save-replace)
  with a checked 1.1 copy of the singlet. Refused Open and colliding
  Save As preserved the study's identity, modification time and bytes.
  Save replaced the 1.0 lens, changing only the gap to 48 mm and retaining
  the exact original in its backup. Reopen showed 45.825 µm, the read-only
  study showed 39.263 µm and Escape returned to 45.825 µm.
* Created a named recovery copy after Best RMS. Reopening the copy and
  original gave 13.108 and 39.263 µm. In a separate interruption of the
  same session, exited the driver without teardown after a checkpoint.
  A fresh process opened a copy of that journal and showed the
  [rejected two-cell paste](screenshots/mac-m2-recovered.png).
  Escape and Save As reproduced the named recovery bytes. The original
  and interrupted checkpoint were unchanged.

## U01, U02 and U04 · Mac input and pinned results

The regular workbench built from the locked source at `ab7f7b4` with
`cargo build --locked --release --offline --manifest-path prototypes/workbench/Cargo.toml`.
The scope update in `61f236c` left the workbench sources unchanged.

Three disposable release processes ran the production editor and renderer
in private test homes. The driver sent mouse and key events directly to
its own AppKit view. The window library translated them into application
events. The driver recorded selection, draft status, committed project
text, plot revision, pin, range and optical values after each action.
Copy output stayed in memory and a corrected long value used an app-local
paste. These checks leave physical input and the system clipboard open.

1. Open the example, pin the original, lock the scale and select the rear
   radius. Press Right, type 0 and press Return. The Gap error stayed on
   row 2. Command + Shift + F left the invalid draft and the entire
   committed lens unchanged. Escape cleared the draft.
2. Change the rear radius to −51 mm. Undo and Redo restored the exact
   original and edited files in memory. Apply Best RMS and undo it.
   The pin stayed at revision 1 with 2,048 hits and a locked ±80 µm
   scale. The current plots matched lens revisions 1 through 6.

| State | Rear radius | Detector gap | RMS radius |
| --- | ---: | ---: | ---: |
| Pinned original | −50 mm | 49.152542 mm | 39.263 µm |
| [Edited lens](screenshots/mac-m2-edited.png) | −51 mm | 49.152542 mm | 13.004 µm |
| Best RMS on the edited lens | −51 mm | 49.114016 mm | 12.725 µm |

The command-line trace of both edited states agreed with the window at
the recorded precision. The large change came from the radius edit.
Refocusing then reduced the RMS radius by another 0.279 µm.

3. In a fresh window edit the radius again. Press Command + Option + I
   and choose [Ray fan](screenshots/mac-m2-ray-fan.png). The read-only
   study showed 13.0040 µm. **Back to editor** returned to the rear radius.
   Repeat at 770 × 600 points using Escape. Both returns copied `-51`,
   kept the pin and preserved the unsaved prescription. Undo restored the
   original.
4. With the [long example](long-prescription.md), click the first radius
   and press End then Right. Copy returned `49.152542372881356`. Change
   to dark mode and resize to 770 × 600 points. A zero gap showed the
   row 200 error without changing the 128-ray result. Cancel the draft,
   paste `48.93712567890123 mm` and commit. Switch back to light mode at
   1,280 × 820 points and undo and redo. The results alternated between
   2.463 and 3.769 µm. Both edited states matched the canonical bytes
   and the final copy retained all digits.

The initial long run stopped before loading the lens because the local
driver retained a cancellation-only file guard. The row test then used
the same synthetic project as its startup fixture with the guard intact.

## Double Gauss review · 28 December 2026 UTC

At `2320974` the designer used a private Mac build with a synthetic
50 mm f/2.8 double Gauss. A local startup change opened the lens and
recorded readiness at 2×. No driver operated the editor during this
review. The six elements and central iris occupied 11 rows. The lens
used constant indices at 587.5618 nm on axis. The initial spot had
2,048 hits and a 22.855 µm RMS radius. The dense copy changed only the
pupil sampling from 128 × 16 to 1,024 × 1,024.

| Mac walkthrough | Owner report |
| --- | --- |
| U01 · Navigate the prescription, copy values, resize and switch themes | Done. Dark mode was hard to read. Increase contrast. |
| U02 · Correct an invalid gap, use Undo and Redo, paste mixed units, insert and reorder | Good. |
| U04 · Compare spots, move the detector, focus, change the aperture and try the dense copy | Good. The interface still felt responsive at 1,048,576 rays. |

These are the designer’s overall judgments. The 200-row test and
Cancel and Retry have separate automated evidence. The report does
not establish a physical cancellation before completion, input-method
candidate placement or transitions between displays. The owner accepted
the overall walkthrough with those limits recorded.

## U16 · Native file dialogs

The stock probe cancelled both native sheets and composed, saved and
reopened `Lens光学.json` through typed paths. A separate guarded test
used the AppKit cancellation helper over an unsaved Best RMS change.
Cancel Save As, Keep editing and Cancel Open each preserved the entire
unsaved prescription. Undo restored 39.263 µm and Redo restored 13.108 µm.

The first [manual probe](../prototypes/workbench/macos/README.md#optional-manual-acceptance)
timed out at Save As after 240 s. The second rejected an unexpected
path before sending anything to the file worker. On a fresh run at
`c1077e4` with unchanged workbench sources, the owner used the native
panels one at a time. Both selections passed the exact path check.

| Native choice | Detector gap | Undo | Probe result |
| --- | ---: | --- | --- |
| Save As → `Meridian.json` | 48.625407767 mm | Preserved | `Native Save As verified` |
| Open → original `Bench 01.json` | 49.152542373 mm | Cleared | `Native Open verified` |

The production picker and file worker ran in the test window. For each
choice the project text on disk matched the editor exactly. All five
frames passed and the temporary folder disappeared on exit. These
choices complete U16 alongside the [Linux portal and typed path checks](path-entry.md).
The Mac Unicode filename was tested through typed entry.

## U111 · Designer review

The release app opened in a separate private home. Native focus on the
rear gap, entry and restored cell passed in the probe. There is no
confirmed VoiceOver listening result. The owner deferred U23.
Desktop input permission was unavailable for automated control.

The first guided session overlapped automated windows. The owner found
the instructions unclear and requested that automation finish first.
Keep [#254](https://github.com/david-hoffman/meridian-optics/issues/254)
as the feedback record. No workflow decision came from that session.

In the [later review](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-8166465606)
the designer found the workbench suitable for development and wanted a
more flexible workspace in the future, citing Zemax and Optiland. The
designer also asked how to change the ray count and requested removal
of the sampling limit. The limit remains in place.

On 28 December the designer reviewed the Mac singlet captures and
[approved all three choices](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-8166846323).
Put Quick Focus beside the detector and allow live analysis windows
to dock, resize and detach. Dim previous results after cancellation
and label them outdated. Compare original and proposed values side by
side before applying a recovered edit. This completes U111. The
[implementation checks](workflow-review.md#designer-decisions) remain
open. The review supplied the context for each screen and did not test
whether a new user could interpret it unaided.

## U05 · Local replacement

[Run the two pilots](macos-local-install.md#u95--replace-and-restore-a-local-mac-build)
with `python3 -B macos/switch_app.py`. LaunchServices opened and quit both
release bundles in fresh test homes. At one temporary path the stock,
private Foundation and restored stock launches passed the payload and
neighboring-file checks. The separate debug probes recovered an interrupted
row 200 edit in both directions. Both preserved the source and journal and
produced the same copy with SHA-256
`82d6ddc191971ee1a1d218543fae84af823c3543f23dc4321fa1f858942d3c08`.
The release launches did not exchange journals. Both apps have the same
version. Clean installs, schema migration and installer interruption remain open.

## U109 · First-pass readback evidence

The stock, instrumented, bundled and private Foundation trials passed
12 + 12 + 5 + 12 = 41 captures. No capture was retried. The two
instrumented processes each reported 12 ordered OpenGL reads on
framebuffer 0, GL_BACK (0x405), with both error flags clear and byte
classification `other`. Read 9 was the paired study at 2,560 × 1,640.

| Step 118 | Request → paint → reply frames | Passes | Elapsed |
| --- | --- | --- | ---: |
| Stock | 225 → 226 → 227 | 239 → 240 → 241 | 22.142 ms |
| Instrumented | 213 → 214 → 215 | 227 → 228 → 229 | 21.437 ms |
| Private Foundation | 210 → 211 → 212 | 224 → 225 → 226 | 16.834 ms |

All three paired images matched byte for byte and each counted 199,959
header pixels of 262,400, above 12,800. These passing 2× controls leave
the [intermittent failure](mac-readback.md#keep-the-first-failure)
unexplained. The owner classified U109 as non-blocking. On recurrence,
inspect the first failure directory and job log before any repeat.

## U17 · Verify the payload before channel review

The stock and private release executables each matched 146 generated
compiler inputs across seven crates. Each had 13 direct system dependencies
and declared macOS 11.0 as its minimum. Only 27.3 was tested. Each bundle
contained the executable, Info.plist, LICENSE and its own notices.

| Local test payload | SHA-256 |
| --- | --- |
| Stock executable | `f5f47a0d73bffcbd5da9dc06626cc9c93e6a5826fa8b16037db1ac8f2c567144` |
| Private Foundation executable | `ae922193f1c6a4c96e00030205a89d7e5104b7acf08e6d1226962246cb86b505` |
| Combined stock notices | `a26b29985be8cbc77b5b2049c48566c2d4238770352128d5fc25f70d5d07d868` |
| Executable-bound private notices | `a76317a5ae9ddb65f7162ccae2ca9c54c92441b38ea2f86a889b6c0730cfd281` |

The installed Xcode license identifies EA2002 dated 06/08/2026, as
does the [public agreement](https://www.apple.com/legal/sla/docs/xcode.pdf).
The local PDF digest differs from the archived digest in the
[Apple review](apple-bindings.md). Compare the applicable agreement and
distribution channel before deciding how §§2.2 and 2.4–2.7 apply to the
compiled bindings. File inventory alone cannot settle that question.

The stock link map attributed six live rows to `dispatch 0.2.0` via
`objc2-foundation 0.2.2`. Its [original attribution](dispatch.md) remains
unresolved. The private variant has a different graph and notice set.
`notices.py --check` verified 253 registry packages, one vendored dependency
and 258 texts. `--release-check` returned 1 as required for the three
[open questions](workbench-licenses.md#open-redistribution-questions),
including the Linux KDE protocol review. No release approval follows.
