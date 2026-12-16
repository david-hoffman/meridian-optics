# Measuring one field across wavelengths

At 6° the [example achromat](achromat.md) needs a detector gap of about **93.357 mm** to minimize the tangential spread and **94.451 mm** to minimize the sagittal spread. A flat detector at 95.39 mm sees both effects together with residual chromatic blur. Compare its fixed-plane image across designs before interpreting the diagnostic best-focus positions.

## Bundle and reference

`meridian_core::imaging::analyze` accepts one field, one rear vertex and one detector gap in metres. Concatenate ray results across wavelengths and supply a matching weight for every outcome, including failures. Each launch weight is the product of the wavelength weight and the fractional pupil area represented by that ray. Keep the same incident normalization for each line. Renormalizing surviving rays separately by line would change the color balance after clipping. Field weights apply **after** evaluating the individual fields.

[Spot analysis](spot.md) reports incident and transmitted weight, survivor count, common centroid, RMS radius and the shared best gap. The combined spot includes displacement between colors. Rays with zero weight have no influence on the moments or enclosed flux. A failed ray has no detector point. With no positive transmitted weight all image metrics are absent. An unresolved launch must be reported by the caller before invoking this calculation. The metric alone cannot distinguish an aiming error from an omitted sample.

## Encircled energy

For detector intercepts rᵢ, transmitted weights wᵢ and the common transmitted centroid c, let ρᵢ = ‖rᵢ − c‖. For fraction u, the reported radius is the smallest sampled R satisfying

```text
Σ(ρᵢ ≤ R) wᵢ ≥ u Σ wᵢ .
```

EE50 and EE80 are **radii in metres** at u = 0.5 and 0.8. The sum includes all points exactly on the circle. No interpolation is applied between samples. This is geometric energy with unit transmission on surviving paths. Diffraction, reflection at interfaces and absorption are outside the model. The computation stores one radius and weight per positive-weight transmitted sample and sorts by radius.

Rounding a cumulative fraction to binary64 can move a discrete threshold by an entire ring. Let P denote the running weight and W the total. Determine the signs of 2P − W and 5P − 4W using sums of nonoverlapping binary64 terms. When adding x and y with |x| ≥ |y|, write h = fl(x + y). The FastTwoSum residual y − (h − x) preserves the low part. Accumulate the residuals from smallest to largest and use the highest nonzero term for the sign. Split multiplication by five into separate contributions of four and one. For very large total flux, scale the weights by 1/8 before forming the balances to avoid overflow. The spot validation already rejects unresolved relative weights.

The boundary is evaluated for the **supplied binary weights**. For the common equal-area disk, preserve each line's relative weight for every point. The common sample count cancels from quantile comparisons. Dividing first by the spectral sum can corrupt an exact balance, as when 7 and 1 must reach 80% of a 2, 7, 1 spectrum. Two nominally proportional decimal weight vectors can differ at the last bit after conversion. At an exact boundary those differences can select different radii. For example, with 70 equal weights, even 1/70 rounded to binary64, sample 56 must reach 80%. With two weights 4 and 1 the inner point encloses exactly 80%. Increasing only the outer weight by one representable step moves EE80 to the outer point.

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

Run `cargo test --locked -p meridian-core imaging::` and repeat with `--release`. The synthetic tests use a tolerance of 10⁻¹² for lengths in metres and percentages in percentage points. The [independent achromat calculation](achromat.md) checks a real multi-element example by fitting three separate detector projections.

* **Weighted colors.** Six units of flux split equally at (±1, 3) and four at (±4, 8) have centroid (0, 5), squared RMS radius 13, EE50 √5 and EE80 5. Two lost units reduce transmitted flux to 10/12. Mirroring the field leaves outward distortion at +25% for ideal height ±4.
* **Rotated field.** Set T = (0.6, 0.8). Four equal rays have all sign combinations of transverse deviations ±(2 − g) along T and ±(4 − g)/2 along S around a moving centroid. Each variance vanishes at its own gap, 2 and 4 respectively. Minimizing their sum gives 2.4.
* **Sampling.** A 5 mm radius collimated disk transmitted by a plane has continuum radius R√u at energy fraction u. With N equal-area midpoint annuli and integral Nu, the discrete radius is R√(u − 1/(2N)). For 10 to 160 rings with eight azimuths, each doubling must reduce the absolute error to less than 51% of its previous value at both thresholds.
