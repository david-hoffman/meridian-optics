# I03 · How much color does a second glass correct?

With an identical 10 mm stop and detector plane, the [crown singlet](../examples/crown.json)
gives **20.86 µm** on-axis polychromatic RMS radius. The
[cemented doublet](../examples/achromat.json) gives **1.03 µm**. At 6° the
difference is much smaller, 61.42 versus 58.09 µm. The two designs have
nearly identical d-line effective focal lengths of 100 mm. Both are
original Meridian prescriptions derived below. No commercial lens design
or manufacturer prescription was used.

These are geometric predictions for ideal surfaces and nominal glass.
For scale, a circular f/10 pupil in air has a first Airy minimum near
7.17 µm at the d line. A small geometric radius alone cannot establish
image resolution or contrast.

See [the versioned ray comparison](trace-evidence.md) for all launches,
surface hits and signed discrepancies, including five loss controls.

## Reproduce the independent calculation

Run these commands from the repository root. The first prints JSON for all
fields and spectral lines. The second repeats the calculation with finer
pupil samples and checks convergence of the field-weighted RMS radius.

```sh
python3 tools/achromat_reference.py
python3 tools/achromat_reference.py --convergence
```

[The reference script](../tools/achromat_reference.py) uses Python's standard
library. It rebuilds the prescriptions from the equations and the [CC0
coefficient extract](../data/glass/records.csv). It reads neither saved
project nor any Meridian output. The [materials note](glass.md) gives
the source revision, licenses, full-precision checks and assumptions.
Indices are relative to air of index 1 at 293 K. Treat the three lines
as discrete samples with the following illustrative weights.

| Line | Wavelength (nm) | Weight | N-BK7 index | N-F2 index |
| --- | ---: | ---: | ---: | ---: |
| F | 486.1327 | 1 | 1.522376289731229 | 1.632077863634896 |
| d | 587.5618 | 2 | 1.516800034500588 | 1.620053137303155 |
| C | 656.2725 | 1 | 1.514322347261375 | 1.615057901310349 |

## Shared geometry

All lengths in the prescription are mm. Launch in air at z = −1. The
first surface is a plane stop at z = 0. Positive radius places the center
of curvature toward +z. Each gap starts at that row's vertex. Both sensor
planes are at **z = 103.39 mm**, close to both on-axis d-line best spots.
The doublet uses a shared spherical crown–flint boundary with no separate
adhesive layer.

| Design | Vertex z | Signed radius | Clear radius | Following medium | Gap |
| --- | ---: | ---: | ---: | --- | ---: |
| Both | 0 | Plane | 5 | Air | 1 |
| Singlet | 1 | +102.674019 | 8 | N-BK7 | 4 |
| Singlet | 5 | −102.674019 | 8 | Air | 98.39 |
| Doublet | 1 | +45.721293 | 8 | N-BK7 | 4 |
| Doublet | 5 | −41.931312 | 8 | N-F2 | 3 |
| Doublet | 8 | −544.625022 | 8 | Air | 95.39 |

At the clear radius, the singlet edge thickness is 3.376 mm. The
doublet crown and flint edges are 2.524 and 3.711 mm respectively.
All sampled rays in these examples clear the optics.

## Deriving the radii

Launch a paraxial basis ray with height y = 1 mm and reduced angle u = 0.
A gap t of index n adds `t u/n` to y. At signed radius R, subtract
`y (n_after − n_before)/R` from u. The final air-space values give
`EFL = −1 mm/u` and `BFL = −y/u`, measured from the rear principal plane
and rear vertex respectively.

For a symmetric crown singlet with d-line index n, surface power
`p = (n − 1)/R` and thickness 4, solve `2p − (4/n)p² = 1/100`.
The weaker positive root gives
`R = 100(n − 1)(1 + √(1 − 4/(100n)))` in mm.

For the doublet, use three signed curvatures as variables. Start at radii
(+60, −35, −144) mm. The crown's positive power and the flint's negative
power oppose each other. The flint's smaller Abbe number lets its stronger
dispersion compensate the crown's axial color. Solve simultaneously for

* d-line EFL equal to 100 mm,
* F and C back focal lengths equal to each other,
* the d-line ray from y = 5 mm crossing the axis at the d-line paraxial focus.

The last equation uses the [signed meridional construction](validation.md).
A Newton iteration uses central differences of step 1e−7 mm⁻¹ in each
curvature. Stop when all three absolute residuals are below 1e−11 mm or
fail after ten evaluations. Round each resulting radius to six decimal
places in mm **before** evaluating the final prescriptions. These digits
make the numerical experiment reproducible. Manufacturing tolerances
require a separate sensitivity study.

## Axial color

Gaps below are from the rear vertex in mm. The marginal crossing uses
the clear stop edge. The best gap here minimizes that spectral line's
centroid-referenced geometric RMS radius. These separate best gaps are
diagnostics only. The last column uses the common fixed detector.

| Design | Line | EFL | BFL | Marginal gap | Best gap | On-axis RMS (µm) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Singlet | F | 98.937206 | 97.614630 | 97.216462 | 97.349316 | 37.4312 |
| Singlet | d | 100.000000 | 98.672625 | 98.274782 | 98.407526 | 3.3808 |
| Singlet | C | 100.479612 | 99.150094 | 98.752387 | 98.885086 | 17.7726 |
| Doublet | F | 100.056818 | 95.418576 | 95.441663 | 95.432763 | 1.5271 |
| Doublet | d | 100.000000 | 95.368450 | 95.368450 | 95.367340 | 0.8027 |
| Doublet | C | 100.048762 | 95.418576 | 95.409717 | 95.411596 | 0.7672 |

