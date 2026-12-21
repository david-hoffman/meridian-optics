# U13 · Linked optical views

A point on the spot diagram and a row in the failure table both identify
a launch sample. Use the sample ID to follow that ray through the layout.
For example, set the front clear semi-diameter of the supplied
[singlet](../examples/singlet.json) to 4 mm. The 128 × 16 equal-area sample
has 1,312 transmitted and 736 clipped rays. Sample 1,312 is the first loss.
Its path ends on the front sphere just outside the clear radius. At that
azimuth the ray is displaced in x alone, so its projected height is zero.

## Follow a rejected ray

Choose **736 rejected** or **Details → Rejected**. Move with ↑ or ↓,
**Page Up** or **Page Down**. **Home** and **End** move to the first
and last failures. Moving the focus outline lets you browse without
changing the prescription selection. Press **Enter** or **Space** to
select a ray. A click on a row or on a failed segment in the layout
also selects it. Look for the blue stripe on the failing surface.
**Ray path** lists the coordinates up to the last intersection.

![Ray 2047 selected on the clipped singlet with the failing front surface highlighted](screenshots/rejected-ray.png)

On the singlet, **End** then **Enter** selects ID 2047. Its front
intersection is at y = −1.909676 mm and z = 0.249647 mm. Check it
independently with launch radius r = 5 √(127.5 / 128) mm,
y = r sin(2π × 15 / 16) and spherical sag z = 50 − √(50² − r²) mm.
The sample IDs start at zero. Rings 0 through 81 fit inside 4 mm.
The other 46 rings account for 46 × 16 = 736 losses.

For a second check, use two planes in air with 20 mm gaps and clear
semi-diameters of 10 and 4 mm. Retain the same on-axis 10 mm beam,
launch z = −20 mm and sampling. The same IDs now fail at **S2**.
Click the incoming clipped path for ID 1412. Both views select S2.
Increase the beam diameter to 26 mm. This ray now fails at S1.
The previous ray selection clears because it no longer describes the
same failure. If you are editing a cell, its draft keeps the table
selection while the layout shows the failure from the last valid trace.

## U116 · Follow the aperture through a reorder

Start with the same two planes in air and the 10 mm beam. Give the
planes the IDs `front` and `rear`. Click the upper red incoming segment
nearest the axis. With the default 128 rings and 16 azimuths, ray 1412
passes the 10 mm clear radius at S1 and clips at **S2 rear**.
Choose **Move up**. The grid now shows `rear` in row 1.

During a long trace, choose **Cancel**. Read the revision above the
layout. The ray label and **Details → Ray path** use the names and
row numbers from that plot. The grid can already have a different
surface at S2.

![The grid has rear in row 1. The cancelled layout still identifies ray 728320 at S2 rear on plot 1.](screenshots/reordered-ray.png)

Choose **Retry**. When the result arrives, the ray selection clears
and the grid keeps `rear` selected. Pick the incoming path again.
It now clips at **S1** at z = 0 mm instead of z = 20 mm. Undo restores
the original order. Both planes are in air, so swapping them leaves
the transmitted count and RMS radius unchanged.

| Rings × azimuths | Ray ID | Height, mm | Transmitted | RMS radius, µm |
| --- | ---: | ---: | ---: | ---: |
| 128 × 16 | 1412 | +4.157542 | 1,312 of 2,048 | 2,829.808 |
| 1,024 × 1,024 | 728320 | +4.167806 | 670,720 of 1,048,576 | 2,827.650 |

Both rays are at 90°. For ring *i* counting from zero, the height is
5 √((*i* + ½) / *N*) mm for *N* rings. If *L* rings fit the smaller
aperture, the mean squared radius is 25 *L* / (2 *N*) mm². The
smaller sample passes 82 rings and the larger passes 655.

The screenshot uses the larger sample on Linux X11. A fast trace may
finish before Cancel is available. From `prototypes/workbench`, run
`cargo test --locked reorder_keeps` for the smaller case. The test
controls when the window collects the result so it can check the
previous plot, cancellation, retry and Undo on any CPU.

