# Geometric spots and refocus

For [the singlet](../examples/singlet.json), moving the detector toward the
lens by about 0.527 mm brings the RMS radius from 39.26 µm to 13.11 µm.
This is a geometric prediction in a homogeneous image space. It omits
diffraction, surface reflectance and absorption. The reported minimum
keeps the same transmitted rays and follows their moving centroid.

## Sampling the illuminated disk

For a [finite point source](point-source.md), reuse the transverse
nodes below on the first face and weight them by incident solid
angle. The following uniform weights describe a collimated beam.

Let the incident disk have radius `R`, with `N ≥ 1` rings and `M ≥ 3`
azimuths. Use at most 1,048,576 samples in one generated pupil. For
zero-based ring `i` and azimuth `j`, the input sample is

```text
id = i M + j             weight = 1 / (N M)
ρ  = R √((i + ½) / N)    φ = 2π j / M
position = (ρ cos φ, ρ sin φ, z_launch)
direction = (0, 0, 1)
```

Equal intervals in squared radius give equal annulus areas. The midpoint
rule excludes the exact center and outer rim. Uniform azimuths integrate
the transverse first and second moments of a complete ring exactly in real
arithmetic. An obscured or vignetted pupil needs a convergence check in
both dimensions. A sharp aperture boundary can change the accepted count
by an entire ring.

At a coincident entrance aperture, rounding trigonometric products can put
a single azimuth just outside the inclusive rim. The sampler tries the
computed Cartesian components and up to two neighboring floating-point
steps in either direction. This accounts for rounding of sine, cosine
and the product. An accepted pair must reproduce `ρ` exactly under the
same radius calculation as the aperture and axial intersection tests.
Failure to find a pair reports `UnresolvedRing`. The aperture remains strict.
After refraction, accumulated intersection error can affect individual
decisions at internal rims. Record the affected rays and vary the sampling
before interpreting tiny asymmetric residuals.

### Reproducible radius calculation

The last bit of the platform `hypot` result can vary. Even the apparently
equivalent `sqrt(x*x + y*y)` can skip a required radius entirely because
it rounds three operations before taking the square root. The sampler,
aperture comparison and axial intersection use one binary64 radius.
D12 extends the D09 compensation with an [exact midpoint
comparison](radius.md). A radius that rounds to the rim is still
included. The next representable radius outside it is excluded.

For ordinary inputs sort the magnitudes so `a ≥ b`. For rounded squares
`A` and `B`, put `S = A+B`. FastTwoSum recovers the addition error as
`(A−S)+B`. Fused multiply-add recovers each product error. Starting from
`h = √S`, apply a Newton correction. A final residual check decides
whether to use this result or compare integer squares directly.

```text
e = ((A−S)+B) + (fma(a,a,−A) + fma(b,b,−B))
d = (fma(−h,h,S) + e) / (2h)
r = h + d
remainder = (h−r) + d
```

Either zero component gives the other magnitude directly. To reproduce
two independent nearest-radius checks in Python, convert the input floats
exactly to decimals and round the high-precision result to binary64 only
at the end.

```python
from decimal import Decimal, localcontext

with localcontext() as ctx:
    ctx.prec = 150
    for x, y in [(-0.0021018576628560257, -0.0008706179501327818),
                 (0.002217641669591221, 0.0009185772560283979)]:
        print(float((Decimal(x)**2 + Decimal(y)**2).sqrt()))
```

The expected radii are 0.002275034340400162 and 0.00240035804620894 m.
The tests also check both pairs after exact scaling by 2⁹⁰⁰ and 2⁻⁹⁰⁰.
These fixtures exercise rounding in both directions. They do not establish
correct rounding for all binary64 pairs.

## U150 · When one radius predicts zero blur

**Only one sampled radius contributes** means the surviving rays in a
1.0 design all came from one launch ring. Even 16 different azimuths can
give the same axial crossing. Keep the detector at the reported optimum,
increase the ring count and check the RMS radius again before refocusing.
Repeat until both the fixed-plane blur and the optimum stabilize to the
precision you need. The warning can disappear well before convergence.

Try the [singlet](../examples/singlet.json) with 16 azimuths. Set the ring
count and front semi-diameter as below. Run [analyze](prescriptions.md)
and use the exported `refocused.json` for the fixed-plane check. Multiply
its ring count by 8, 32 and 128 in separate copies. Compare the **current**
RMS in each run at the same gap. All distances below are in mm except
the RMS radii in µm. The two coarse grids each transmit 16 rays and
predict a minimum below 10⁻⁸ µm.

