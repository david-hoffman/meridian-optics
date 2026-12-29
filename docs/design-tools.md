# Optimize the achromat and estimate yield

Open [Design.html](../Design.html) offline. Check the field radii before
choosing the candidate. The weighted spot shrinks by 21.5% while the axial
spot grows from 1.03 to 15.84 µm. If the center matters more, change the
weights or add an axial operand and rerun. Check
[image contrast](image-quality.md) separately.

## Run and recover a study

Use [the source build](../README.md#build-from-source). Choose a new
directory each time. The original and the two JSON plans are sufficient
to reproduce the entire comparison.

```sh
cargo build --release --locked
target/release/meridian optimize examples/achromat.json examples/design/optimize.json \
  --tolerance examples/design/tolerance.json --out study
target/release/meridian optimize study/original.json study/plan.json \
  --tolerance study/tolerance.json --out replay
target/release/meridian tolerance study/candidate.json study/tolerance.json > yield.json
```

Compare the two `results.json` files and the `tolerance` object in
`yield.json`. The latter starts directly from the saved candidate. Omit
`--tolerance` for just the fit or `--out` for JSON on stdout. Ctrl+C during
calculation leaves the source untouched. Both library calls accept a
cancellation flag. Output starts only after calculation. In case of
interrupted writing, use only a directory with a complete, parseable
`results.json`, written last. Existing output directories are refused.

In `report.html`, **Apply candidate** and **Undo candidate** change the
working copy selected for download. Neither changes the calculation or
writes to an open editor. Open either 1.1 file as a native imaging study.
Both retain the fields, spectrum, pupil grid and glass references. Projects
use their original schema. If no feasible improvement beats the saved
merit, the report disables Apply and identifies the original as the basis
for any yield. That original need not satisfy the requested pickup or solve.

## Read the fit

The [example](../examples/achromat.json) uses a 10 mm stop, F, d and C
with weights 1, 2, 1 and fields −3°, 0°, +3°, +6° with weights 1, 2, 1, 1.
All 6,144 rays on the 32 × 16 equal-area grids transmit. Each field has
its own polychromatic centroid. Combine the weighted **squared** radii
before taking the square root. A lost line sample or failed study probe
invalidates the evaluation. These finite checks cannot certify the entire pupil.

| State | Rear gap (mm) | All fields (µm) | Axis (µm) | +6° (µm) | Merit |
| --- | ---: | ---: | ---: | ---: | ---: |
| Saved | 95.390000 | 27.672308 | 1.025824 | 58.092282 | 1.914392 |
| Initial, focus solve only | 94.938860 | 22.544606 | 16.171711 | 43.552267 | 1.270648 |
| Candidate | 95.610282 | 21.722312 | 15.842025 | 42.014905 | 1.179649 |

The [plan](../examples/design/optimize.json) locks the glasses and clear
apertures. Three radii reach +49.653746, −39.909626 and −280 mm, the
last at its upper bound. Crown thickness reaches its 3 mm lower bound.
The cement pickup sets the flint to 7 mm minus crown thickness, here
4 mm. Solve the last gap for one common RMS focus within 88–104 mm.
Retrace the actual stored prescription. The d-line effective focal length
is 100.000011 mm and F minus C paraxial back focus is −0.011946 µm.

- Use 1–16 variables on a 1.0 or 1.1 project with at least two pupil
  rings. Name a surface ID and its signed sphere `radius` or following
  `gap`. All plan lengths are mm. Bounds must contain the starting value,
  preserve radius sign and keep gaps positive. Set `scale_mm` to a
  meaningful displacement. The span divided by it must be between
  10⁻⁶ and 10⁶ and the difference step must resolve.
- Up to 64 pickups set a target to `factor × source + offset_mm` in
  dependency order. The optional detector solve is `rms` or `paraxial`.
  Bounds are hard. Conflicting writers, cycles and infeasible initial
  prescriptions cause errors.
- Merit sums `weight × ((measurement − target) / scale)²` over 1–64
  operands with positive weights and scales. The example gives unit
  weight to `rms_um` (0 ± 20), `efl_mm` (100 ± 0.1) and `axial_color_um`
  (shortest minus longest back focus, 0 ± 10). Here ± denotes a soft
  scale. Only `field_rms_um` takes a zero-based `field` in saved order.

Finite differences use the smaller of 0.0001 times the variable scale
and a tenth of its range. Use both sides if feasible, one side at a bound.
Damped least squares uses Givens QR on the augmented system with initial
damping 0.01. Fix the first bound hit and refit the remaining variables.
Only strict merit improvements are accepted. Stop at a scaled step of
10⁻⁹, relative improvement at most 10⁻¹³, zero merit or the 1–100 attempt
budget. The Linux example accepted 45 of 52 attempts before the step
limit. The last few decisions can vary with floating-point rounding.
This is a local solution. The history records the retained values and
rejection reasons.

## What the yield means

The [fabrication plan](../examples/design/tolerance.json) uses an
illustrative 22 µm limit, just below the refocused original. Independently
perturb the three signed radii by up to 0.05, 0.04 and 0.5 mm and each
glass thickness by up to 0.05 mm. Each glass has its own additive index
offset up to 0.0002, constant across wavelengths. Preserve the baseline
dispersion. Fabrication errors do not reapply the design pickups.

The 1.1 study accepts 1–64 distinct errors and 1–10,000 trials. Seed
SplitMix64 with the unsigned 32-bit seed (here 20261229). In listed order,
take the high 53 bits divided by 2⁵³ as u and use (2u − 1) times the
half-width. No redraws. Hold the rear-vertex gap fixed, then clamp common
RMS refocus to ±0.15 mm of that gap and retrace the same draw. A reading
at or below the limit passes. Invalid readings keep their diagnostic
and reduce yield. Means and sample deviations use valid readings only.

| Detector | Pass | Yield (95% Wilson interval) | Mean (µm) | Sample σ (µm) | Linear σ (µm) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fixed | 171/256 | 66.8% (60.8–72.3%) | 21.990517 | 0.310108 | 0.006823 |
| Refocused | 255/256 | 99.6% (97.8–99.9%) | 21.728140 | 0.028200 | 0.006823 |

All draws were valid. 31 reached a travel bound. Trial 11 still missed
at 22.006428 µm. The intervals describe sampling uncertainty conditional
on these assumptions. This centered model excludes tilt, decenter, error
correlations and process drift. It cannot establish factory yield.

For each half-width a, compare central slopes at a/8 and a/16. Combine
fine slopes s as √Σ(s a)²/√3 for independent uniforms. An invalid slope
suppresses the linear prediction. Near best focus, the first derivative
with respect to gap vanishes. Quadratic defocus and finite travel explain
why **the linear estimate badly understates scatter** in this study.

## Independent checks

```sh
cargo run --release --locked -- optimize examples/singlet.json examples/design/focus.json
python3 -B tools/test_design_tools.py --all-trials -v
```

- The singlet gap converges to 48.625408 mm and 13.108176 µm RMS.
  The [dense reference](optics.md) differs by about 8 nm in gap and
  0.00022 µm in radius, within the 128-ring budgets of 20 nm and
  0.002 µm. A separate meridional fit checks the sampled optimum.
  The scaled central derivative agrees with the analytic derivative
  of the quadratic variance model within 10⁻⁸. Halving the step reduces
  the error by more than half, as expected for a second-order estimate.
- The [Python comparison](../tools/test_design_tools.py) uses a separate
  skew-ray trace, paraxial calculation and three-plane variance fit.
  It independently addresses all 1,792 offsets. The full Linux replay
  differed by at most 5.2 × 10⁻¹³ µm over 512 RMS readings, 7.2 × 10⁻¹⁴ mm
  in gap and 1.7 × 10⁻¹² µm in slope times half-width. The 10⁻⁷ µm and
  10⁻⁷ mm checks allow for differencing and fitting roundoff. EFL uses
  10⁻⁹ mm. The closest sampled RMS to the pass boundary was over
  0.0013 µm away. The candidate RMS at 64 × 32 and 128 × 64 was
  21.722502 and 21.722549 µm, within 0.001 µm of the example grid.
  Routine CI verifies all draws and summaries and retraces representative
  trials. The command above retraces every trial and adds the finer grid.
- For a small-error control, use the saved lens on a 4 × 8 grid with
  ±1 µm front radius and flint thickness, ±10⁻⁶ crown index and ±1 mm
  travel. Eight product Gauss points integrate the square of a linear
  response exactly. The nonlinear trace gives σ of 0.0306651 µm fixed
  and 0.000055296 µm refocused. Both agree with the linear calculation
  within 1.4 parts per million. The 512-draw estimates (seed 47) agree
  within 2.3%, inside a conservative four-standard-error check of
  4/√(2 × 512).