## U62 · Browse all trace records

Open **Plots** first in a compact window. In **Details**, choose
**Detector (µm)**, **Rejected** or **Layout (mm)**. Tab into the list.
The first focus outline lets you inspect a row before selecting it.
Move with ↑, ↓, **Home**, **End**, **Page Up** and **Page Down**.
The list scrolls to show the focused record. **Enter** or **Space**
links it to the ray or surface in the main window.

With the original singlet, use **End** and **Enter** in **Detector**.
**Ray path** should show transmitted ray 2047. With the
[200-surface example](long-prescription.md), repeat this in **Layout**.
Close Details and choose **Lens** to inspect the selected rear surface.

![Detector row 2047 and the linked ray in a compact window](screenshots/keyboard-detector.png)
![Layout row S200 and the linked rear surface](screenshots/keyboard-layout.png)

Tab and Shift+Tab move through neighbouring rows. To leave the list
quickly, use **End** then **Tab**, or **Home** then **Shift+Tab**.
The scroll area may take focus before the next control.

## Reading the geometry

The [view model](../prototypes/workbench/src/optics.rs) uses double
precision through projection into screen coordinates.

- In the layout, +z points right and +y points up, both in millimetres.
  Each face includes its vertex and both rims. Spherical outlines use the
  signed sag from the CPU model. Adjacent samples span at most π/256
  radians at the centre of curvature. A segment spanning θ approximates
  the arc with a maximum deviation of |R| (1 − cos(θ/2)).
- Each ray shows the y and z coordinates of its actual 3D interactions.
  A skew ray may appear inside the meridional outline because x is hidden.
  Clipping and total internal reflection keep the computed surface hit.
  A miss ends at the preceding hit or at launch. Only transmitted paths
  extend to the detector, whose z is the last vertex plus the final gap.
- The spot diagram uses absolute detector x and y in micrometres, with the
  optical axis at the origin. Its centroid comes from the weighted
  [spot calculation](spot.md). A fully blocked beam has no centroid. A
  zero-extent spot gets a default ±1 µm plotting range.
- Both axes use the smaller of viewport width divided by horizontal span
  and viewport height divided by vertical span. To pick a point or segment,
  use `Transform::unproject` and divide the screen tolerance by
  `px_per_unit`. The closest item wins, with ties in original order.

## Updating a view

For an on-axis job, request `layout_ids(&design)` when submitting to the
[worker](worker.md). This retains up to seven pairs of real pupil samples
near ±y. Keep the design and frame from the same accepted completion
together. Revision equality alone cannot distinguish two previews.
The worker callback runs `Views::prepare(&design, frame.as_ref(), check)`
before publishing the display. It uses the detector intercepts to build
ordered lists of surviving and failed samples and the [dense plot
overview](dense-plots.md). Conversion takes time and memory linear in
sample count. The synchronous `&Run` adapter projects through the same
detector routine.

Use `ray_path(&done.design, &frame, id)` for either list. If the job
omitted that path, the view traces just that sample and checks its terminal
outcome against the stored result before showing it.

The numerical checks exercise both signs of curvature, clips, misses,
total internal reflection, a blocked beam, nonconsecutive IDs, stale input,
wide and tall viewports and a focus edit using cached exits. From the
repository root run

```sh
cargo test --locked --manifest-path prototypes/workbench/Cargo.toml optics::
```

## U72 · Inspect a previous trace safely

After a change to the prescription, watch the status bar. While
**Tracing · previous plots** is visible, you can still inspect the
rays from the last completed calculation. A cancelled or failed
calculation keeps those plots too. Use **Retry** to calculate the
current lens. A click on the old detector cannot start a focus edit.

For example, insert a plane between two surfaces. The old rear face
was S2 and is now S3. Selecting a ray in a previous plot must never
select the new plane as the failing surface. In older builds this
could happen after cancellation. Check any changes made from an old
plot against the intended surface.