| Rings | Front semi-diameter | Power | Coarse gap | Disk RMS there | Disk best gap | Disk best RMS |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 10 | 100% | 48.75950306347 | 16.13937840 | 48.62539962 | 13.10839448 |
| 4 | 2.5 | 25% | 49.05478076353 | 1.97326942 | 49.02200507 | 1.60907737 |

The second grid gets the power exactly right. It still misses the
variation of focus with radius. In this centered lens the centroid of
each complete ring lies on the axis. Write the signed meridional height
at gap `g` as `p + g q`, with `p` the height extrapolated to the rear
vertex plane and `q = dy/dz` the exit slope. A nonparallel ring can
give zero blur at `−p/q` when that plane clears the lens. For the full
transmitted disk use `u = (h/a)²` from 0 to 1, where `h` is incident
height and `a` the lesser of the front clear radius and 5 mm. The
area-weighted mean square is `∫(p + g q)² du`. Its minimum occurs at
`g = −∫p q du / ∫q² du`.

For an independent check use the impact parameter `b` relative to the
second sphere's center at z = −45. The signed radii are +50 and −50,
vertex separation is 5 and glass index is 1.5 in air. Resolve the
refracted unit vector along the forward normal and tangent at each face.
All square roots below take the positive branch.

```text
s = h/50        c = √(1−s²)       t = h/75       k = √(1−t²)
(dy,dz) = k (−s,c) + t (c,s)
b = h dz − (95 − 50 c) dy
(ny,nz) = [√(2500−b²) (dy,dz) + b (dz,−dy)] / 50
v = −1.5 b/50
(ey,ez) = √(1−v²) (ny,nz) + v (nz,−ny)
q = ey/ez       p = 50 ny + 50 (1−nz) q
```

At 64 decimal digits, Gauss–Legendre orders 16 and 32 agree to all
digits shown. The signed rim heights at the coarse gaps are −39.757432
and −4.840249 µm. The separate scalar Snell trace in
[`tools/test_reference.py`](../tools/test_reference.py) checks each
refinement against the exported RMS within 10⁻¹² m. Each fourfold increase
cuts the error by more than 14×. The last error is below 0.001 µm.
A 32,768-ring midpoint check agrees within 10⁻⁷ µm. These tolerances
apply to these two smooth transmitted disks with aligned clip boundaries.

## U151 · Check a fixed detector in the editor

Use **2× rings** next to **Beam**, or press **Ctrl + Alt + R** on Linux
or **Command + Option + R** on macOS. This doubles the number of rays.
The detector, beam and azimuth count stay fixed. The current RMS tells
you what happens at the same physical plane. **Min RMS** predicts what
you could get if you moved the detector. Use **Best RMS** only when
you intend to move it.

