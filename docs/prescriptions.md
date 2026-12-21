# Trace and refocus a saved design

Run the following commands from a checkout with the [build prerequisites](../README.md).
Each analysis needs a new output directory whose parent already exists.

```sh
cargo run --locked -- validate examples/singlet.json
cargo run --locked -- analyze examples/singlet.json --out focus-run
cargo run --locked -- analyze focus-run/refocused.json --out check-focus
```

The first command writes a validated copy to standard output. Avoid redirecting
the output onto the input path because the shell truncates files before launch.
The second command traces 2,048 rays. Expect a 39.262813 µm RMS radius at
49.152542 mm behind the rear vertex. The final command verifies the exported
copy at 48.625408 mm. Both its current and minimum RMS should be 13.108176 µm.
These numbers come from the discrete pupil. The [independent comparison](validation.md)
explains the difference from the dense-pupil estimate.

Try editing a copy of [the example](../examples/singlet.json). Change the front
semi-diameter from 10 to 4 mm. The 10 mm beam now loses its outer annuli.
82 of the 128 equal-area rings pass, so the flux is 64.0625% versus the
continuous area ratio of 64%. Restore the original aperture, then reduce
the front radius to 8 mm. Validation identifies `row 1, shape.radius`.
A sphere of this radius cannot cover a 10 mm semi-diameter. Increase the
radius or reduce the aperture. No analysis is exported on validation failure.

## Preview a finite object

Try a point **100 mm** before the [singlet](../examples/singlet.json)
and **5 mm** above its axis. The saved detector is near the focus for
collimated light. It is far too close for this object.

```sh
cargo run --release --locked -- point-source examples/singlet.json --distance-mm 100 --height-mm 5 --radius-mm 5
```

The preview prints to the terminal. It leaves the file, the editor and
the usual `analyze` and `focus` commands on their saved illumination.
Use a version 1.0 file with one wavelength. Supply all three lengths
in **mm**, even for files in metres or micrometres. The height is
signed y at x = 0. Distance and radius must be positive. Radius
selects a disk projected onto the **first surface**, within its
clear aperture. All later apertures still act on the rays.

* At 1 W/sr, all 2,048 samples transmit about **7.771322 mW**.
  The paraxial image is inverted at a rear gap of 100 mm.
* The saved detector at 49.152542 mm sees a centroid at y = −2.532005 mm
  and an RMS radius of 1,754.971 µm. Best RMS on this grid is **20.391 µm
  at 97.899687 mm**. Each radius is measured about its own centroid.
* Change height to −5 mm. The centroid changes sign. Change distance
  to 25 mm and height to 0. The paraxial image is virtual at
  −57.894737 mm. Only the physical detector has a measured spot.
  At the front focal distance, 49.152542372881356 mm, the paraxial
  gap is unresolved. The finite-aperture trace can still succeed.