In the Linux trial below the designer added a third surface and
cancelled the calculation for 1,048,576 rays. Clicking the front
face in the old layout highlighted S1 in that view. The grid kept
the new S3 plane selected. Its 5 mm gap is in the current lens.
The 49.153 mm gap and 39.263 µm RMS radius on the right belong to
the earlier two-surface lens. Retry before using these readings.

![Previous layout with S1 highlighted while S3 remains selected in the edited grid](screenshots/previous-plots.png)

The grid and plots now exchange selections only at matching design
revisions. A fresh trace clears the old selected ray even if the same
launch number fails on the same row. Changing the detector gap can
reuse the same traced rays and keep the selection. A drag started
on the current detector can finish across its own previews. A press
on old geometry cannot turn into a gap commit as a new result arrives.

From `prototypes/workbench`, run the focused checks with

```sh
cargo test --locked --offline -- plots::tests
```

The tests control result arrival between press and release. They
also cover a different document at the same revision, an independent
slider preview and Undo while only **Plots** is visible. For the
native cancellation and retry workflow see [the X11 trial](foreground.md).

## U75 · Compare the shown and edited revisions

Read **Lens revision** as the committed grid and **Plot revision**
as the result on screen. During a draft both numbers can agree
because the edit is still pending. A preview can have its own
revision. Until the display matches the committed design, look for
the shown gap under **Detector** and in **Details**. If no calculation
has finished, the status says **no plots** after a failure or cancellation.