The signed F minus C paraxial BFL difference is −1.535463338 mm for
the singlet and about −2.06e−8 mm for the ideal doublet. The latter is
a residual of solving and rounding the nominal model. The d focus still
lies about 50.13 µm in front of the doublet's common F and C paraxial
focus. The finite-aperture F and C best gaps differ by about 21.17 µm.
A two-line paraxial correction leaves both effects visible.

## Off-axis comparison

Use infinite objects with projected angles in y of −3°, 0°, +3° and +6°,
weighted 1, 2, 1 and 1 respectively. The positive field direction is
`(0, sin θ, cos θ)`. Sample the projected stop uniformly by area, using
32 annuli and 16 azimuths. Each lens receives 6,144 weighted rays. Separate
chief and fan rays do not contribute to the weights. The spot metrics
below use all three lines about one weighted centroid per field.

| Design | Field | Centroid y (mm) | RMS (µm) | R50 (µm) | R80 (µm) | Best y gap (mm) | Best x gap (mm) | d chief distortion (%) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Singlet | 0° | 0 | 20.856 | 4.938 | 20.185 | 98.2560 | 98.2560 | — |
| Singlet | +3° | 5.23347 | 27.557 | 11.036 | 33.211 | 97.7926 | 98.0408 | −0.28811 |
| Singlet | +6° | 10.49215 | 61.419 | 44.729 | 78.895 | 96.4140 | 97.3977 | −0.32460 |
| Doublet | 0° | 0 | 1.026 | 0.858 | 1.060 | 95.3947 | 95.3947 | — |
| Doublet | +3° | 5.23512 | 15.033 | 12.226 | 16.103 | 94.8816 | 95.1580 | +0.01295 |
| Doublet | +6° | 10.49629 | 58.092 | 49.757 | 70.647 | 93.3568 | 94.4505 | −0.01250 |

At −3° the centroid reverses sign and the scalar metrics match +3°.
At +6° the doublet contains 80% of the geometric flux within a smaller
radius, yet needs a larger radius for the central 50%. The y and x best
planes also separate by about 1.09 mm. This lens still has considerable
off-axis astigmatism.

### Independent ray and spot equations

For unit direction D, point P and sphere center O, define
`a = (O − P) · D`, `V = O − P − aD`, `b = |V|` and signed incidence
`i = asin(b/R)`. The forward distance to the specified cap for these
fixtures is `a − R cos(i)`. Advance P by that distance along D.
Inside the plane of incidence the direction turns by
`δ = i − asin((n_in/n_out) sin(i))`. Normalize
`D cos(δ) + (V/b) sin(δ)`, keeping D unchanged when b = 0.
Project from the final hit to the common sensor using the exit slope.
This reference covers the stated clear, transmitted rays.

For each stop point, the quadrature radius is
`5 √((i + ½)/N)` and azimuth is `2πj/M` for zero-based ring and
azimuth indices. At the sensor use the weighted population variance
of each transverse coordinate. Their sum gives squared RMS radius.
R50 and R80 are the first sorted centroid radii whose cumulative weights
reach 50% and 80% of the total. The field score is the square root of
the field-weighted mean of the four squared RMS radii.

For the best plane, repeat the centered variance calculation 1 mm
before and after the fixed detector. Fit a parabola through those
three values as in the [M1 calculation](validation.md). Minimize y and
x variance separately for the tangential and sagittal gaps, and their
sum for the overall best gap. On axis the choice of axes is arbitrary.

Distortion uses ideal height `h = EFL_d tan θ` and signed percentage
`100 (y/h − 1)`. Report it separately for the d-line chief and each
centroid. It is undefined on axis. The fan for each line subtracts
its own chief y from the image heights of 21 rays at equally spaced
stop y coordinates from −5 to +5 mm, with x = 0.

## Precision and sampling

`reference_v1()` in the script returns the same dictionary as the default
JSON output, with format `meridian-achromat-reference-1`. Compare matching
samples against the unrounded numbers using absolute tolerances of
1e−12 m for lengths and 1e−9 percentage points for distortion. Compare
indices within 2e−15. The independent 3D and signed meridional marginal
crossings must agree to 1e−9 mm. These budgets accommodate binary64
roundoff for this well-conditioned geometry and exclude quadrature error.

| Annuli × azimuths | Singlet field RMS (µm) | Doublet field RMS (µm) |
| --- | ---: | ---: |
| 32 × 16 | 35.102553 | 27.672308 |
| 64 × 32 | 35.103944 | 27.672579 |
| 128 × 64 | 35.104292 | 27.672647 |

On simultaneous doubling, the second change in each field RMS must be
between 0.23 and 0.27 times the first, consistent with midpoint integration
of smooth squared radii. Require the coarsest and finest scores to differ
by less than 0.002 µm. Discrete encircled-energy thresholds converge less
smoothly. For example, the +6° doublet R50 changes from 49.757 to 50.129 µm
on refinement. Individual radii must be compared at the stated sampling.
