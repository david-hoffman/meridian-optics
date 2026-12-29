# Reproduce the signed ray differences

Use the [v1 archive](../data/validation/v1) to locate the first
disagreement between the scalar CPU and the independent calculation.
A small difference at the detector can conceal a much larger error at
a previous interface. Start with the launch, follow each physical hit
and compare the detector only if the ray transmitted.

## I05 · Independent validation of the imaging beta

**Accepted for the two M3 designs and five loss controls.** The
[Python tracer](../tools/achromat_reference.py) qualifies as a second
implementation. Independent review traced how each solver obtains its
answers. Rust uses SI coordinates, vertex-relative quadratics, vector
Snell refraction and centered exit-slope moments. Python reconstructs
the radii, evaluates dispersion with decimal arithmetic, works in mm,
intersects by closest approach, turns through signed angles and fits
variances at three detector planes. It generates the reference before
Rust runs. Shared inputs include the [glass coefficients](glass.md),
pupil sampling and sign conventions.

| Replay on Debian 13 | What was compared | Largest absolute difference |
| --- | --- | --- |
| I16 · [v1](../data/validation/v1) | 13,006 ray records, including 190 controls, and 45,062 surface hits | 2.602 × 10⁻¹⁷ m at stop, detector or fan |
| [I20 and I22](#i20--check-the-desktop-comparison) | 12,816 rays, 32 metric rows, focus and distortion | 6.939 × 10⁻¹⁷ m in lengths and 2.503 × 10⁻¹³ percentage points |
| [I38](#i38--replay-the-refocused-achromat) | 6,408 rays and 16 rows across two detector positions | 2.949 × 10⁻¹⁷ m in rays, 6.939 × 10⁻¹⁷ m in metrics and 3.030 × 10⁻¹³ percentage points |

The on-axis, ±3° and +6° bundles include meridional probes and skew
area rays at F, d and C. All outcomes and missing values agreed.
The [loss controls](#loss-controls) distinguish physical clipping and
total internal reflection from missed and singular aims. The two-field
I38 optimum at **94.189363 mm** reduces weighted RMS from **50.357 to
26.145 µm**, while the −3° spot grows. The reference and current
detectors therefore have to be compared field by field.

A separate reviewer also solved the implicit spheres by Newton iteration
in z at 55 decimal digits. Across each surface, conserve the tangential
part of optical momentum `p = nD`, then choose the forward normal
component with the required transmitted index. The largest signed
v1 minus review detector residual by magnitude was **−1.497 × 10⁻¹⁷ m**
in y for the +6° achromat F area ray 443. Repeating at 72 digits agreed
at the precision shown. The versioned inputs and budgets remain unchanged.

## Run locally

From the repository root, run `cargo fetch --locked` once. The remaining
steps use the Rust toolchain and Python standard library offline.

```sh
python3 -B tools/trace_evidence.py
```

This verifies the archive, recalculates the reference, runs seven fresh
CLI analyses and collects the full CPU paths with the [test-only
probe](../crates/meridian-project/tests/trace_paths.rs). The probe uses
the actual aimed launch and checks equality with the original outcome.
It is also exercised through `make check`. To inspect the independent
calculation alone, use a new directory.

```sh
python3 -B tools/trace_reference.py new-reference
```

The Python calculation constructs both original designs from the
[achromat equations](achromat.md). It uses decimal dispersion, closest
approach to each sphere and angular refraction in the incidence plane.
The reference generator never reads the CPU output. Both calculations
share the [glass data](glass.md). Their agreement tests the algorithms
on these cases. It cannot certify material measurements, production
tolerances or convergence on a new design.

## I20 · Check the desktop comparison

Open Crown, pin it, choose Achromat and select +6° and F.
The plots show RMS radii of **89.363 µm** and **56.981 µm**.
The exported [study](study-export.md) also includes the d and C
lines and the other three fields. Test the two examples at the
shared detector z = 103.39 mm with the original sampling.

From the repository root after the locked fetch, run

```sh
python3 -B tools/test_desktop_pair.py -v
```

An opt-in Rust integration test calls the workbench’s export function
in a temporary directory. The Python tests try a duplicate ray ID,
a changed detector coordinate and incorrect combined and individual
results, including values outside the selected F line. Run the same
checks on the two actual desktop exports with
[Linux X11](../prototypes/workbench/README.md) or the
[Mac probe](../prototypes/workbench/macos/README.md#u82--verify-three-study-exports).
The Linux study walkthrough also checks the re-export after reopening.

* The [pair verifier](../tools/desktop_pair.py) checks the two embedded
  and standalone designs against the archived example digests. It
  checks the glass table and the uncompressed v1 reference before
  comparing 2 × 4 × 3 groups of 512 area samples, one chief and
  21 fan samples. Compare every key in order, weight, outcome,
  failed surface and signed target, detector and fan coordinates.
* For spot sizes in the [32 metrics rows](../tools/pair_metrics.py),
  use only reference area hits. Within each field compute a separate
  centroid for each line and a joint centroid for the combined
  spectrum. Use F, d and C weights 1, 2 and 1. Compute RMS about
  the corresponding centroid. The line shift is its centroid y
  minus the joint centroid y. EE50 and EE80 use the first radius
  reaching the requested weighted fraction. Combine the four field
  variances with weights 1, 2, 1 and 1 before taking the square root.
* Compare the CSV and JSON values with these results within
  10⁻¹² m absolute error. Require full transmission and zero
  unresolved flux. A single plane of detector coordinates cannot
  establish the ray slopes or ideal image height. Use I22 below
  to check the remaining columns.

On Debian 13 the X11 export, re-export and Linux control of the
Mac probe gave a maximum ray difference of 2.602 × 10⁻¹⁷ m and
a maximum spot metric difference of 2.429 × 10⁻¹⁷ m. Flattening
the spectral weights changes the on-axis Crown RMS from 20.855576
to 24.002713 µm. The verifier rejected that change even with +6° F
on screen. The full seven-case archive and physical path checks
still run separately.

## I22 · Check projected focus and distortion

The same command checks the digest of the [independent tracer](../tools/achromat_reference.py)
against the v1 manifest and traces both designs again. Use 32 rings
and 16 azimuths, excluding the chief and fan from spot statistics.
The field weights, spectral weights and glass table are unchanged.

* Project each bundle to z = 102.39, 103.39 and 104.39 mm. Recenter
  at each plane and fit a quadratic to each variance. The y minimum
  gives tangential focus, the x minimum gives sagittal focus and
  the minimum of their sum gives best radial focus. Evaluate RMS
  again there. Report gaps from the rear vertex, at 5 mm for Crown
  and 8 mm for Achromat. Check distances to 10⁻¹² m.
* Use the signed ideal height h = EFL(d) tan θ for all three lines
  and their mixture. Compute EFL from the lens. The rounded 100 mm
  in the example title lacks the necessary precision.
  Compare 100(y/h − 1) within 10⁻⁹ percentage points. The field
  summary uses the d-line chief ray. The individual and combined
  metrics use their respective centroids at the fixed detector.
  For θ = 0, require null in the summary and an empty CSV cell.

At +6° on the Achromat d line the tangential and sagittal gaps are
93.330754 and 94.423729 mm. Chief distortion is −0.012499% and
centroid distortion is −0.135448%. Interchanging the axes or using
the chief value for the centroid now fails even if both files agree.
The [installed Debian pair](debian-pilot.md#i21--reopen-a-spectral-pair-after-rollback)
gave maximum differences of 6.939 × 10⁻¹⁷ m across the expanded
length checks and 2.503 × 10⁻¹³ percentage points for distortion.
These bounds describe the two examples at this sampling.

## I38 · Replay the refocused achromat

In the [two-field trial](imaging-study.md#try-an-edge-weighted-detector),
reducing the weighted spot size makes the −3° spot more than twice
as large. Compare the two *individual* fields on each detector.

| Gap (mm) | Field | Combined RMS (µm) | Combined distortion (%) | C fan at +2.5 mm (µm) |
| ---: | ---: | ---: | ---: | ---: |
| 95.39 | −3° | 14.506914 | −0.164255 | −7.560403 |
| 95.39 | +6° | 57.540356 | −0.190759 | −60.772295 |
| 94.189363124199 | −3° | 30.934854 | −1.351823 | +22.547904 |
| 94.189363124199 | +6° | 24.339358 | −1.378131 | −29.967781 |

Run the [checker](../tools/focus_pair.py) from the repository root.
The second command checks an existing export from this exact recipe.
It reads only fixed filenames. Use a local copy of the public example.

```sh
python3 -B tools/test_focus_pair.py -v
python3 -B tools/focus_pair.py "Focused pair"
```

For the native test run `smoke-x11.py --study-only` as described in
the [workbench guide](../prototypes/workbench/README.md). It selects
+6° C, pins the saved achromat, changes the detector gap on a copy,
exports the pair, reopens it and exports to a new folder. It verifies
both exports and checks that the original files and modification
times stay intact. The [Rust fixture](../crates/meridian-project/tests/study_export.rs)
uses the same focus and export path without a desktop.

### Reference and weights

The [versioned recipe](../data/validation/focus-v1.json) fixes the
v1 manifest and the current variance and comparison helpers by digest.
The [original tracer](../tools/achromat_reference.py), stop generator,
glass coefficients and sample lens are checked against v1 itself.
The archived ray order is unchanged. Fields 0 and 3 of the saved
achromat become fields 0 and 1. Each detector has two fields and
three lines. For each of the six groups, trace 512 equal-area samples,
the chief and 21 fan rays. The last 22 have zero area weight.
Check all 3,204 reference rays against the archive before accepting
the pair. The other plane needs fresh projections.

1. For each exit ray with intercept (x₀, y₀, z₀), use slopes
   (dₓ/d_z, dᵧ/d_z). Propagate to z by adding (z − z₀) times
   the slope to each transverse intercept. All reference geometry
   uses mm. Convert the reference lengths to SI units before
   comparing with the export. Keep the sign of the fan departure y − y_chief for
   its own wavelength. A reversal occurs for C at −3° in the table.
2. At each z, use spectral weights F, d, C = 2, 1, 3 and one
   weighted centroid per field. Let V(z) be the sum of the two
   centered mean square radii with field weights 1 and 3. The
   all-field RMS is √(V/4). Evaluate V at 103.39 mm and ±1 mm
   around it. Its [quadratic minimum](common-focus.md) is at
   z = 102.189363124199 mm. Subtract the 8 mm rear vertex.
   The all-field RMS falls from 50.356549 to 26.144685 µm.
3. Use separate x and y variances for sagittal and tangential focus.
   For EE50 and EE80 take the first radius reaching the requested
   cumulative weight, including equality. For each line the distances
   use its own centroid. For the mixture count each hit with its
   integer spectral multiplicity about the common center.
4. For both planes use EFL(F) tan θ as the signed ideal height.
   The field chief distortion at +6° moves from −0.061792% to
   −1.251532%. The table uses combined centroid distortion. The
   optimum gaps are independent of detector location. Recompute the
   chief and centroid positions at each z before evaluating distortion.

### Reproduction limits

The [I16 limits](#acceptance-limits) of 10⁻¹² m on signed lengths
and the I22 limit of 10⁻⁹ percentage points on distortion cover the
independent binary64 surface calculations, subtracting nearby
intercepts and the three-plane fit. On Debian 13 the initial and
reopened release exports each gave maximum absolute differences of
2.949 × 10⁻¹⁷ m across 6,408 rays, 6.939 × 10⁻¹⁷ m across lengths
in the 16 metric rows and summaries, and 3.030 × 10⁻¹³ percentage
points for distortion. The tests reject stale coordinates in a hidden
line, a flipped fan in either file, a role exchange, missing or extra
probes and the wrong reference. Substituting the saved −3° centroid
distortion in *both* current files fails by 1.187568 percentage points.

This comparison is specific to the two clear fields at 32 × 16.
It checks the export and geometric fit. Clipping, other designs,
and diffraction require separate evidence.

## Read a record

The key is `case, field, line, kind, ray_id`. Indices start at zero.
Ray IDs run across all three kinds within a field and line. The tables
are ASCII CSV with LF endings. Use `gzip -dc` to read a compressed table.
All differences are **CPU minus independent reference**.

* [reference.csv.gz](../data/validation/v1/reference.csv.gz) lists
  13,006 targets and weights, outcomes, first failed surfaces and
  detector coordinates. For a transmitted fan ray the transverse
  departure is its detector y minus the same bundle's chief y, when
  both exist. An empty cell is unavailable.
* [differences.csv.gz](../data/validation/v1/differences.csv.gz) has
  52,310 signed differences in metres and 12,720 blank cells. Columns
  cover stop targets, detector coordinates and fan departure.
* [paths.csv.gz](../data/validation/v1/paths.csv.gz) adds a node,
  status and failed surface to each key. It records signed differences
  in position (metres) and unit direction (dimensionless). Of 58,068
  rows, 12,952 are launches and 45,062 are surface hits. A terminal
  clip or total internal reflection retains the hit with no outgoing
  direction. The 54 remaining rows record failed aiming attempts
  with no physical launch, hit or direction.
* [manifest.json](../data/validation/v1/manifest.json) identifies the
  recording checkout, profiles, tools, host and SHA-256 digests. Each
  summary gives the number of defined values, their RMS difference,
  maximum absolute difference and the first key and signed difference
  attaining it. Path summaries group the components of each vector.

For example, find `achromat,3,1,area,284`. This +6° d-line ray
transmits with reference detector y = 0.010565892078072642 m. Its
signed y difference is +2.6020852139652106 × 10⁻¹⁷ m, the largest
absolute stop, detector or fan difference in the recorded run. The
largest path position difference is +4.004 × 10⁻¹⁵ m at the y launch
of `blocked,0,0,fan,17`. The largest unit-vector difference is
−4.441 × 10⁻¹⁶ in the rear y component of `tir,0,0,fan,19`.
These are observed differences on the [recording revision](https://github.com/david-hoffman/meridian-optics/commit/1fce3dab737bb4526f79005906419c70ac94fdd7).

## Acceptance limits

Require the complete ordered keys, sample weights, node identities,
outcomes, failed surfaces and missing cells to agree exactly. Every
defined component must be finite. The absolute limit is **10⁻¹² m** per
length component and **10⁻¹²** per direction component. These are
binary64 regression budgets for centimetre-scale lenses including the
aiming residual. They are independent of fabrication accuracy. RMS is
the square root of the mean of squared defined differences. Replaying
the archived summaries allows four units in the last place for RMS
rounding only. A fresh run is tested per component. A different worst
key on a different host is possible.

A component can cross zero, so a relative error alone is unsuitable.
The 1 pm budget is 10⁻¹¹ of a 100 mm focal length and 10⁻⁶ of a
1 µm radius. The aiming threshold of 2 × 10⁻¹² times stop radius
is at most 1.6 × 10⁻¹⁴ m here. A transverse direction difference of
10⁻¹² over 100 mm corresponds to about 0.1 pm near the axis. For
the nonzero ideal heights of 5.24–10.52 mm, 10⁻⁹ percentage points
of distortion corresponds to about 0.05–0.11 pm in height at fixed
EFL. These limits apply to matched samples. Refining 32 × 16 to
128 × 64 changes the [field-weighted RMS](achromat.md#precision-and-sampling)
by about 1.74 nm and 0.34 nm respectively for the crown and doublet.
That sampling effect dominates the floating-point differences.

For the two examples, use a 10 mm beam, a stop at z = 0, a launch
plane at −1 mm and detector at 103.39 mm. Each of four fields and
three lines uses 32 annuli × 16 azimuths plus one zero-weight chief
and 21 zero-weight fan probes. The 3,204 mirrored pairs at −3° and
+3° preserve x and reverse y, including fan departures. Match
azimuth j with −j modulo 16 and reverse the fan. See the
[centroid and sampling checks](achromat.md) and the separate
[finite-object aiming tests](field-validation.md).

## Loss controls

Each original control has a 16 mm beam, a single d line, 4 × 4 area
samples and the same 22 diagnostic probes. Dimensions below are in
millimetres. The counts in this table cover **area samples only**.

| Case | Geometry | Transmitted | Clipped | TIR | Unresolved |
| --- | --- | ---: | ---: | ---: | ---: |
| blocked | Two planes 10 apart in air, rear stop radius 8, front clear radius 4, +60° | 0 | 16 | 0 | 0 |
| vignetted | Same planes at +14°. Test the front aperture at (x, y − 10 tan θ). | 5 | 11 | 0 | 0 |
| mixed | Axial, matched front sphere R = +5 with clear radius 4. A target radius above 5 misses the full sphere during aiming. | 4 | 4 | 0 | 8 |
| tir | Axial, front plane stop into index 1.5, rear R = −10 at z = 10 into air. Total internal reflection when 1.5 r > 10. | 12 | 0 | 4 | 0 |
| singular | Axial, front R = +50 into index 1.5. At the rear stop z = 150 the launch coefficient 1 − (150 / 1.5)(0.5 / 50) vanishes. | 0 | 0 | 0 | 16 |

Including diagnostic probes and both lenses there are 12,878
transmissions, 66 clips, eight total internal reflections, 16 misses
during aiming and 38 singular aims. A singular aim has no failed
surface. Physical loss and unresolved aiming have different effects
on [reported metrics](imaging.md).

## Preserve the comparison

The verifier checks the uncompressed tables, control files, example
prescriptions and glass digests against the archive. It validates the
form of historical tool, source and raw observation digests. Those
digests document the recording run. They do not authenticate its host
or require a new binary to be byte-identical.

To propose a new baseline, first commit the source, keep the checkout
clean and use `python3 -B tools/trace_evidence.py --record NEW_DIRECTORY`.
The tool freezes the reference before invoking Rust, checks the observed
differences and writes the manifest last. An interrupted write can
leave an incomplete candidate. Review the source revision, optical
reason for the change, independent expected values and signed deltas
before adding a version. Keep v1 and its limits available. The archive
contains original prescriptions and calculations using the pinned
CC0 glass data.
