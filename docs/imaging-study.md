# Inspect color correction in the workbench

## U143 · Choose a lens and return to its prescription

In the [native workbench](../prototypes/workbench/README.md), finish any
cell edit before opening a study. Committed changes can stay unsaved.

| To inspect | Choose from File | Shortcut |
| --- | --- | --- |
| The current lens at its present detector | **Study this lens** | Ctrl + Alt + I |
| The built-in crown singlet | **Crown and achromat examples** | Ctrl + Shift + I |
| A saved study or multi-field project | **Crown and achromat examples**, then **Open…** in the study | Ctrl + Shift + I, then **Open…** |

Use Command for Ctrl and Option for Alt on macOS. To compare both
examples, pin the crown before choosing **Achromat**. All three routes
leave the editable lens in place. Some earlier screenshots below show
the former **Back to lens** label.

![The two File commands at the minimum window width](screenshots/study-menu-compact.png)

Choose **Back to editor** or press **Escape** in the study. If a dialog
is open, close it first. Even when you entered from the compact **Plots**
tab, the prescription reappears with the selected cell ready for input.
To check this, change the rear radius to **−51 mm**, press Enter, visit
either study and return. Copy gives **−51** and Undo restores **−50 mm**
in the example. The saved file stays unchanged.

## Study this lens

1. Open the [default singlet](../examples/singlet.json) in the prescription
   editor. Set the front radius to **51.125 mm**, press Enter and leave
   the detector at its original gap. You can keep the change unsaved.
2. Choose **File → Study this lens** or press **Ctrl + Alt + I**.
   On macOS use **Command + Option + I**. Finish a draft or detector
   preview first. The worker checks the committed prescription even
   if the editor still shows a previous spot.
3. Look for **Checked copy of the edited lens**. The on-axis field has
   **2,048 hits** and a geometric RMS radius of **13.389 µm** at the
   original detector. **Cancel** stops a pending check. **Retry** starts
   again from the same values.
4. Choose **Export…** to keep the study in a fresh directory. The
   [portable record](study-export.md) includes the checked 1.1 copy.
   Reopening it recomputes the results. Choose **Back to editor** to
   resume editing the 1.0 source. Undo returns the radius to 50 mm,
   and Redo restores 51.125 mm. Use Save in the editor to keep the edit.

![Checked 51.125 mm singlet at the original detector with all 2048 hits](screenshots/lens-study.png)