Check the [sampling error and power calculation](point-source.md#i41--check-the-saved-detector)
before interpreting the last digits. No transmitted samples means no
measured spot or best focus. A numerical failure, grazing ray or unresolved critical angle stops
the preview and prints a diagnostic to standard error.

## Preview a detector change

Start with the [achromat](../examples/achromat.json). The first two
commands only print a comparison. The third writes a new prescription.
The last command independently traces the new file and exports it.

```sh
cargo run --locked -- focus examples/achromat.json --criterion rms
cargo run --locked -- focus examples/achromat.json --criterion paraxial
cargo run --locked -- focus examples/achromat.json --criterion rms --out focused.json
cargo run --locked -- analyze focused.json --out focused-run
```

* **rms** minimizes the sampled RMS radius about each field's own
  centroid, using field weights and transmitted spectral energy.
  The combined radius falls from 27.672 to 22.545 µm at a rear gap of
  94.938860 mm. The on-axis radius grows from 1.026 to 16.172 µm.
* **paraxial** sets the rear gap to the back focal length of the
  reference wavelength, here 587.5618 nm. The radius at 95.368450 mm
  is 27.235 µm. The reported radii still include all wavelengths.

[The equations and a two-field example](common-focus.md#i29--try-a-focus-before-writing-a-new-prescription)
explain why these criteria differ. Version 1.0 uses the on-axis launch
disk and constant indices. With either format, read the per-field rows
from saved to proposed. A dark field carries no weight and has no
reported radius. A fully dark image, unresolved area rays or an
unavailable focus for the selected criterion stop the command.
Check any failed fan probes before trusting a sampled minimum.
An [unpowered plate](common-focus.md#i30--when-every-spot-translates-without-changing-size)
can give the same spot size everywhere.

On Linux and macOS, `--out` requires a new file in an existing directory.
The command changes only the last gap in the validated prescription,
keeping its original unit. It recompiles the candidate and traces the
actual stored gap before saving. Existing destinations, including the
input, are refused. File formatting can change. Printed digits allow
numerical comparisons and do not imply physical precision.
[Compare the two files in the workbench](imaging-study.md#i31--compare-two-detector-positions-for-the-same-lens)
to see the change at 0° and 6° with a shared scale.

## Comparing fields and wavelengths in prescription 1.1

```sh
cargo run --locked -- analyze examples/crown.json --out crown-run
cargo run --locked -- analyze examples/achromat.json --out doublet-run
```

Use [the two 100 mm examples](achromat.md) to compare geometric blur at a
shared detector position. Both use [pinned glass records](glass.md) at 293 K
and an incident air index of 1. Every v1.0 input below remains supported.
For version 1.1, set `schema.minor` to 1 and make these changes together.

* Use `object.kind` of `infinite_fields`. The specified beam diameter
  illuminates a disk in the transverse projection of the named stop.
  It cannot exceed the clear diameter of that stop. This quadrature is
  uniform in stop area. It does not model pupil distortion in radiometry.
* Set `imaging.fields` to an ordered array of objects with `angle_deg`
  strictly between −90 and 90 and a positive `weight`. Light at a positive
  field travels toward +y. `imaging.reference_line` is a zero-based
  wavelength index for the [distortion reference](imaging.md).
* A surface medium may use `kind` of `glass` with the exact `name` and
  `source_sha256` of a record. Loading rejects unknown data, changed
  hashes and wavelengths beyond the record's range. Each spectral line
  has its own immutable index table. `constant` media remain available.
* Limit a request to 4,096 field and wavelength combinations, 1,048,576
  weighted rays total and 1,048,576 surface and wavelength pairs. Weights
  must have finite positive sums with representable normalized contributions.

### I34 · Check the smallest ray weight

For version 1.1 the compiler and tracer both use compensated binary64
sums in file order, separately for fields and lines. For field weight
`f`, line weight `c`, totals `F`, `C` and `N = rings × azimuths`, compute
`((f / F) × (c / C)) / N`. Every result must be normal, at least
2⁻¹⁰²². A diagnostic names the first affected field and line, counting
from one. Check the relative weights on both axes. Changing all the
weights by the same factor leaves their ratios unchanged. Version 1.0
retains its ordinary wavelength sum.

To reproduce, copy the achromat, keep the +6° field at weight 1, set
`reference_line` to 0 and append 520 nm after F, d and C. Use weights
1, 2⁻⁵³, 2⁻⁵³ and 512 × 2⁻¹⁰²². At 32 × 16 the two half-ulp additions
round away separately in a plain sum. Compensation gives 1 + 2⁻⁵².
The last ray weight rounds to the largest subnormal. Both `validate`
and `analyze` reject field 1 and line 4 before tracing.

For a successful boundary case add a −3° field of weight 2⁻⁵⁰⁶ and
change the fourth line weight to the next binary64 number above 2⁻⁵⁰⁷.
The faintest ray now weighs exactly 2⁻¹⁰²². The all-field RMS agrees
with the dominant +6° F line from the [independent skew trace](achromat.md)
at 56.981042315 µm within 10⁻⁸ µm. One step down on that line fails at
field 2 and line 4. Run `cargo test --locked -p meridian-project --test imaging_weights`
for both boundaries, sum overflow and the legacy rule.

Normal input weights alone cannot guarantee a resolved focus. With the
original single field, raising only the last weight by one representable
step passes the weight check. The first 520 nm ray still has a nonzero
[weighted covariance product below the normal range](spot.md#covariance-at-very-small-scales).
The analysis reports a numerical error and withholds the result.

### Read a multi-field analysis

A 1.1 analysis exports a complete `prescription.json`, a
`meridian-imaging-1` summary and a detector table. The saved detector stays
fixed. Diagnostic best gaps are reported separately for each field and line
and for all wavelengths together. No per-line refocus is applied. Inspect
`summary.json` for the wavelength-dependent matrix, axial color, field
weights, throughput, signed distortion, enclosed energy, tangential and
sagittal gaps and line-specific fans. The top-level RMS is the square root
of the mean of each field's squared combined RMS, weighted by that field's
weight times its transmitted fraction.

`rays.csv` is ordered by zero-based field and line, then by ray ID.
Rows of kind `area` sample the disk. One `chief` row and 21 `fan` rows
carry zero weight. The fan follows stop y from −R to +R and reports
signed detector departure from the same line's chief. Unavailable data
stay empty. A failed [stop aim](field.md) has an `aim_` status distinct
from clipping along a successfully aimed path. An unresolved area sample
suppresses the affected combined metrics. Use the v1.0 workflow for full
interaction paths of an on-axis, constant-index design.

## Diagnose an unresolved ray

Run these commands with new output directories. Both examples
deliberately put a positive-weight sample [near tangency](batch.md#i43--why-one-uncertain-ring-can-change-best-focus).

```sh
cargo run --locked -- analyze data/validation/grazing-lens.json --out lens-diagnostics
cargo run --locked -- analyze data/validation/grazing-study.json --out study-diagnostics
```

* The lens has 4 confirmed transmissions, 4 grazing rays and 16 misses.
  In `summary.json`, `spot.unresolved_count` is 4 and
  `spot.unresolved_flux` is 4/24. Both spots are null. There is no
  `refocused.json`. Inspect `rays.csv` and `paths.csv` for the
  affected surface. A grazing endpoint can be a double-root estimate.
* The study retains the on-axis result. At +30°, 19/24 of the
  sampled weight transmits and 1/24 is unresolved. The affected
  line, combined spot and field-weighted RMS are unavailable.
  Independent chief and fan coordinates can still be inspected.
  The same line in an exported workbench study has status
  `unresolved` and blank image metrics in `metrics.csv`.
* Neither example supports a focus trial. In the [editor](focus-curve.md#i43--recover-from-an-unresolved-ray)
  an edit can restore a valid result. Compare nearby spacings and
  refine the sampling before interpreting the power.

At the [critical angle](batch.md#i44--a-ring-at-the-critical-angle)
the hit is known but the exit direction is uncertain. In the
[critical lens](../data/validation/critical-angle.json), inspect IDs
16–31 for `critical_angle` at `rear`. The matching
[study](../data/validation/critical-study.json) also reports two
zero-weight fan probes at ±4 mm. Confirmed transmission and
unresolved power each account for 16 of 96 equal weights. In the
editor, change the front index to 1.49999999 to see 32 rays
transmitted. Undo restores the warning.

The project conservatively treats all `grazing` statuses as
unresolved when computing image metrics, including an axial
contact. The status alone cannot distinguish an exact tangent
from an uncertain hit. The same rule covers `critical_angle`, `numerical`,
`invalid_input` and failed aiming. A resolved clip, miss or total
internal reflection still contributes zero transmitted power.
A fully resolved dark sample set has zero unresolved flux.

## Prescription 1.0

Every field of the example is required. Version 1.0 accepts only its known
keys, tags and version numbers. Files are UTF-8 JSON. A validated copy
preserves binary64 values, identifiers, source, units and weights. Formatting
and member order can change. Both source and formatted files must fit 8 MiB.

| Field | Meaning and supported limits |
| --- | --- |
| `schema`, `name`, `source` | Integer major 1 and minor 0. Nonempty project name and origin. The example is synthetic. |
| `coordinates` | `right_handed_positive_z`. Light starts in air at n = 1. The first vertex sets z = 0. |
| `units` | Length in `m`, `mm` or `um`. Wavelength in `m`, `um` or `nm`. All computation uses metres. |
| `object` | `collimated_on_axis` with a positive beam diameter and a launch plane before every optical cap. |
| `wavelengths` | One or more positive values and relative weights with finite sum. Constant indices give identical geometric paths and normalized metrics for every line. |
| `surfaces` | 1 to 4,096 ordered interfaces. Unique IDs of 1–64 ASCII letters, digits, underscores or hyphens, starting with a letter. Row numbers start at 1. |
| `shape` | `{"kind":"plane"}` or `{"kind":"sphere","radius":50}`. Positive places the center toward +z. Radius magnitude must cover the positive clear semi-diameter. |
| `medium` and `gap` | Positive `constant` index and positive axial vertex spacing **after** the interface. Caps must stay separated across their common apertures. |
| `stop` | Stable ID of a limiting interface. All apertures are tested. The user specifies the illuminated beam directly. A stop designation alone does not aim rays. |
| `sensor` | Unbounded plane with its own unique ID. The last gap is measured from the rear vertex. The sensor must clear every cap, including the unsampled rim. |
| `analysis` | `equal_area`, one or more rings, at least three azimuths and at most 1,048,576 launches. |

## Reading a 1.0 export

Use a bundle only after a successful command and a complete, readable
`summary.json`. Interruptions can leave a partial directory. Export writes
only into a newly created directory. Keep the original project for editing.

* `prescription.json` is the exact validated input in source units. If a
  unique forward minimum clears the optics, `refocused.json` changes only
  the final gap. The original bundle's ray coordinates still refer to its
  original plane.
* `summary.json` gives the job revision, CPU precision, [first-order data](first-order.md),
  [weighted spot data](spot.md), sampling, units, total and transmitted weights,
  and first failures by surface. The CLI starts a fresh document at revision 1.
  Use the included prescription to identify the design. Afocal focal data,
  undefined spots and unavailable optima are JSON null.
* `spot.transmitted_rings` counts the distinct launch radii of confirmed
  transmitted rays. `spot.sampling_warning` is text when a resolved trace
  has [only one such radius](spot.md#u150--when-one-radius-predicts-zero-blur).
  Otherwise it is null. Check unresolved rays separately. A null warning
  provides no estimate of sampling error.
* `rays.csv` has one row per launch, ordered by zero-based ring then azimuth.
  Units are metres and unit direction cosines. Launch direction is +z. A failed
  ray retains its ID, weight, launch, reason and first failing surface ID.
  Its missing exit and detector coordinates are empty.
* `paths.csv` gives the [ordered interface hits](batch.md) for each ray.
  z is absolute from the first vertex. A clip, grazing hit, critical angle or total internal
  reflection has a terminal point without outgoing direction. A miss has no
  hit. A large bundle can occupy significant disk space, proportional to
  launches times surfaces. Reduce sampling for initial diagnostics.

The engine follows forward transmission only. No Fresnel loss, absorption,
diffraction, polarization or manufacturing uncertainty enters these values.
