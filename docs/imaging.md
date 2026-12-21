# Measuring one field across wavelengths

At 6° the [example achromat](achromat.md) needs a detector gap of about **93.357 mm** to minimize the tangential spread and **94.451 mm** to minimize the sagittal spread. A flat detector at 95.39 mm sees both effects together with residual chromatic blur. Compare its fixed-plane image across designs before interpreting the diagnostic best-focus positions.

## Bundle and reference

`meridian_core::imaging::analyze` accepts one field, one rear vertex and one detector gap in metres. Concatenate ray results across wavelengths and supply a matching weight for every outcome, including failures. Each launch weight is the product of the wavelength weight and the fractional pupil area represented by that ray. Keep the same incident normalization for each line. Renormalizing surviving rays separately by line would change the color balance after clipping. Field weights apply **after** evaluating the individual fields.

[One detector for the whole image](common-focus.md) compares a shared
best gap against the saved plane, paraxial d-line focus and on-axis
RMS focus. The achromat shows why the choice of fields matters.

[Spot analysis](spot.md) reports incident and transmitted weight, survivor count, common centroid, RMS radius and the shared best gap. The combined spot includes displacement between colors. Rays with zero weight have no influence on the moments or enclosed flux. A failed ray has no detector point. With no positive transmitted weight all image metrics are absent. An unresolved launch must be reported by the caller before invoking this calculation. The metric alone cannot distinguish an aiming error from an omitted sample.

## Matching two projects

Use [`check_sampling`](../crates/meridian-project/src/comparison/sampling.rs)
before linking field and line selectors. It returns the first incompatible
setting and leaves both projects untouched. It never sorts, resamples,
refocuses or averages their results.

* Require a version 1.1 imaging model on each side. Compare the sampling
  rule, number of annuli, number of azimuths and illuminated diameter
  at the projected stop. A 32 × 16 grid and a 16 × 32 grid both have
  512 samples but address different points.
* Match signed field angles in degrees and wavelengths in their original
  order, including duplicate values. Require the same reference line
  index. The two signs of zero indicate the same on-axis field.
* Lens shapes, materials, clear apertures and detector locations may
  differ. The two [examples](achromat.md) both place the detector at
  z = 103.39 mm from their first vertex. Their rear gaps are 98.39 mm
  and 95.39 mm. Moving only one detector still permits comparison.
  Check its position before attributing a difference to the optics.

**Dimensions.** Compare the shortest round-tripping decimals emitted
by the project writer. For a value with integer significand m and
decimal exponent e in a unit worth 10ᵖ metres, compare m × 10ᵉ⁺ᵖ
after removing trailing decimal zeros and increasing the exponent for
each removed zero. This is exact integer-string comparison. No tolerance
is added during conversion. With identical units the binary64 inputs
can be compared directly.

For example, 520.0000610351562 nm matches 0.5200000610351562 µm.
The next larger representable value in µm fails. A different formatter
can resolve a decimal tie differently, so the stored format governs
nominal equivalence. Separate conversions to SI in the two traces may
still differ in their last bits.

**Weights.** Compare field and wavelength weight vectors independently.
For positive binary64 vectors a and b, require aᵢ b₀ = bᵢ a₀ at every
index. Factor each input as an odd integer times an integer power of
two. Each product has at most 106 significant bits, so an unsigned
128-bit multiplication and a separate exponent sum suffice, even for
subnormals. There is no floating-point division or product overflow.

A common scale is harmless only when it preserves these ratios exactly.
For weights (4, 1) the inner group can contain exactly 80% of the
energy. Raising the second weight by one representable step can move
EE80 to an outer group. Likewise, the stored doubles (0.1, 0.2, 0.3)
and (1, 2, 3) do not have identical ratios. Compatibility certifies the
sampling request. It makes no claim about the adequacy of the sampling
density, agreement of the metrics or optical performance.

Run `cargo test --locked -p meridian-project comparison::sampling`.
The checked-in cases include a save and reopen, reordered lines and
fields, scaled weights, extreme magnitudes and adjacent values. Additional
independent checks used Python rational arithmetic for 66,620 pairs of
weight vectors and 70-digit decimal arithmetic for 418,454 cross-unit
pairs spanning binary64 exponent classes. The latter yielded 137,956
matches and 280,498 differences. Both classifications agreed in every
case tested.

The [study export](study-export.md) validates the same constraints
before writing paired coordinates. The display selection is recorded
separately from the complete launch set.

## Encircled energy

