# I24 · One detector for the whole image

The [saved achromat](../examples/achromat.json) gives a different answer
to “Where should I put the detector?” depending on which fields matter.
Moving the detector 0.451140 mm toward the lens reduces the weighted
RMS radius from 27.672 to 22.545 µm. The centre of the image gets
substantially worse. Its RMS radius goes from 1.026 to 16.172 µm.
The [axial diffraction comparison](dispersive-pupil.md#w33--axial-contrast-after-common-focus)
shows a reversal of contrast at 100 cycles/mm.

| Design | Detector choice | Rear gap (mm) | On-axis RMS (µm) | Weighted RMS (µm) |
|---|---|---:|---:|---:|
| Achromat | Saved | 95.390000 | 1.026 | 27.672 |
| Achromat | Paraxial d line | 95.368450 | 1.375 | 27.235 |
| Achromat | On-axis RMS | 95.394743 | 1.012 | 27.770 |
| Achromat | All-field RMS | 94.938860 | 16.172 | 22.545 |
| Crown | Saved | 98.390000 | 20.856 | 35.103 |
| Crown | Paraxial d line | 98.672625 | 25.121 | 41.542 |
| Crown | On-axis RMS | 98.255954 | 20.306 | 32.696 |
| Crown | All-field RMS | 97.844009 | 25.022 | 29.214 |

Try the four settings in the [offline comparison](../Comparison.html).
The [walkthrough](comparison.md) shows how to hold the spot scale fixed.

The two designs use the [same stop, fields and spectrum](achromat.md).
Each column reports a **radius about the centroid**. The d line
provides the paraxial gap only. All RMS values include the F, d and C
lines with weights 1, 2 and 1. The fields −3°, 0°, +3° and +6° have
weights 1, 2, 1 and 1. Each field and line uses 32 equal-area rings
and 16 azimuths. The comparison is geometric. It omits diffraction,
Fresnel losses and absorption.

A focus preview should name the contributing fields, spectrum and
criterion. These results inform the [workflow review](workflow-review.md).
The example leaves both prescriptions and the desktop controls unchanged.

## What the solve minimizes

Let g be the physical gap from the last vertex in metres, positive
along +z. In the homogeneous image medium the hit of transmitted ray i
is pᵢ + g qᵢ, where pᵢ is the extrapolated transverse position at the
last vertex plane and qᵢ = (dx/dz, dy/dz). Subtract the field's weighted
mean position and slope to get Pᵢ and Qᵢ. Centre all colors together
within that field. This retains lateral color while removing the
separation between different image locations.

For field f, E_f is the weighted mean over its surviving area samples,
including their source spectrum weights. Let w_f be its requested field
weight times its transmitted fraction. The squared objective is

```text
R²(g) = Σ_f w_f E_f[ |Pᵢ + g Qᵢ|² ] / Σ_f w_f
g*    = −Σ_f w_f E_f[ Pᵢ · Qᵢ ] / Σ_f w_f E_f[ Qᵢ · Qᵢ ].
```

The [spot fit](../crates/meridian-core/src/spot.rs) already accumulates
these centred products. Each field divides by its own scaled sum of
transmitted weights. The [comparison](../crates/meridian-project/src/comparison.rs)
applies w_f once. Even a field with a minimum behind the lens contributes
its products. With zero curvature there is no unique minimum. A dark
field carries zero weight. With no light or an unresolved positive-weight
launch the comparison offers no focus. A candidate must clear the rear
vertex, all sampled exits and the entire optical train including
unsampled rims. A rejected minimum is never moved to the nearest edge.

`Design::compare_with_focus` returns the original report and an optional
candidate gap in metres. A fresh trace at that gap gives the corresponding
radii. The existing comparison API, stored design and CSV formats stay
unchanged. The candidate is specific to a fixed set of exit rays and
weights. Changing the stop, fields, glass or sampling requires a new fit.

## Checks that distinguish the criteria

* Pooling all fields under one centroid places the achromat detector at
  25.681436 mm. Averaging the individual best gaps puts it at 94.945144 mm.
  The two operations respectively include image height in the blur and
  ignore differences in curvature of the field variances.
* Reducing the crown's rear semi-diameter from 8 to 4.925 mm leaves
  499 of 512 rays at each of ±3° per color, all rays on axis and
  487, 485 and 485 at +6° for F, d and C. The sampled weighted transmission
  is 0.9794921875. The best gap is 97.856504 mm, giving 28.895 µm.
  Ignoring field throughput gives 97.847060 mm. Restoring the original
  color proportions after clipping gives 97.856688 mm. These results
  describe the sampled pupil. [I25](https://github.com/david-hoffman/meridian-optics/issues/351)
  checks how well that grid resolves the curved boundary.
* A signed cancellation test uses three equal-weight fields with two
  rays at x = ±1 m and slopes kx. For q = 2⁻⁶⁰, choose k = −q, −q²
  and +q in inverse metres. The minimum is 1/(2 + q²) m. Ordinary
  compensated summation lost the middle term and sometimes reported
  no forward minimum. Retaining the low parts of products and sums
  in a floating-point expansion gives 0.5 m in all six orders. This
  check covers aggregation of the fitted binary64 coefficients. It
  does not bound every ill-conditioned ray fit.

## Reproduce the comparison

```sh
cargo run --release --locked -p meridian-project --example common_focus
python3 -B tools/common_focus_reference.py --convergence
python3 -B tools/common_focus_reference.py --clipped
python3 -B -m unittest discover -s tools -p test_common_focus.py
cargo test --locked --release -p meridian-core -p meridian-project --lib common_plane
```

The [independent reference](../tools/common_focus_reference.py)
reconstructs the lenses from their design equations, traces skew rays
by signed angles and projects onto the saved detector and planes 1 mm
to each side. A parabola through the three squared radii determines
the minimum. Fresh projections 0.1 mm to each side check both the sign
of the curvature and symmetry to 10⁻¹⁴ mm². The Rust example recompiles
and traces at each of the four candidate planes and verifies that the
common gap is independent of the starting plane.

At matching grids the absolute limits are 10⁻⁷ mm in gap, 10⁻⁵ µm in
RMS radius and 10⁻¹³ in transmitted fraction. The 28 rows on Debian 13
agreed within 5 × 10⁻¹³ mm and 2 × 10⁻¹² µm at printed precision.
Doubling rings and azimuths from 16 × 8 to 32 × 16 to 64 × 32 made
the final changes in gap and both radii less than 30% of the first
changes for both clear designs. The last change in gap was 0.0000490 mm for the crown
and 0.00000072 mm for the achromat. These differences measure sampling
sensitivity. Agreement across implementations at a fixed grid cannot
establish a continuum error bound.

## I25 · A rear aperture can hide lost rays

In a copy of the crown prescription reduce only the rear semi-diameter
from 8 to **4.925 mm**. With the saved 32 × 16 sampling, the on-axis
field reports all 512 samples per color transmitted. Integrating to
the physical edge gives **99.494923%** transmission on axis.
[Check the warning](imaging-study.md#i28--check-the-rim-when-the-spot-reports-100)
in the native study or CLI. Six zero-weight fan probes clip at the rear.

The last ring centre at N equal-area rings is 5√(1 − 0.5/N) mm. At
32 and 64 rings that gives 4.960784 and 4.980430 mm. The actual
on-axis launch cutoffs for F, d and C are 4.987742, 4.987295 and
4.987096 mm. Every sampled ring fits inside all three cutoffs. Adding
azimuths to either grid cannot reveal the missing outer annulus.

| Rings × azimuths | Axial flux (%) | Weighted flux (%) | Best gap (mm) | Weighted RMS (µm) |
|---|---:|---:|---:|---:|
| 32 × 16 | 100.000000 | 97.949219 | 97.856504 | 28.895377 |
| 32 × 128 | 100.000000 | 97.919922 | 97.856474 | 28.887954 |
| 64 × 16 | 100.000000 | 97.929688 | 97.856312 | 28.890541 |
| 64 × 32 | 100.000000 | 97.944336 | 97.856279 | 28.894969 |
| 128 × 64 | 99.218750 | 97.604980 | 97.854292 | 28.885845 |
| 256 × 128 | 99.609375 | 97.758026 | 97.855341 | 28.888502 |
| 512 × 128 | 99.414063 | 97.682495 | 97.854868 | 28.886461 |
| Integrated pupil | 99.494923 | 97.714203 | 97.855004 | 28.887550 |

At 32 × 16 the detector minimum lies about **1.50 µm farther from
the lens** than the integrated minimum. The fine grids fall on both
sides of the reference. A small change in RMS can coincide with an
incorrect throughput. The integrated fractions at ±3° and +6° are
0.973296015 and 0.949219670. At the integrated minimum the axial
RMS radius is 24.756744 µm.

### Two independent boundary calculations

Both calculations use the same N-BK7 dispersion data and incident
stop area. Each integrates all three colors before centring a field.
The extra −6° calculation checks reflection symmetry and carries no
design weight.

* [Polar sectors](../tools/vignetted_focus.py) trace signed refraction
  angles to the rear sphere. In each half of the launch disk, split
  the azimuthal integral where a ray at r = 5 mm crosses the aperture.
  For each clipped direction bisect the physical rear hit radius to
  find the accepted launch radius L. Set r = uL. The fraction of launch
  area is uL² du dφ / (25π). Fit three projected variances as for I24.
* [Horizontal chords](../tools/vignetted_chords.py) refract by conserving
  tangential optical momentum. Project the in-glass line to the plane
  through the rear rim, at z = 4.881812393 mm. Solve for x² at fixed
  launch y and split at the meeting point with x² + y² = 25 mm².
  Substitute y = tip + (meeting point − tip)t² to resolve the shrinking
  chord at each tip. Use the centred products of positions and slopes
  at the saved detector to find the minimum. At 1,782 cut points the
  actual rear-sphere radius agreed to 10⁻¹² mm. Offsetting launch x
  by ±10⁻⁷ mm gave opposite sides at each point.

The two methods assume a connected interval along each radius and
chord. At a tilted field the incident rim and rear cut meet once on
each half-disk. These are checks for the stated crown geometry.
Folded or disconnected pupils need separate boundary handling.

Compare 8 × 12 and 12 × 24 radial and angular Gauss orders with chord
orders 12 and 24. The absolute tolerances are 10⁻¹² for each field and
line fraction, 10⁻⁹ mm in best gap and 10⁻⁸ µm in each RMS radius.
Restoring the 8 mm rear aperture gives unit throughput, 97.843943 mm
and 29.214905 µm. With the 4.925 mm aperture, integrating each radius
to its edge but holding 16 azimuths fixed still leaves 0.00001224
error in weighted fraction. Increasing radial order from 8 to 12
changes that fraction by less than 10⁻¹². To check sampling, vary
both dimensions separately and compare the admitted power as well as
the image size.

```sh
cargo run --release --locked -p meridian-project --example common_focus -- --aperture
python3 -B tools/vignetted_focus.py
python3 -B tools/vignetted_chords.py
python3 -B -m unittest discover -s tools -p test_vignetted_focus.py
```

The [nine-grid regression](../tools/test_vignetted_focus.py) records
absolute limits against the integrated solution for this example.
The 512 × 128 case allows 0.0004 in flux fraction, 0.0002 mm in
gap and 0.004 µm in each radius. These are regression tolerances.
They do not certify the error of an arbitrary prescription.

## I29 · Try a focus before writing a new prescription

The [CLI](prescriptions.md#preview-a-detector-change) accepts the same
1.0 and 1.1 files as `analyze`. **rms** places one detector for the
weighted sampled image. **paraxial** uses the back focal length of
the reference line. Both commands trace again after recompiling the
new gap in the original length unit. The RMS column still includes
every transmitted sample at the indicated plane. Read each field
to see which spots grow as the weighted radius falls.

For a case without an axial field, copy the achromat. Keep −3° and
+6° with weights 1 and 3. Give F, d and C weights 2, 1 and 3. Set
`reference_line` to 0 to use F. The 32 × 16 grid passes all 1,536
area rays in each field. Switching to the reference plane makes the
weighted spot larger. At the RMS minimum the +6° spot tightens, while
the −3° radius more than doubles.

| Plane | Gap (mm) | Weighted (µm) | −3° (µm) | +6° (µm) |
| --- | ---: | ---: | ---: | ---: |
| Saved | 95.390000 | 50.356549 | 14.506914 | 57.540356 |
| Paraxial F | 95.418576 | 51.234743 | 15.395976 | 58.489200 |
| RMS | 94.189363 | 26.144685 | 30.934854 | 24.339358 |

[Independent projections](../tools/test_common_focus.py) reconstruct the
doublet without the project reader, fit the variance at three planes
and compare CLI values within 10⁻⁹ mm and 10⁻⁸ µm. A weighted average
of the two fitted gaps would give 94.194213 mm. Using d by mistake
would put paraxial focus at 95.368450 mm. The [file tests](../crates/meridian-cli/tests/focus.rs)
check complete reopened prescriptions and full-precision gaps, including
the 4.925 mm clipped crown and a singlet in m, mm and µm.

## I30 · When every spot translates without changing size

Replace the two spherical surfaces of the crown with planes, keeping
the glass. At a fixed field angle θ in incident air, each plane conserves
n sin θₙ. In medium n the slope is therefore

```text
q(n) = sin θ / sqrt(n² − sin² θ).
```

A curved interface between identical indices also preserves direction.
In image air all colors exit with slope tan θ. Every ray in a field
moves by the same amount, even if the aperture clips one side. The
centroid follows the rays. The sampled RMS radius is constant at
**3535.533918218 µm** for the weighted clear example. An earlier
calculation used the last-bit differences between refracted directions
and proposed a gap of **21,594,391,719.746 m**.

For each transmitted wavelength check that every curved boundary is
index matched. When this holds and all surviving image indices are
equal, suppress the RMS, tangential and sagittal minima. At zero field
angle equality of the image indices is unnecessary. Such a field still
contributes to the aggregate RMS at every detector. It has no derivative
in the aggregate fit. No tolerance on power or slope is involved.

### Two ways to get a real minimum

* Replace the glass by N-F2 and the image medium by N-BK7. At +30°,
  use a 1 × 4 grid with radius 5/√2 mm, azimuths starting at zero and
  the crown's 1:2:1 spectrum. The stop is 1 mm before a 4 mm thick
  plate. For each launch (x, y), the rear ordinate is
  p = y + 1 mm q(1) + 4 mm q(N-F2). The three positive-y ring samples
  reach 5.400215, 5.410772 and 5.415212 mm. A 5.413 mm rear radius
  blocks only the C sample. The remaining colors have different
  q(N-BK7). Despite zero paraxial power they have a real sampled
  common minimum at **365.622988688 mm**. The saved, minimum and
  two bracketing (±100 mm) RMS radii are 3522.248967, 3516.507698
  and 3517.312210 µm respectively.
* Change the 1.1 copy of the constant-index singlet to radii ±10¹⁸ mm.
  With n = 1.5, the leading power is 1/R and the thickness correction
  to the gap is below 1 mm. The real minimum near 10¹⁵ m survives
  even though the sampled slope variance is only 1.25 × 10⁻³⁵.

The [regression cases](../crates/meridian-project/src/comparison/tests/parallel.rs)
use independent 70-digit calculations. For the plate, sum over surviving
pairs with products of their incident weights. The stationary gap is
−Σ wᵢwⱼ(pᵢ−pⱼ)(qᵢ−qⱼ) / Σ wᵢwⱼ(qᵢ−qⱼ)². The x slopes are zero.
A zero denominator gives no unique minimum. Check the clipped case and
its −30° reflection to 10⁻⁷ mm and 10⁻⁷ µm. Adding the axial field
keeps the same minimum. At a 2.128 mm rear radius and six azimuths,
only two C rays pass and the minimum disappears. The weak singlet
must match the gap within 10⁻¹² relative and the best radius must
stay below 10⁻⁷ µm. These deliberately coarse and extreme fixtures
test numerical behavior. They do not qualify the sampling for design.

```sh
cargo test --locked --release -p meridian-project --lib tests::parallel
cargo test --locked --release -p meridian-cli --test focus --test focus_invalid
python3 -B -m unittest discover -s tools -p test_common_focus.py -v
```

## I35 · Read both focus choices from the same trace

An [imaging snapshot](../crates/meridian-project/src/focus.rs) holds one
immutable design and its report at the actual detector. During comparison,
collect the centered covariance coefficients already computed for each
nonparallel field. Use the [same transmitted weights and common fit](#what-the-solve-minimizes).
The scratch list holds at most 4,096 contributions. Discard it after
the fit and keep the resulting gap or error. The paraxial choice reads
the transfer for the reference wavelength, independent of the field or
line shown in a plot. Reading either choice needs no new rays.

The two choices can fail independently. A [dispersive stack of planes](#i30--when-every-spot-translates-without-changing-size)
can have a real sampled RMS minimum without a paraxial focus. Conversely,
two identical +6° F fields with weights 1 and 512 × 2⁻¹⁰²² pass the
[initial weight check](prescriptions.md#i34--check-the-smallest-ray-weight)
at 32 × 16. The faint field's weighted covariance falls below the normal
range. The saved radius and paraxial gap remain available. Asking for
the RMS minimum returns a numerical error. If the entire image is dark
or any area ray is unresolved, neither choice is available.

The [CLI](prescriptions.md#preview-a-detector-change) and the study use
the same checked gap in metres. A trial changes only the last gap, in
the file's original units. Recompile the rounded value and trace the new
design before reporting the focused image. The existing snapshot and its
radius still refer to the original detector.

Run the following from the repository root.

```sh
cargo test --release --locked -p meridian-project --test focus_trials --test imaging_weights
cargo test --release --locked -p meridian-project --lib comparison::
cargo test --release --locked -p meridian-cli --test focus --test focus_invalid
python3 -m unittest discover -s tools -p test_common_focus.py
```

The [trial checks](../crates/meridian-project/tests/focus_trials.rs)
compare both planes of the stock and [two-field achromat](#i29--try-a-focus-before-writing-a-new-prescription)
against independent projections. Absolute tolerances are 10⁻⁹ mm on gap
and 10⁻⁸ µm on each field and the overall RMS. Moving 0.1 mm either side
of the two-field minimum raises the radius from 26.144685219 to
26.389272120 µm. These are discrete pupil comparisons. For the effect
of unresolved clipping near a rim, see the [rear aperture check](#i25--a-rear-aperture-can-hide-lost-rays).