Try the first [one-ring example](#u150--when-one-radius-predicts-zero-blur).
Select **Best RMS** once. Double the rings four times, keeping the gap
at 48.759503 mm. The sampled RMS at that plane goes from effectively
zero to 13.907, 15.607, 16.008 and 16.107 µm. The independent disk
integral gives 16.139 µm. The small residual at the original crossing
comes from floating-point arithmetic. Extra display digits help compare
calculations and do not imply physical precision.

![A sixteen-ring trace with the original detector, the current and best spots on the focus curve, and a 16.107 µm RMS radius](screenshots/refined-focus.png)

For a clipping check, set the front semi-diameter to 2 mm, start with
4 rings × 16 azimuths and choose **Best RMS** once. Keep the detector
at 49.054781 mm. A second independent Snell calculation reproduced
these fixed-plane results within 0.001 µm in the release workbench.

| Launch rings | Transmitted radii | Transmission | RMS at the fixed gap |
| ---: | ---: | ---: | ---: |
| 4 | 1 | 25% | ≈ 0 µm |
| 8 | 1 | 12.5% | 1.204 µm |
| 16 | 3 | 18.75% | 1.014 µm |
| Continuous pupil | All heights through 2 mm | 16% | 0.914 µm |

The true illuminated fraction is `(2/5)²`. A launch survives when
`(i + 0.5)/N ≤ 0.16`. Doubling from four to eight rings moves the one
surviving radius inward. Doubling again admits three distinct radii.
The warning clears even though the relative error in sampled power
is still about 17%. Repeat until the measurements you need stabilize.

Each doubling is one undoable edit to a 1.0 project. After a new
trace the previous ray ID no longer identifies the same launch.
The pin retains its original sample and revision. **Cancel** stops
the calculation. **Retry** traces the edited model and **Undo** restores
the previous grid. **Save As** keeps the chosen sampling when reopened.
The workbench refuses a step that would exceed 1,048,576 rays or the
8 MiB file limit. The [Linux workflow](../prototypes/workbench/smoke-x11.py)
includes the keyboard and 510 × 570 pointer tests under `--sweep-only`.

## Spot definition

Distances are in metres. Let `z₀` be the last vertex and `g` a detector gap
in the +z direction. For each transmitted exit `(x, y, z)` with direction
`d` and positive `d_z`, define transverse vectors

```text
q = (d_x, d_y) / d_z
p = (x, y) − (z − z₀) q
r(g) = (x, y) + (g − (z − z₀)) q = p + g q .
```

Total flux sums all finite nonnegative input weights. Valid flux sums
transmitted weights only. Valid flux divided by total flux gives the fraction of incident
weight reaching an unbounded detector when total flux is positive.
Zero-weight diagnostics count as rays and constrain detector clearance.
They do not contribute to any moments. A failed ray has no detector point.
Zero valid flux leaves both current and best spot undefined.

Write `⟨·⟩` for a transmitted-weight average. The centroid is `⟨r(g)⟩`.
For `P = p − ⟨p⟩` and `Q = q − ⟨q⟩`, the squared RMS **radius** and
its stationary gap follow by expanding the square and differentiating.

```text
RMS²(g) = ⟨P·P⟩ + 2g ⟨P·Q⟩ + g² ⟨Q·Q⟩
g_best = −⟨P·Q⟩ / ⟨Q·Q⟩ .
```

A single ray or identical slopes give no unique minimum. The current
detector must lie strictly beyond the rear vertex and every transmitted
exit. A stationary point outside that domain yields no best spot. This
fit uses only sampled exits. Check the complete clear-aperture geometry
before applying a gap to a physical design. Very small slope variance can
make the estimated gap highly sensitive to ray errors.

## Computation and checks

The CPU accumulates centered products in input order with compensated
sums. Weight units cancel after dividing by the largest transmitted
weight. When adding a sample `x` of weight `w` to an existing mean `m`
of weight `W`, take `Δ = x − m`. The two forms of the new mean agree
in real arithmetic. Use the smaller fraction for the update.

```text
m′ = m + [w/(W+w)] Δ      when w ≤ W
m′ = x − [W/(W+w)] Δ      when w > W
```

If `w` is much larger than `W`, the first fraction can round to 1,
erasing the previous contribution. Both the detector and the position
and slope fits use the same update. The increment of each centered
product sum is the product of the two old residuals times `Ww/(W+w)`.
A second projection directly from the exit points measures each
requested spot, avoiding cancellation in the quadratic at sharp focus.

A weak contribution can also disappear in a rounded partial mean before
opposite bright rays cancel. When the smallest positive transmitted
weight is at most √ε = 2⁻²⁶ of the total transmitted weight, the detector
pass also sums signed first moments. This threshold marks a contrast
that could consume half the 52 fraction bits. These extra moment
calculations require no additional ray pass.

Divide all positive transmitted weights by a common power of two,
the larger of the smallest normal binary64 number and the power of two
at the largest weight's exponent. Each scaled weight is then below 2.
Accumulate each scaled weight, each weighted coordinate product, and its
fused multiply-add residual in [nonoverlapping sums](imaging.md#encircled-energy).
For each axis, let `S` be its signed moment and `F` the scaled flux.
Correct the rounded quotient `q` using `q + (S − q F)/F`, keeping the
terms of both sums through subtraction. Each axis with identical
positive-weight intercept coordinates already has its exact mean and
skips this correction, even when the other axis has nonzero spread.
For `N` input rays, an axis with any coordinate larger in magnitude than
`f64::MAX/(8N)` retains the centered estimate to avoid overflow in the
raw moment and correction.

The covariance and RMS fits still use centered residuals in input order.
Severe cancellation can remain sensitive to rounding, particularly above
the threshold or near underflow. Non-finite results, unresolved relative
weights and nonzero weighted squared increments below the normal
floating-point range produce errors.

Run `cargo test --locked -p meridian-core spot` and repeat with `--release`.

- **Convergence.** The [independent signed-angle calculation](optics.md)
  predicts 39.263431 µm at paraxial focus and 13.108394 µm at 48.62539962 mm.
  With 12 azimuths and 8, 16, 32, 64 and 128 rings, each doubling must
  reduce each error to less than 30% of its previous value. At 128 rings
  the RMS tolerance is 0.002 µm and the gap tolerance is 0.000020 mm.
- **Moving centroid.** Two rays `(2+g, 3)` and `(8−g, 1−g)` with relative
  weights 1 and 3 have squared separation `5(g−2)² + 20`. Their variance
  is 3/16 of that value. The minimum at 2 m and both squared RMS values
  at 1 and 2 m must agree within 10⁻¹² in their respective SI units.
- **Aperture losses.** A 4 mm clear radius in a 5 mm uniform beam radius
  passes 64% of the area. For 100 rings the accepted disk has RMS radius
  `4/√2` mm. Require absolute errors below 10⁻¹⁴ in flux and 10⁻¹² m in
  RMS. With 128 rings and 16 azimuths an aperture at 0.9375 mm passes 80
  rays. One representable step smaller passes 64. The centroid must stay
  within 10⁻¹² m of the axis.

### Covariance at very small scales

An unresolved signed covariance can hide a real forward focus. For
example, two equal rays at x = ±2⁻⁵⁷⁰ m with slopes ∓2⁻⁵⁰⁷ cross at
2⁻⁶³ m. The centered product −2⁻¹⁰⁷⁶ rounds to zero in binary64.
The radial and [directional](imaging.md) fits report `SpotError::Numerical`
if a weighted product of nonzero residuals falls below the normal range,
even when another component is much larger. This conservative check
includes a product that rounds to a nonzero subnormal. The same check
applies to a nonzero final covariance and to its stationary gap.

A zero residual or exactly cancelling sum remains valid. As with any
finite-precision fit, near cancellation can lose significant digits
even when all terms are normal. For the RMS radius and projected slope
spread, if dividing a positive sum by its weight would give a subnormal
variance or zero, divide their square roots instead. This keeps precision
when the variance is tiny but its square root is well resolved.

The directional fits also check normalization and projection. A nonzero
component of the ideal image direction must stay normal after division
by the reference radius. When a contribution is needed, a nonzero
position or slope product that falls below normal range on rotation,
or a subnormal projected sum, returns a numerical diagnostic. A genuine
zero covariance weight needs no projection. A zero projected slope
needs no position term. The test with relative direction (2⁻¹⁰⁰, 1),
positions (±2⁻¹⁰⁰⁰, 0) m and slopes (∓1, ∓2⁻¹⁰⁰) illustrates the risk.
The tangential focus 2⁻¹⁰⁰¹ m is representable even though its projected
position numerator 2⁻¹¹⁰⁰ m vanishes in binary64.

### Independent numerical checks

Run the tests in both profiles from the repository root.

```sh
cargo test --locked -p meridian-core spot::
cargo test --locked -p meridian-core imaging::
cargo test --locked --release -p meridian-core
```

The [imaging checks](imaging.md#reproduce-the-checks) include exact
weighted centroids when opposite bright rays cancel. The extreme-scale
fixtures use algebraic solutions. With one nonzero intercept x and
N equal weights, the RMS radius is |x|√(N−1)/N. A 24-case sweep at
N = 4,096 and 65,536 used static and converging rays, with x between
1.001 and 1.99 times 2⁻⁵¹¹ m. The worst observed error dropped from
11,156 binary64 steps to one, within the two-step test tolerance.

An independent development sweep represented each input as an exact
rational. With position P and slope Q along an axis, it used the
difference of exact moments ⟨PQ⟩ − ⟨P⟩⟨Q⟩ and ⟨Q²⟩ − ⟨Q⟩². The
negative ratio gives the best gap. For the radial gap, add the two
axis contributions before division. At a specified detector, round
each intercept once before computing the exact centroid. Evaluate
energy thresholds about the returned center. The reference used 100
decimal digits for square roots.

The main comparisons allowed 3 × 10⁻¹³ relative error or eight binary64
steps and 10⁻¹¹ percentage points of absolute distortion error. The
following observations describe the fixtures, without a universal bound.

* Among 4,498 weighted cases, 4,426 met the tight tolerance and 36
  required numerical diagnostics. Another 36 had substantial cancellation
  outside the correction range. In those cases the largest relative
  center error was 2.34 × 10⁻⁹ and the largest distortion error was
  2.34 × 10⁻⁷ percentage points. The tests also exercised 384 fixed-axis
  cases after a moving orthogonal coordinate exposed a one-step center
  shift on a constant axis.
* Among 986 covariance cases, 177 matched the resolved reference and 809
  returned numerical diagnostics. The earlier implementation silently
  lost 280 positive radial minima. In a further 116 rotation cases, the
  directional fits rejected 80 unresolved inputs and matched all 36
  resolved controls.
* A diagnostic can depend on ray order when a single incremental term
  is near underflow. Some mathematically valid minima are deliberately
  unavailable, even when their final gap would be representable.