For detector intercepts rᵢ, transmitted weights wᵢ and the common transmitted centroid c, let ρᵢ = ‖rᵢ − c‖. For fraction u, the reported radius is the smallest sampled R satisfying

```text
Σ(ρᵢ ≤ R) wᵢ ≥ u Σ wᵢ .
```

EE50 and EE80 are **radii in metres** at u = 0.5 and 0.8. The sum includes all points exactly on the circle. No interpolation is applied between samples. This is geometric energy with unit transmission on surviving paths. Diffraction, reflection at interfaces and absorption are outside the model. The computation stores one radius and weight per positive-weight transmitted sample and sorts by radius.

Rounding a cumulative fraction to binary64 can move a discrete threshold by an entire ring. Let P denote the running weight and W the total. Determine the signs of 2P − W and 5P − 4W using sums of nonoverlapping binary64 terms. When adding x and y with |x| ≥ |y|, write h = fl(x + y). The FastTwoSum residual y − (h − x) preserves the low part. Accumulate the residuals from smallest to largest and use the highest nonzero term for the sign. Split multiplication by five into separate contributions of four and one. For very large total flux, scale the weights by 1/8 before forming the balances to avoid overflow. The spot validation already rejects unresolved relative weights.

The boundary is evaluated for the **supplied binary weights**. For the common equal-area disk, preserve each line's relative weight for every point. The common sample count cancels from quantile comparisons. Dividing first by the spectral sum can corrupt an exact balance, as when 7 and 1 must reach 80% of a 2, 7, 1 spectrum. Two nominally proportional decimal weight vectors can differ at the last bit after conversion. At an exact boundary those differences can select different radii. For example, with 70 equal weights, even 1/70 rounded to binary64, sample 56 must reach 80%. With two weights 4 and 1 the inner point encloses exactly 80%. Increasing only the outer weight by one representable step moves EE80 to the outer point.

## Cancelling a comparison

`Design::compare` checks its cancellation flag during spectral weight
assembly, disk generation, each line and field fit, and before returning
the complete report. Each aimed sample, including a chief or fan ray,
has its own check. An interrupted job returns `Cancelled` and discards
the partial fields. A caller can retry with the same design and a fresh
flag. A single aiming solve and memory cleanup can still take time.

For a pretraced bundle, `imaging::analyze_checked` accepts the arguments
of `analyze` followed by a fallible check. The spot and directional fits
keep their running sums in launch order across checks. Each pass checks
groups of at most 4,096 samples. For EE50 and EE80, sort runs of at most
4,096 radii and merge their next entries in radius order until EE80.
The exact balance includes the total weight of **every** run, including
those beyond EE80. Ties retain their physical radius. No check runs
inside the sort comparator.

At the comparison limit of 1,048,576 samples, the merge heap holds at
most 256 entries, or 4 KiB of entries on a 64-bit target. The merge
adds work on an uninterrupted job and avoids allocating another array
of a million radius and weight pairs. These checks bound sample counts
between polls during large passes. They guarantee no wall-clock deadline.

### Timing and parity

Both [saved projects](achromat.md) produced byte-identical JSON and CSV
exports before and after adding checks. The independent calculation still
covers 12,816 area, chief and fan records. A separate parity sweep compared
4,183 pretraced bundles with the earlier scalar implementation. All matched
bit for bit, including 3,938 illuminated cases where an independent sum of
integer multiples of 2⁻¹⁰⁷⁴ verified the energy thresholds. Parity preserves
previous numerical limitations, including extreme weight ratios (D10)
and very small position–slope products (D11).

These [eight alternating pairs per case](spectral-timing.csv) measured
one `Design::compare` after a warm-up in each process. The table gives
median elapsed milliseconds on a shared Debian 13 x86-64 host, logical
CPU 2, Rust 1.90 release code. The earlier build used `b7d310d`, the
same tree merged as `5575284`. The second included I08. Both used four fields, three lines and 16 azimuths.
The only change to the denser prescriptions was the number of rings.

| Design | Rings | Area rays | Earlier (ms) | With checks (ms) |
| --- | ---: | ---: | ---: | ---: |
| Crown singlet | 32 | 6,144 | 7.57 | 9.09 |
| Achromat | 32 | 6,144 | 8.76 | 9.46 |
| Crown singlet | 1,024 | 196,608 | 291.56 | 307.76 |
| Achromat | 1,024 | 196,608 | 344.59 | 346.81 |