In the [cancellation example](#u72--inspect-a-previous-trace-safely),
the third surface is a plane added *after* the old rear surface.
Choose **Pin baseline** while revision 6 is cancelled. This keeps
revision 5, the trace you can see, with a 49.152542 mm detector gap.
The pin stays on that revision even in the compact **Plots** view.

![Previous RMS for plot 5 and a prompt to retry lens 6 beside the spot](screenshots/previous-compact.png)

Choose **Retry**. The 5 mm air gap after the added plane moves the
detector away from focus. The RMS radius changes from 39.263 µm to
388.281 µm. **Δ RMS** shows the new value minus the pin, +349.018 µm.
The plots sample the dense bundle. The metrics include all 1,048,576
transmitted rays.

![New detector result with the pinned revision unchanged after Retry](screenshots/previous-retried.png)

## U113 · Read the spot after cancellation

**Previous RMS · plot 5** means the value still describes the earlier
lens. **Lens 6 · Retry below** points to **Retry** in the status bar.
The old comparison could show a zero change when both the pin and the
plot described lens 5. The app now hides the difference until a new
result arrives. If there were no sensor hits, it identifies the
previous plot without giving it an RMS radius.

Repeat U75 with 1,024 rings and 1,024 azimuths. At 1,280 × 820 click
[Retry in the footer](screenshots/previous-full.png). In a separate
trial, switch to **Plots**, resize to 510 × 570 and use **Shift+Tab**
until **Retry** has the focus outline. Press **Enter**.

| While tracing | After Retry |
| --- | --- |
| ![Previous RMS remains visible during the trace for lens 6](screenshots/previous-tracing.png) | ![Current radius and the difference from pin 5 after keyboard Retry](screenshots/previous-current.png) |

Both Linux X11 trials retained the pin and reached 1,048,576 sensor
hits. The warning remained during calculation. Use the settled value
for the edited prescription. Timing and keyboard routing on a physical
desktop still need verification.

For an independent check, use [the meridional reference](../tools/long_prescription.py)
at 70 decimal digits. For each of N equal-area rings the launch height
in mm is `5 sqrt((i + 0.5) / N)`, starting with i = 0. For intercept c
and slope m from `meridian`, take the root mean square of `c + m g`
and multiply by 1,000 to convert mm to µm. Use g = 49.152542372881356 mm
and then g + 5 mm. The plane between two air spaces leaves the slope
unchanged. Symmetry places the centroid on axis.

| Sampling | Previous RMS, µm | Current RMS, µm | Difference, µm |
| --- | ---: | ---: | ---: |
| 128 × 16 in the unit test | 39.262813488 | 388.280768967 | +349.017955479 |
| 1,024 × 1,024 on X11 | 39.263421402 | 388.281396520 | +349.017975117 |

The unit test allows 0.000001 µm for the current radius and difference.
Both rows round to the same display values. Keep the sample counts
distinct when checking full precision.

## U79 · Read the two RMS radii

The solid gold circle shows the pinned RMS radius about its own
centroid. The white dashes show the displayed result. In the
[retry example](screenshots/previous-retried.png), look inside
the bright patch for a small gold ring. Both sizes use the same
µm scale. **Fit both** brings a clipped pin back into view.

When both results coincide, the gold line appears in the gaps
between the white dashes. The 16 individual rays below remain
selectable. The ring itself has no ray ID. **Unpin** removes the
comparison and keeps the displayed trace.

![Dark appearance with 16 rays and coincident radii of 27.527 µm](screenshots/pin-sparse.png)

If the radius projects to less than 2.5 display points, a gold dot
marks the centroid only. Read the numerical value beside the plot.
A pin beyond the view or without a usable RMS has its own message.
The full trace supplies both statistics even when the marks are sampled.

## U86 · Which hits are outside the view

With **Lock scale** active, a transmitted ray can reach the sensor
outside the diagram. That ray still contributes to throughput and RMS.
Choose **Fit both** to bring the marks back into view.

When either layer extends beyond the diagram, **Shown** gives the
offscreen count for the displayed trace and **Pinned** gives the count
for its reference. A zero means that all of that layer's detector hits
are in bounds. The two traces can include the same launch IDs. Adding
their offscreen counts would count some launches twice. **Unpin** leaves
a single count for the displayed trace.

![A selected ray on the 49.375 mm trace, with separate offscreen totals for each detector gap](screenshots/paired-outside.png)

In this [million-ray check](dense-plots.md#linux-window-check), select
ray 4110 at (−1.4672, −0.1263) µm. The 49.375 mm trace has 507,276 hits
outside the plot and the original pin has 327,150. At 52 mm in the same
window, the first count rises to 1,019,578 and the second stays fixed.
Both traces still have 1,048,576 detector hits.

![Separate counts and RMS radii in the 510 × 570 Plots tab](screenshots/paired-outside-compact.png)

In a short window choose **Plots** and scroll to see the lower edge of
the chart. At the same locked scale the longer axis can show a different
physical span after resizing. In the compact example the counts are
1,022,234 and 344,578. The RMS values are independent of the viewport.

## U88 · RMS circles at a locked scale

In the wide comparison above, the displayed radius is 54.237 µm and
the vertical range is ±30 µm. Only the left and right arcs fit in the
plot. The white dashes and their dark backing stop at the same boundary
as the gold outline. The centroid marker also stays inside the plot.
The scale bar and **Sampled** label remain clear. Use **Fit both** to
inspect the full circles. Clipping the drawing leaves all detector hits
in the RMS calculation.

## U105 · Check a rejected path in a native window

The [automated window check](../prototypes/workbench/macos/README.md)
opens a new copy of the singlet with only the front semi-diameter
changed to 4 mm. Select the rear surface. Choose **736 rejected**
and press **End**. Verify the final rejected row is visible, no ray
is selected yet and the grid remains on the rear surface. Press
**Enter**, then choose **Ray path**. Review the
archived `rejected-path.png` frame alongside these probe checks.

* The front surface is selected. Ray 2047 failed at S1.
* Of 2,048 launched rays, 1,312 reached the sensor. The probe also checks the first failed
  sample has ID 1312. The last is 2047.
* The launch is at z = −1.000000 mm and S1 at z = 0.249647 mm. Both
  have y = −1.909676 mm. The probe independently evaluates the ring,
  azimuth and spherical sag [above](#follow-a-rejected-ray) and checks
  both path rows to the six displayed decimal places. It also checks
  the fixture bytes after the window closes.

In the [first Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/50655158900/job/156305311427)
the 1,024 × 642 window showed the correct path but failed a check for
the obscured spot plot. A Linux window of the same size reproduced
the failure. For this frame, check that the heading and both complete
coordinate rows fit inside the window. Check for light text in both
halves of each row in the actual image. The other wide captures still
check the underlying plot and sample colors.

On Debian 13 the control passed at 1× and 2× with 1,280 × 820 logical
points and at 1× with a 1,024 × 642 window. The short run requested
the smaller initial window in the temporary probe. Events are local
to the window. Both [Mac builds](https://github.com/david-hoffman/meridian-optics/actions/runs/50656614283/job/156309848128)
at 1,024 × 642 confirmed all three rows in their captured images and
selected ray 2047 on S1. Physical input remains a separate check.

## U106 · Preview a detector move, cancel and commit

In the [same window check](../prototypes/workbench/macos/README.md),
use the freshly constructed, saved and reopened singlet. Locate the
painted circular handle on the detector line. Press it, move left two
points, then three more. The status changes to **Preview** with the
saved prescription intact. Press Escape before releasing. The original
spot must return with no Undo entry. Repeat with moves of one and two
points, then release. The committed lens must match the second preview
exactly. One Undo must recover the original with Redo available.

The driver checks the new detector target during each move. At each
settled state it requires matching worker and plot revisions and the
correct visible status and RMS. Recompute the centroid and RMS from
all 2,048 equally weighted detector hits. Require agreement with the
unrounded reported radius within 10⁻⁹ µm and with the three-decimal
label after rounding. Compare the gap and the five-to-three ratio of
the two displacements within 10⁻⁸ mm after cross multiplication.

The independent [meridional calculation](../tools/long_prescription.py)
uses the same two powered faces with the ordinary singlet's 5 mm
pupil radius. In millimetres trace one ray per ring at
5 √((k + 0.5) / 128), for k from 0 through 127. The 16 evenly spaced
azimuths put the centroid on axis. At gap g the mean squared radius
is the mean of (c + s g)² for rear-vertex intercept c and outgoing
slope s. Evaluate with 70 decimal digits. The square root in
micrometres must match the native result within 10⁻⁶ µm.

These are the Linux control observations. At 1,280 × 820, 1× and 2×
gave the same values. A shorter layout changes the physical distance
per logical point. Use the observed gap for validation on other hosts. The stock and
private Mac runs linked above matched the 642-point column at all five
steps. Both verified the unrounded radii against the meridional traces.

| State | 820 high, gap (mm) | RMS (µm) | 642 high, gap (mm) | RMS (µm) |
| --- | ---: | ---: | ---: | ---: |
| Five points left | 48.584361 | 13.421242 | 48.088713 | 39.896176 |
| Escape | 49.152542 | 39.262813 | 49.152542 | 39.262813 |
| Three points left | 48.811633 | 18.514225 | 48.514245 | 15.255771 |
| Release | 48.811633 | 18.514225 | 48.514245 | 15.255771 |
| Undo | 49.152542 | 39.262813 | 49.152542 | 39.262813 |

These observations exercise pointer motion inside a native window.
The [worker test](../crates/meridian-project/src/worker.rs)
`stale_success_and_error_arriving_last_cannot_replace_a_current_completion`
separately injects an old success and error after a newer completion
at the same revision. Only the latest request may be returned.
A physical pointing device and display timing still need desktop tests.

For the complementary [million-ray history test](foreground.md#u107--undo-and-redo-during-tracing)
compare the visible revision pair, grid and final frame during
Insert, Undo, Redo and a final Undo.

## U132 · Compare spots during a focus sweep

Open the singlet, choose **Pin baseline** and leave **Lock scale** off.
Hold the detector slider and move it to the right. Pause long enough to
see **Preview**, then move again without releasing. Repeat with the
detector handle. Watch the gold circle in both cases. It represents
the original 39.263 µm RMS radius and should keep the same size.

While the worker is catching up, **Previous RMS** names the displayed
plot and **Preview · tracing** replaces the difference from the pin.
Once the new result arrives, the difference returns. If the first
trace is still running when you start a drag, the first completed
preview establishes the scale.

| Same lens and gap at 50.599725 mm | What to look for |
| --- | --- |
| [Earlier slider](screenshots/sweep-rescaled.png) | The vertical range grew from ±80 to ±250 µm. The gold circle shrank even though the pinned result was unchanged. |
| [Fixed slider](screenshots/sweep-fixed.png) | The range stays at ±80 µm. The chart reports 1,108 hits outside the view. All 2,048 rays still reach the detector. |

Release to fit the committed result automatically. Choose **Lock scale**
before the drag to keep the same range after release. Escape cancels
the drag. One Undo after a committed move restores the original lens.

The Debian 13 X11 test used a 1,280 × 820 window at 1×. Starting at
(243, 480), it held the slider at x = 289 and 335. The two settled
RMS radii were 88.812 and 139.235 µm. Undo restored the original
49.152542372881356 mm gap. Dragging the layout handle from (1124, 166)
by 10 and 20 pixels gave 117.527 and 197.015 µm. Escape returned to
39.263 µm. The screenshots show settled frames. To check the first
frame after moving again, run `cargo test --locked sweep_` in
`prototypes/workbench`. Both controls failed the previous-result
label check before the fix. Physical input timing remains open.

## U140 · Zoom a locked comparison

Open the example singlet. Choose **Pin baseline**, **Lock scale** and
**Best RMS**. The gold circle marks the original RMS radius of 39.263 µm.
The smaller white circle marks the current 13.108 µm. Roll the wheel up
over the spot to magnify the difference. Both circles use one scale
centred on the detector origin. The two outside counts tell you how much
of each cloud is out of view. All 2,048 rays still reach the detector.

[Before zoom](screenshots/wheel-before.png) ·
[Magnified comparison](screenshots/wheel-spot.png)

In this example the vertical range changed from ±80 to ±20 µm.
The view cropped 46 current and 944 pinned points. **Fit both** shows
the whole pair again and keeps **Locked** selected. With an automatic
scale the same magnification applies to each newly fitted result, so
choose **Lock scale** first to judge a change in focus at a constant scale.

Over the layout the same wheel gesture keeps the point beneath the
cursor in place. Drag to pan. **Fit** restores the original scale and
position. The two plots zoom independently. In a short window, scroll
over the headings or numbers beside the charts to move the panel.
Finish a detector drag before zooming. Modified wheel gestures keep
their usual meaning.

### Reproduce the comparison

In the [workbench](../prototypes/workbench/README.md) run
`cargo test --locked wheel_` and, on Linux with the X11 dependencies,
`AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --wheel-only`.
The Debian 13 run compared rendered plot pixels. Only the target plot
changed. Reverse zoom and Fit restored the original framing. AT-SPI
reported the same radii and revision throughout. Save As before and
after produced identical bytes. One Undo restored the original focus.
Wheel deltas depend on the device. The tests check clipping and framing
without requiring a particular number of physical detents.

## U141 · Zoom the detector with the keyboard

The **−** and **+** buttons beside **Lock scale** change only the spot
view. Each step changes the magnification by √2. Two presses of **+**
halve the range. Use Tab and Enter or Space. The [accessible scale
description](screen-reader.md#u141--read-the-spot-scale-while-zooming)
names the shorter axis of the viewport. Equal physical scales in x and
y give a wider range along the longer axis. A wheel gesture and the
buttons share the same zoom setting and limits. Use the controls beside
the layout's **Fit** to zoom that view separately.

## U142 · Finish the wheel walkthrough at the saved focus

A full Debian 13 debug run passed the wheel comparison and then missed
the first prescription click in a new window. Its initial screenshot
showed **Recover a session** for the synthetic After wheel.json. The
click dismissed recovery and Copy left the clipboard sentinel in place.

To reproduce on a disposable X11 profile, focus the sample, Save As,
Undo and wait for its recovery draft. Interrupt that process. Reopen
with the same profile and use the front name, End, Right and Copy. The
prompt consumed the name click even though the initial revision and RMS
labels were present behind it. Six timing variants without a dirty
profile copied the expected rear gap.

The test now waits for Undo to publish the draft, then uses Redo to
return to the saved focus. The application clears its own checkpoint.
Check both saved files byte for byte and verify that the next window
starts without a recovery prompt. Leave recovery enabled throughout.