The [two CPU traces](project-versions.md#u80--create-a-checked-study-copy)
must agree on the common area rays. This requires one wavelength and
a beam that fits a stop at the first surface. With a later stop,
refraction before the stop can change which rays enter the lens.
The [message for a rear stop](screenshots/lens-study-stop.png) leaves
the stop in place. Use **Back to editor** to inspect the original.

## I27 · Inspect the ray fan of an edited lens

From the checked 51.125 mm lens, select **Ray fan** next to **Spot**.
**Ctrl+Shift+D** toggles between the diagrams. Use Command on macOS.
At the minimum width the button names the diagram you can switch to.
Select **Inspect samples** below the plot to see the stop coordinates
and signed departures. Scroll down to read the last rows. The editor
and detector stay in place. Return to **Spot** to see the same 13.389 µm
RMS radius. Export still includes both sets of samples.

![Signed ray fan for the edited singlet](screenshots/lens-study-fan.png)

Read left to right from the negative edge of the illuminated stop.
All 21 targets have x = 0. The horizontal axis is stop y in millimetres.
The vertical axis is the signed difference in detector y between each
probe and that wavelength’s chief ray. Positive is up. These rays carry
zero weight. The area samples alone determine the spot and flux.

| Stop y (mm) | −5 | −2.5 | 0 | +2.5 | +5 |
|---|---:|---:|---:|---:|---:|
| Edited singlet Δy (µm) | +21.421748 | −18.501840 | 0 | +18.501840 | −21.421748 |

These [independent values](../prototypes/workbench/src/spectral_plot/fan/tests.rs)
come from a signed meridional Snell calculation through both spherical
surfaces and projection to z = 54.152542372881356 mm. The CPU tests use
an absolute tolerance of 1 pm for these probes. The tolerance measures
agreement for these prescriptions, not lens manufacturing accuracy.

### Compare the off-axis fans

Pin the crown and choose the achromat as described below. Set the field
to **+6°**. The crown’s blue line reaches +205.078 µm at −5 mm. The
achromat gives +61.548 µm there. Isolate a wavelength to inspect its
table. Both charts keep their ±250 µm range. The d-line departures at
the positive stop edge are −51.282 and −144.151 µm, respectively.
The fan omits the displacement between the color chiefs. Switch back
to the spot to see the effect of lateral color on the combined image.

![Three signed fans for each lens at +6°](screenshots/study-fan-all.png)

The range uses the greatest absolute available departure at the selected
field, including hidden lines and both designs in a compatible pair.
It allows 5% headroom, then rounds up to a convenient scale. An exactly
flat fan gets a ±1 µm window. If a line has no chief ray, a transmitted
probe still lacks a reference. A missing probe leaves a gap in the
curve. A blocked ray has a known outcome. Unresolved means that aiming
or tracing could not establish one. Check the counts below the plot.
A surviving chief and central probe can give a real zero even when every
area sample is blocked.

[See a single wavelength in a compact window](screenshots/study-compact-fan.png).
Reopening a study recomputes the probes from its embedded prescriptions.
[Export](#export-a-comparison) while viewing **Ray fan** to return directly
to the fans when you reopen the study. A new study starts on **Spot**.

## Compare the two examples

1. Start with **Crown**, **0°**, **All**. The detector receives 1,536
   area rays. The geometric RMS radius for this field is **20.856 µm**.
   The larger 35.1026 µm value on the left combines all four fields.
2. Choose **Pin reference** (or **Pin** in a narrow window), then
   **Achromat**. The original crown stays at left. Both panels show
   the same ±80 µm range. With the same field and spectrum the
   achromat has a radius of **1.026 µm**. A tiny cluster of overlapping
   symbols is expected here. Both detectors are at z = 103.39 mm.
3. Press **Ctrl + Right** twice for **+6°**. The scale expands to
   ±200 µm. The difference in geometric RMS radius is smaller here.
   The doublet fits 80% of the flux into a smaller circle but needs
   a larger circle to enclose the first 50%.
4. Press **Ctrl + Down** for F. Each side has 512 hits. Compare the
   dashed circles and the opposite signs of the vertical shifts.
   **Ctrl + Up/Down** cycles the spectrum. **Ctrl + Left/Right** cycles
   fields. Scroll for the remaining measurements in a short window.
5. **Unpin** to inspect the achromat by itself. Press **Ctrl + Left**
   twice and select **All**. The isolated chart now uses ±3 µm.
   **Escape** or **Back to editor** returns to the original project,
   save destination and undo history.

![The doublet concentrates all three colors near the origin on the same scale as the crown](screenshots/study-pair-axis.png)

| Field and spectrum | Crown RMS (µm) | Doublet RMS (µm) | Common limits (µm) |
| --- | ---: | ---: | ---: |
| 0°, all | 20.856 | 1.026 | ±80 |
| +6°, all | 61.419 | 58.092 | ±200 |
| +6°, F | 89.363 | 56.981 | ±200 |
| +6°, d | 53.062 | 58.965 | ±200 |
| +6°, C | 38.250 | 57.430 | ±200 |

Cycle through all three lines at +6°. The achromat has the smaller
blue spot, but the crown has the smaller d and C spots here.
Switch to **All** for the weighted result about the combined centroid.

![At six degrees the F-line spots and their centroids differ](screenshots/study-pair-six-f.png)

## I31 · Compare two detector positions for the same lens

[Save the RMS focus copy](prescriptions.md#preview-a-detector-change)
of the achromat as `focused.json`. Both files have the same name
**inside the prescription**. Check **Detector z** above each spot or
ray fan. It is measured from the first vertex. In this lens the rear
vertex is at z = 8 mm, so the 94.938860 mm rear gap on the new copy
puts its detector at z = 102.938860 mm.

1. In **File → Crown and achromat examples**, use **By path…** to
   open `examples/achromat.json`. Pin it as the reference. Use **By
   path…** again to open the focused copy.
2. Select **0°** and **All**. At z = 103.39 mm the spot has a 1.026 µm
   RMS radius. The copy reaches 16.172 µm. Both plots use the same scale.
3. Select **6°**. The radius drops from 58.092 µm to 43.552 µm.
   Switch to **Ray fan**. Both panels should still identify their
   detector positions. The shared range is ±200 µm across 63 samples
   per lens. You can also see the two positions on a 510 × 570 screen.
4. Export and [reopen the comparison](#reopen-a-study) using
   `study.json`. Verify the selected field and both detector positions.
   Choose **Spot** to inspect the recomputed RMS values.

![Saved and weighted-focus achromat at zero degrees on a shared scale](screenshots/focus-file-axis.png)

![At six degrees the two fan titles are identical. Detector z distinguishes them.](screenshots/focus-file-fan.png)

## Interpret a pair

Both diagrams have the same physical distance per grid interval. Their
limits include both designs' hits and RMS circles for the whole field,
including lines hidden by the wavelength selector. A line change holds
the range fixed. The common legend uses the current project's nominal
wavelengths. Unpin for a closer look at a smaller spot or to inspect
the directional focus, axial color and distortion readouts.

**Δy vs all lines** subtracts that design's combined centroid y from
its selected line centroid y. Positive is up. At +6° the F line shifts
**−2.453 µm** on the crown and **+0.273 µm** on the doublet. Each
origin follows its own design, so the panels show spread and color
displacement. To compare absolute intercept heights use the exported
coordinates. If the combined centroid is unavailable, a resolved isolated
line can still be drawn about its own centroid. Its label changes and
the relative shift is unavailable.

**Detector z** is measured from each system's first vertex. The two
examples have different rear gaps, 98.39 and 95.39 mm. Check the
displayed positions before comparing other lenses. Neither detector
is moved by these commands.

![Both F-line diagrams still share their scale at 510 × 570](screenshots/study-pair-compact.png)

## Read the plot

Each field uses equal horizontal and vertical scales. With a resolved
combined image, switching wavelengths keeps the field's combined
centroid at the origin and holds the scale fixed. The dashed circle
follows the selected spectrum's own centroid and RMS radius. If only
an individual line can be resolved, the caption identifies its local
origin. Read the limits again after changing designs or fields.
The [offline comparison](comparison.md) can also show both designs at
four different focus settings.

* **F, d and C** are the 486.1327, 587.5618 and 656.2725 nm reference
  lines, with weights 1, 2 and 1 in the examples. Colors and shapes are
  categorical. The plotted mark size carries no flux information.
  Other wavelengths and ambiguous names get one-based line numbers.
  Hover for the underlying SI value. Field indices follow file order.
* **Sampling** uses 32 equal-area rings and 16 azimuths at the stop in
  these projects. Chief rays and fan probes are separate. The workbench
  shows up to 4,096 area hits. A deterministic sample spans the launch
  order within each line. Combined plots reserve a hit for each nonempty
  line and distribute remaining marks by hit count, rounding down.
  All hits and RMS circles determine the range. All samples enter the
  calculation, including the weights of lost rays in the flux budget.
* **EE50 and EE80** are weighted radii about the selected centroid.
  The overall RMS combines each field's squared radius using field
  weights and the fraction transmitted at that field. It excludes
  displacement between the field centroids.
* **Detector, tangential and sagittal gaps** are measured from the rear
  vertex. The latter two are directional minima. Inspecting a line
  leaves the detector fixed. **Axial color** subtracts the longest
  wavelength's paraxial back focal length from the shortest one's.
  **Centroid distortion** uses the rectilinear reference height. On axis
  the percentage is undefined. A dash means unavailable.
* **Unresolved samples** suppress the affected measurement. A resolved
  field with no transmitted area rays has a distinct message. Inspect
  the status counts and other lines before interpreting either condition.
  A rounded fraction near 0% or 100% uses a bound if some area samples
  have a different outcome. For example, `>99.99%` unresolved still
  allows a small transmitted fraction. The model omits diffraction,
  reflections and absorption. See the
  [metric definitions](imaging.md) and [independent checks](achromat.md).

## I28 · Check the rim when the spot reports 100%

**Sampled flux** is the fraction of area weight that reached the
detector. If every selected area ray arrived but a fan probe failed,
read the warning above the spot. In a pair it names the affected
design. In the example below both designs produce the same sampled
spot, even though the reference blocks six probes.

![Only the reference clips the rim, with identical on-axis spot samples](screenshots/study-rim-pair.png)

To reproduce this result, copy [crown.json](../examples/crown.json).
Change only the rear surface’s `semi_diameter` from 8 to **4.925 mm**.
Open the copy in the study, select **0°** and **All**, then choose
**Ray fan**. The probes at −5 and +5 mm are blocked in all three colors.
In **Spot**, isolate F to see the count fall from six to two. Pin the
narrowed design, open the original crown and select 0° again. Only
**Reference** should carry the warning.

In the CLI, run `meridian analyze copy.json --out results` with a new
output directory. For 0°, expect **100.000% sampled transmission** and
**6 blocked fan probes**. In `rays.csv` filter field 1 (zero-based),
kind `fan`, status `clipped`. The failed surface is `rear`. The zero
weights explain why those six rows cannot change the reported spot.
A separate **unresolved** count means the trace could not establish
a physical outcome. A missing chief-relative departure alone tells
you neither the probe status nor the lost area.

Compare several radial grids. The axial fraction stays at 100% for
32 and 64 rings. At 128 rings it falls to 127/128, so the discrepancy
warning disappears even though the fan still clips. Independent
[boundary integration](common-focus.md#i25--a-rear-aperture-can-hide-lost-rays)
gives **99.494923%**. The probe count cannot estimate that fraction.
Passing all 21 probes in one meridian leaves the intervening stop
positions and other azimuths unchecked.

## Read the chart with assistive technology

Each spot diagram has its own accessible name. In a pair, first check
**Reference** or **Current**. For a single glass change the name gives
the surface and glass before the project title, even when both designs
share a title. The field number follows file order. In the crown example
**Field 2, 0°** is on axis.

Use Ctrl+Down (Command+Down on Mac) to move from **All** to **F**.
In the [glass trial](#try-another-glass), the two chart names now give
the same 486.1327 nm wavelength and ±1250 µm scale, with different
RMS radii. The reference N-BK7 gives 37.431 µm and the current N-F2
gives 782.604 µm. Each name also gives the number of marks drawn and
the number of detector hits. If no image formed or samples were
unresolved, check the reason in place of a numeric radius.

After **Unpin**, the single chart starts with **Geometric spot.
Trial · S2 N-F2 · Crown singlet · 100 mm**. Export just this design,
switch back to **All**, then reopen the study. The chart should
return to **F** and **782.604 µm**. The name still identifies **S2
N-F2**. The file stores the actual glass and the original project
title. It carries no trial history. A reopened single chart lists up
to three glass surfaces in prescription order and adds an ellipsis
for more. See the [Orca walkthrough](screen-reader.md#u124--identify-the-glass-after-unpinning).

**All** identifies up to three lines by marker. Longer lists give the
count in the chart name and the entries in the legend. For an isolated
line, the marker follows the shared selector. The wavelength in the
chart name comes from that panel's prescription. See the
[Linux checks](screen-reader.md#u84--imaging-study-chart-names) for
coverage and limits.

## Inspect another project

Choose **Open** or **By path** within the study. The shortcuts are
**Ctrl + O** and **Ctrl + Alt + O**. Try [crown.json](../examples/crown.json)
or [achromat.json](../examples/achromat.json). An external
[version 1.1](project-versions.md) project starts at its first field
with all lines selected. Only the two bundled examples carry a shared
selection.

Use **Ctrl + Shift + R** to pin the current result or clear an existing
pin. A pin holds an immutable copy of the computed study even if you
change or reopen its source file. A new project must have [matching
sampling inputs](imaging.md#matching-two-projects). If a setting
differs, the workbench shows the current design alone and names the
first mismatch. Open a compatible study to resume comparison. A failed
or cancelled load keeps the pin for a retry. Returning to the lens
clears the pin. Reopening the study starts at the on-axis crown.

The study is read-only. It never takes over the editable lens's file
handle, checkpoint or Save command. A failed load clears the old
diagram. Use **Retry** after repairing a file or choose another project.
**Cancel** invalidates pending work. An operating-system file read
already in progress can delay the next load. Closing the window still
checks the original lens for unsaved changes.

## I32 · Try different fields

**How much does the edge of the field matter?** In the achromat example,
the +6° spot has an RMS radius of 58.092 µm. Giving that field three times
the weight of another field changes the overall score. The +6° spot
itself stays the same.

1. Start with **Achromat**, **All** and **6°**. Unpin any comparison.
   Choose **Fields…** or press **Ctrl + Shift + F** (Command on macOS).
2. Remove the 0° and +3° rows. Keep −3° at weight 1. Enter **3** in
   the weight cell for +6°. Use **Tab** between cells. **Add field**
   appends a blank angle with weight 1. The selected row number is blue.
3. Choose **Trace copy** or press Enter in a cell. At the original
   95.39 mm detector gap, the overall RMS should read **50.8678 µm**.
   Switch between the [spot](screenshots/field-trial-spot.png) and
   [ray fan](screenshots/field-trial-fan.png) to inspect +6°.
4. Change the second weight to **1** and trace again. The overall RMS
   drops to **42.4305 µm**. Only the relative weights changed.
5. **Export…** writes the results and the modified prescription into
   a new folder. Open **study.json** to recompute the study at the
   saved field and wavelength. Use **current/prescription.json** for a
   [common focus calculation](prescriptions.md#preview-a-detector-change).

![Trying two off-axis fields on a copy of the achromat](screenshots/field-trial-input.png)

An angle in degrees is positive toward +y and must lie strictly between
−90° and +90°. Each field needs a positive finite weight. You can enter
one number per cell, including scientific notation. **Cancel** or
Escape leaves the last complete result in place, even during tracing.
The worker checks the whole list against the spectral and pupil sample
limits. If a check fails, correct the draft and try again.

The original project, editor history and recovery copy remain unchanged.
The new study keeps the wavelength selection, reference line, detector
and ray fan or spot view. A pinned design stays pinned. Different angles,
order or relative weights prevent a shared comparison. In that case
the workbench shows and exports the current design alone. Opening
another study or leaving the workspace discards an unexported trial.

### Check the signs and the weights separately

The [I29 independent calculation](common-focus.md#i29--try-a-focus-before-writing-a-new-prescription)
uses the same achromat with F as the reference and F, d, C weights
of 2, 1, 3. In this second example change +3° to +6° and increase
its field weight from 1 to 3. There are 32 equal-area rings and 16
azimuths per wavelength. All 1,536 area rays per field transmit.

| Field | Weight | Centroid y (mm) | RMS radius (µm) |
| --- | ---: | ---: | ---: |
| −3° | 1 | −5.235142511 | 14.506914367 |
| +6° | 3 | +10.496334379 | 57.540355697 |

At fixed gap, the overall radius is the square root of the weighted
mean of the squared field radii. Each effective weight is the field
weight times its transmitted fraction. Each field uses its own
spectrally weighted centroid. For this case the result is
**50.356549141 µm**, compared with **41.960356875 µm** at equal field
weights. The ideal +6° height, F-line effective focal length times
tan(6°), is **10.516395345 mm**. That separate check catches a change
of reference line even when the measured RMS stays the same.

The [independent skew rays](../tools/test_common_focus.py) and the
[native worker test](../prototypes/workbench/src/study_job.rs) use
absolute tolerances of 10⁻⁹ mm for heights and 10⁻⁸ µm for radii at
this sampling. Run these checks from the repository root.

```sh
python3 -B -m unittest discover -s tools -p test_common_focus.py
cd prototypes/workbench
cargo test --locked field_trial
cargo build --locked
python3 -B smoke-x11.py --study-only
```

The Linux workflow rejects a [90° entry](screenshots/field-trial-invalid.png)
and a zero weight. It then traces the corrected inputs, checks the
complete exported prescription and [reopens the study](screenshots/field-trial-reopened.png).

## I33 · Change spectral weights and the reference line

The plotted wavelength, the weights used in a combined spot and the
reference for distortion are independent settings. You can plot the
red C line while measuring distortion relative to the blue F line.

1. Choose **Achromat**, **6°**, then **C**. The C spot radius is
   **57.43 µm**. **Reference** initially names the d line.
2. Choose **Spectrum…** or press **Ctrl + Shift + L** (Command on
   macOS). Enter weights **2**, **1**, **3** in F, d, C order.
   Select **Use** next to F. Its button now reads **Active**.
   Use Tab to move between controls and Space to select a radio button.
3. **Trace copy** keeps C visible. Check the
   [C plot with the F reference](screenshots/spectrum-trial-c.png).
   The C width stays the same. The overall RMS for the four fields
   changes from 27.6723 to **27.3282 µm**.
4. Export and reopen **study.json**. C, F and the three new weights
   should all be restored. Choose **All** to see the [combined spot
   with an F reference](screenshots/spectrum-trial-f.png).
5. Open **Spectrum…** again and change only the reference to d.
   [Compare the distortion](screenshots/spectrum-trial-d.png).
   The +6° combined spot stays at **57.54 µm**. The centroid distortion
   changes from **−0.1908%** to **−0.1340%**.

![Choosing F as the reference while C remains selected for plotting](screenshots/spectrum-trial-input.png)

This trial keeps the original wavelengths, their order, the fields
and the detector plane. Each weight must be positive and finite.
Multiplying all three weights by two produces the same result and
retains a compatible pin. Changing the reference or the relative
line weights prevents a shared comparison. To keep a copy, export
before opening a different study or returning to the editor.

### Why the distortion changes

At projected field angle θ, the ideal image height is the reference
line’s effective focal length times tan(θ) for this lens in air.
The displayed percentage is 100 × (centroid y / ideal y − 1).
The chief-ray value uses the reference chief’s y in that same ratio.
Both percentages are undefined on axis. At +6°, the weighted centroid
is +10.496334378688 mm in both trials.

| Reference | Ideal y (mm) | Centroid distortion (%) | Reference chief distortion (%) |
| --- | ---: | ---: | ---: |
| F | +10.516395345 | −0.190758956 | −0.061792215 |
| d | +10.510423487 | −0.134048912 | −0.012498912 |

The [independent check](../tools/test_common_focus.py) traces 6,144
area rays through the achromat at the original 95.39 mm gap. It
computes both ideal heights from a separate paraxial transfer.
The [worker tests](../prototypes/workbench/src/study_job.rs)
use absolute tolerances of 10⁻⁹ mm for image heights, 10⁻⁹ percentage
points for distortion and 10⁻⁸ µm for RMS. Axial color is the signed
difference in back focal lengths between F and C. It stays at
−2.0578 × 10⁻⁸ mm (checked to 10⁻¹² mm against the unrounded value).
These are checks of the sampled prescription. They give no estimate
of the manufacturing accuracy of a physical doublet.

Run the I32 checks above with `cargo test --locked spectral_trials`
and `cargo test --locked proportional_weights` for the additional
worker cases. The Linux study test also compares the pixels within
the spot after changing only the reference.

## I36 · Focus a study copy

**Which field pays for a smaller overall spot?** Choose **Achromat**,
**0°** and **All** with no pin. Choose **Focus…** or press **Ctrl +
Shift + P** (Command on macOS). The two values are gaps from the rear
vertex. **Detector z** on the plot includes the preceding 8 mm.

![The two detector choices at the saved achromat gap](screenshots/study-focus-dialog.png)

1. Choose **Minimum RMS**. Press Enter on **Pin & compare**.
   The [two spots share a scale](screenshots/study-focus-trial.png).
   The all-field RMS radius falls from 27.6723 to 22.5446 µm, but
   the on-axis radius grows from **1.026 to 16.172 µm**.
   The [compact view](screenshots/study-focus-compact.png) keeps
   the field and wavelength above the scrolling plots.
2. Open **Focus…** again. The copy already sits at the minimum.
   **Paraxial** places the detector at the back focal length for the
   d line. Press **Compare**. The original stays pinned. The pair
   now reads **27.6723 → 27.2350 µm** overall and **1.026 → 1.375 µm**
   on axis.
3. To compare with another lens, pin it before opening the achromat.
   The arrow above the plots always compares the pin with the current
   copy. If their sampling differs, the workbench explains the mismatch
   and shows only the current result. Unpin to make it your next reference.

Use ↑ and ↓ to switch between available choices. Escape cancels even
while the worker traces. The starting study stays available if the
copy fails. A [dark sampled image](screenshots/study-focus-dark.png)
or an unresolved area ray prevents a weighted comparison. A missing
paraxial focus can still leave an RMS minimum available. Read the
[focus checks](common-focus.md#i35--read-both-focus-choices-from-the-same-trace)
and [rim warning](#i28--check-the-rim-when-the-spot-reports-100)
before trusting a partly clipped pupil. A sampled minimum depends on
the pupil grid.

### Try an edge-weighted detector

Choose **Achromat** again and unpin. In **Fields…** keep only −3°
and +6°, with weights **1** and **3**. In **Spectrum…** give F, d
and C weights **2**, **1** and **3**. Use F as the reference.
Select **+6°**, **C** and **Ray fan**. The plot now follows C.
The [paraxial trial](screenshots/study-focus-paraxial-fan.png) still
uses F. The weighted minimum includes all three lines and both fields,
with each field measured about its own combined centroid.

| Choice | Rear gap (mm) | Overall RMS (µm) | −3° RMS (µm) | +6° RMS (µm) |
| --- | ---: | ---: | ---: | ---: |
| Saved | 95.390000 | 50.3565 | 14.507 | 57.540 |
| Paraxial F | 95.418576 | 51.2347 | 15.396 | 58.489 |
| Minimum RMS | 94.189363 | 26.1447 | 30.935 | 24.339 |

Choose **Spot**, then **Focus… → Minimum RMS → Compare**. At +6°
the [C radius](screenshots/study-focus-weighted-c.png) falls from
57.430 to 24.207 µm. Choose **Export…** and open the new
`study.json`. The workbench recomputes both prescriptions with the
detector gaps, reference line and selection intact. Choose **All**
and **−3°** to see the cost at the opposite field. To check the
unselected lines, [replay the two exports](trace-evidence.md#i38--replay-the-refocused-achromat)
with the independent tracer.

![At minus three degrees the focused copy has the larger spot](screenshots/study-focus-weighted-minus.png)

The [native Linux test](../prototypes/workbench/smoke-x11.py)
checks the embedded prescriptions and both summaries against
[independent projections](common-focus.md#i29--try-a-focus-before-writing-a-new-prescription)
to 10⁻⁹ mm in gap and 10⁻⁸ µm in overall and individual field RMS.
Run the I32 commands with `cargo test --release --locked -- study:: study_job::`
for the additional worker, cancellation and layout checks.
The [macOS probe](../prototypes/workbench/macos/README.md) exercises
the shortcut, cancellation, both choices and reloading the example.

## I37 · Follow the chief ray

Choose **Ray fan** in the [reopened pair](#try-an-edge-weighted-detector).
The curves change with detector position. At +6° with C selected,
**Chief angle** stays at **+5.946721°** above both plots. It gives
the direction of the ray through the stop center as it leaves the
lens. A positive angle points toward +y as z increases. Both fans
cross zero at the center because each measures departures from its
own chief.

![The reopened C-line fans at +6° show equal chief angles despite different detector positions](screenshots/chief-reopened.png)

Hold **Ctrl** (Command on macOS) and press **Left** to inspect
[−3°](screenshots/chief-negative.png). The chief angle is now
**−2.973668°**. The change of detector z from 103.39 to 102.189363 mm
moves the C-line chief down 125.063 µm at +6° and up 62.369 µm at −3°.
The [angle calculation](imaging.md#i37--chief-angle-in-image-space)
explains why the shifts have opposite signs.

* Choose one wavelength with **Ctrl + Up** or **Ctrl + Down**.
  A multi-line overlay has no single chief angle. A blocked or
  unresolved chief reads **unavailable**. **0°** is a measurement.
* To compare different lenses, pin the crown and select the achromat.
  At +6° in F the [compact view](screenshots/chief-compact.png) shows
  +5.857672° and +5.949292°. Equal detector positions alone imply
  nothing about the directions.
* To check an angle from the exported files, compare the **same**
  lens, field and wavelength at two distinct detector positions.
  In the two `summary.json` files read `sensor_z_m` and the y component
  of `fields[i].lines[j].chief_m`. Sort by increasing z, then take
  atan2 of the change in y and change in z, in that order. For the
  two-field example above, i = 1 and j = 2 select +6° and C.
  The [study files](study-export.md) keep the existing format.

## Try another glass

1. Start with **Crown**, **0°**, **All**. Choose **Glass…** or press
   **Ctrl + Shift + G**. The highlighted row reads **S2 N-BK7 → N-F2**.
   S2 is the front refracting surface after the aperture. The new
   glass fills the gap immediately following this surface.
2. Press **Escape** to leave the result alone, or **Pin & compare**
   to trace the copy. The selected field and wavelength carry over.
   The original goes on the left once the new trace succeeds. A
   different pinned reference stays in place until you choose **Unpin**.

![Choose N-F2 after the front surface of the crown singlet](screenshots/glass-choice.png)

3. Compare the two RMS radii. At the **same** detector the on-axis
   polychromatic radius increases from **20.856 µm** to **714.137 µm**.
   The substituted lens focuses closer to the rear surface. This
   comparison includes defocus. The spoke pattern comes from sampling
   the stop at 16 azimuths. The [fixed-detector reference](glass.md#fixed-detector-check)
   also gives best gaps and the separate field-weighted result.
4. Cycle the spectrum with **Ctrl + Down**. The N-F2 trial gives
   **782.604 µm** at F, **700.93 µm** at d and **667.001 µm** at C.
   A fourth press returns to **All**.
5. [Export](#export-a-comparison) while both roles are displayed.
   [Reopen](#reopen-a-study) the resulting `study.json`. Both projects
   retain their original title. The headings identify the differing
   glass and surface from the embedded prescriptions.

![On-axis results for N-BK7 and N-F2 on a shared ±1250 µm scale](screenshots/glass-comparison.png)

**Unpin** keeps the current design. To try the second glass in
**Achromat**, select that example, open **Glass…** and choose the
**S3** cement row with the pointer or **Down**. Press **Enter**.
Both glass regions now use N-BK7, so the cement interface has no
refractive power. Its aperture still applies. The on-axis RMS changes
from **1.026 µm** to **783.004 µm**. Scroll for metrics in a short window.

![The surface and both glass names fit even at 510 × 570](screenshots/glass-compact.png)

The two [catalog records](glass.md) represent 293 K. The entire
spectrum must fit the new glass range. For example, set the first
wavelength in a separate copy of `examples/crown.json` to 350 nm.
The original traces with N-BK7. Trying N-F2 leaves the original
available. **Cancel** returns to it. The trial never writes to the
source or changes the editable lens.

![The failed N-F2 trial identifies the 350 nm line and its allowed range](screenshots/glass-unsupported.png)

## Export a comparison

1. Pin **Crown**, choose **Achromat**, then select **6°** and **F**.
   Choose **Export…** or press **Ctrl + Shift + E** (Command on Mac).
2. Check the designs listed in the dialog. A linked pair exports both
   roles. If only **Current** appears, the export contains one design.
   This includes a mismatched pin or a pin awaiting a second project.
3. Type a new folder name under an existing directory. Relative paths
   start in the working directory. **Choose parent…** fills in the
   directory and keeps the last part of a typed name. With an empty
   field it suggests `Meridian study`. Check the path, then click
   **Export** or press Enter.
4. Wait for **Study exported**. Choose **Done** to return to the pair.
   In **metrics.csv**, find field 3 and line 0. The reference and
   current RMS radii should round to 89.363 and 56.981 µm. The table
   uses metres. See [the format and CLI replay](study-export.md)
   for all 32 rows and 12,816 launch records.

![The export dialog lists both designs before a path is entered](screenshots/study-export-entry.png)

An existing folder stays untouched. Correct the path and retry in the
same dialog. **Cancel** or Escape requests cancellation during writing.
Wait for the result before closing. A write that has already completed
can still report success. Export uses the inputs you inspected.
Reload a changed source file to include its new values.
Spectral projects are read-only.

## Reopen a study

1. After [exporting the pair](#export-a-comparison), choose **Unpin**
   and change the field or wavelength. You can also close the workbench
   and start another session.
2. Within **File → Crown and achromat examples**, choose **Open…** or **By path…**
   and select **study.json** in your export. Use the study's Open
   command, separate from the lens editor. Only this one file is needed.
   You can move it or give it a different name.
3. Wait for **Recomputed from embedded prescriptions**. The workbench
   traces both designs again and restores the +6° field and F line.
   The reference crown should appear at left with its wider spot.
   Check the RMS radii and the ±200 µm scale.
4. Switch to **Ray fan**, export to a second folder and reopen the two
   records in turn. Both keep +6° F and the detector at z = 103.39 mm.
   The second restores 21 departures per lens on a shared ±250 µm scale.
   Choose **Back to editor** to return to your original edit.

![Recomputed crown and achromat comparison at the saved field and wavelength](screenshots/study-reopen-pair.png)

![Reopened F-line fans at +6° with each detector and chief angle shown](screenshots/study-reopen-fan.png)

A saved pair replaces the previous pin and current design together.
A saved single replaces the current design and clears any previous pin.
If the file is invalid or cancelled, the previous pin remains available.
No partial pair appears. Choose a different file or use **Retry** after
repairing an invalid record.

The workbench reads the prescriptions inside the record. It ignores the
CSV files, summaries and original project locations. A different software
or glass revision can change the recomputed results. Keep the full
[export](study-export.md) when you need the numbers from the original run.