To time a new build, run from the repository root. Copy the same
[small harness](../crates/meridian-project/examples/comparison_time.rs)
into the old checkout for a paired comparison. Keep CPU affinity fixed
and alternate the order of the two executables on successive passes.

```sh
cargo build --release --locked -p meridian-project --example comparison_time
for rings in 32 1024
do
    for lens in crown achromat
    do
        target/release/examples/comparison_time "examples/$lens.json" "$rings"
    done
done
```

The timing excludes file parsing, queueing, painting and export. The
measurements overlap substantially. For example, the dense achromat took
240–880 ms in the earlier build and 262–515 ms with checks. These trials
cannot resolve a small overhead or establish a cancellation deadline.
A separate stress measurement isolated the fit and sort on 1,048,576
pretraced samples. The median over five pairs rose from 236 to 296 ms on
pseudorandom coordinates and from 177 to 222 ms on ordered ties. The
cost of interruptible sorting matters most for large individual fields.

## Distortion and field curvature

Supply the ideal transverse image vector h in metres. For a rectilinear reference and an infinite object, the [comparison](achromat.md) uses h = (0, −tan θ / C_d) for field angle θ in the y meridian, with incident index 1 and reference matrix entry C_d. Since EFL_d = −n′/C_d, the image height equals (EFL_d/n′) tan θ. Both examples end in air. Using the image-space EFL alone in immersion would overestimate the ideal height by the image index. Use that same reference for each wavelength. For nonzero h define tangential unit vector T = h/‖h‖ and sagittal vector S = (T_y, −T_x). A zero reference selects T = +y and S = +x and leaves percentage distortion undefined.

The signed **centroid distortion** is 100 (c − h)·T / ‖h‖ percent. Positive values indicate an outward displacement on either side of the axis. A tangentially displaced centroid can differ from the reference wavelength's chief ray, so the comparison reports their distortions separately.

In the [spot notation](spot.md), Pᵢ and Qᵢ are the centered transverse intercept at the rear vertex and centered exit slope. For either unit axis U in {T, S}, minimize the weighted variance along U independently.

```text
variance_U(g) = ⟨(Pᵢ·U + g Qᵢ·U)²⟩
g_U = −⟨(Pᵢ·U)(Qᵢ·U)⟩ / ⟨(Qᵢ·U)²⟩
```

These are finite-aperture, geometric best-focus positions of the complete weighted bundle. To plot field curvature, subtract the on-axis best gap for the same system and weighting from each g_U. Positive offsets point toward +z. The separation g_T − g_S measures the signed difference between the two image planes. This method does not calculate the paraxial Petzval sum.

A stationary plane must be forward of the rear vertex and every sampled exit. The application additionally checks clearance of the entire optical system. Slopes with no resolved spread along U give no unique focus. To suppress numerical noise from axis rotation, that test compares the weighted RMS slope spread to 32 ε times the largest absolute component product |qᵢₖ Uₖ|, with ε = 2⁻⁵². Fits just above this threshold can be sensitive to rounding.

## Reproduce the checks

Run `cargo test --locked -p meridian-core imaging::` and `cargo test --locked -p meridian-project comparison::`. Repeat both with `--release`. The synthetic tests use a tolerance of 10⁻¹² for lengths in metres and percentages in percentage points. The [independent achromat calculation](achromat.md) checks a real multi-element example by fitting three separate detector projections.

* **Weighted colors.** Six units of flux split equally at (±1, 3) and four at (±4, 8) have centroid (0, 5), squared RMS radius 13, EE50 √5 and EE80 5. Two lost units reduce transmitted flux to 10/12. Mirroring the field leaves outward distortion at +25% for ideal height ±4.
* **Unequal weights.** For axial intercepts x = 1 and 0 m with weights
  t = 2⁻⁶⁰ and 1, the exact centroid t/(1+t) rounds to t metres. Both
  enclosed radii are t and the distortion at ideal x = t is zero to
  binary64 precision. For x = 1, −13, 1 m with weights 13, 1, 14t,
  the bright contributions cancel and the same formula holds. Check
  cyclic permutations and unit changes across t = 2⁻²⁶ to 2⁻⁶⁰.
  [Stable mean updates](spot.md#computation-and-checks) also apply to
  the position and slope residuals in both directional fits.
* **Rotated field.** Set T = (0.6, 0.8). Four equal rays have all sign combinations of transverse deviations ±(2 − g) along T and ±(4 − g)/2 along S around a moving centroid. Each variance vanishes at its own gap, 2 and 4 respectively. Minimizing their sum gives 2.4.
* **Sampling.** A 5 mm radius collimated disk transmitted by a plane has continuum radius R√u at energy fraction u. With N equal-area midpoint annuli and integral Nu, the discrete radius is R√(u − 1/(2N)). For 10 to 160 rings with eight azimuths, each doubling must reduce the absolute error to less than 51% of its previous value at both thresholds.
* **Cancellation.** Interrupt all 35 checks in a 13,033-ray fit and verify the pre-change scalar bits on retry. Exercise a cross-run one-ULP threshold, an 8,205-sample single ring, every check of a three-line comparison and its final handoff.

## I37 · Chief angle in image space

In a [ray fan](imaging-study.md#i37--follow-the-chief-ray), the chief
passes through the center of the physical stop. For each wavelength
the [line report](../crates/meridian-project/src/comparison.rs) uses
the final transmitted direction **d** and the actual detector hit.
Measure the signed angle in the meridional plane, from +z toward +y.
In a homogeneous image medium the chief follows a straight line.

    α = atan2(d_y, d_z)
    y_chief(z₂) − y_chief(z₁) = (z₂ − z₁) tan α

Angles are radians internally and degrees on screen. A change in
detector gap changes the intercept but leaves α fixed. The **fan**
instead plots the departure of each ray from its own chief at one
detector. Both quantities differ from centroid distortion. The chief
is a zero-weight probe. A transmitted chief can have α = 0 even with
no resolved spot. A blocked or unresolved chief has no measured angle
even if other rays reach the image.

### A reference that keeps the sign

Use the [sample indices and radii](achromat.md). Start at stop center
with signed field angle θ. For a sphere with center at z_c, signed
radius R and indices n and n′ before and after, intersect the vertex
cap and apply Snell's law in one meridian. Use the principal branches
for the forward rays of these examples. Starting from (y,z), set

    sin i = [y cos θ + (z_c − z) sin θ] / R
    β = θ − asin(sin i)
    (y′, z′) = (−R sin β, z_c − R cos β)
    θ′ = β + asin(n sin i / n′)

Repeat for each refracting surface. At a plane use β = 0 and i = θ.
For a +0.100 mm shift the displacement in µm is 100 tan α.

| Lens | Field | α F (°) | α d (°) | α C (°) | Change in chief y for F (µm) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Crown | +3° | +2.929391 | +2.929996 | +2.930266 | +5.117211 |
| Crown | +6° | +5.857672 | +5.858891 | +5.859434 | +10.259335 |
| Achromat | +3° | +2.974947 | +2.974007 | +2.973668 | +5.196934 |
| Achromat | +6° | +5.949292 | +5.947403 | +5.946721 | +10.420951 |

The −3° rows negate the +3° values. On axis both quantities vanish.
The [tests](../crates/meridian-project/src/comparison/tests/chief.rs)
check all 24 angles against independent 64-digit calculations within
10⁻¹⁰° before display rounding. Recompile the shifted design and
check both the unchanged angles and the intercept change within
10⁻¹⁶ m. This allows for subtracting two binary64 image heights.
The [native workflow](../prototypes/workbench/smoke-x11.py) also
derives all six angles in a two-field study from the two exported
planes to 10⁻⁹°. It orders the planes by increasing z before applying
atan2 to the differences.

### Why one angle cannot establish telecentricity

A paraxially image-space telecentric system has its paraxial exit
pupil at infinity. Put a 1 mm radius stop in air 40 mm before a
+20 mm radius sphere into index 1.5. Return to air through a plane
5 mm behind the front vertex. Give the lens faces 8 mm clear radii
and use a 40 mm rear gap. For the [first-order transfer](first-order.md)
from the stop, D = 1 − 40 × 0.5 / 20 = 0. The paraxial chief exits
parallel to the axis. Yet the preceding meridional equations give

    α = asin(1.5 sin(θ − asin(3 sin θ) + asin(2 sin θ)))

At +6° this is **−0.312518°**. Moving the detector +0.100 mm shifts
the chief by **−0.545452 µm**. The analytic control checks the
forward transmitted range of this example to 10⁻¹² rad. Assess chief
angle over the required fields and wavelengths against an application
tolerance. [Object-space telecentricity](workflow-review.md#proposed-walkthrough)
concerns the entrance pupil. A collimated incident bundle alone gives
no such guarantee.

```sh
cargo test --release --locked -p meridian-project --lib comparison::tests
```
