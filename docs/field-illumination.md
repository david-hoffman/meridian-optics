# W27 · Where is the light in a tilted pupil?

A tilted beam makes three different centers easy to confuse. In the
[singlet](optics.md) at field slope +0.05, the central ray crosses the
virtual exit plane **0.091 µm to the left** of the axis. The illuminated
area is centered **3.598 µm to the right**. Weighting by power moves
that center back to **2.556 µm to the right**. The three distances
describe the pupil, before propagation to an image. For the central
ray read `x_m` from the [W20 CSV](wavefront-reference.md#w20--phase-at-the-exit-pupil)
at u = v = 0. The example below reports the two centroids.

```sh
cargo run --release --locked -p meridian-core --example field_illumination
python3 -B tools/test_field_illumination.py -v
```

## Follow the incident power

Use the [W20 plane](wavefront-reference.md#w20--phase-at-the-exit-pupil)
at z = 45/29 mm. Rays are continued backward in the final air to a
virtual plane. The resulting distribution describes that continuation.
It does not predict the irradiance a physical probe would see inside
the glass.

Label each incoming line by (u, v) at z = 0, in millimetres. For slope
s along x, start at (u − s, v, −1) and travel along (s, 0, 1) normalized.
Illuminate the disk u² + v² ≤ 25 at **1 W/m² through the launch plane**.
That sets the same 25π µW of incident power at every slope. Specifying
1 W/m² perpendicular to the beam instead would multiply the input by
1/√(1 + s²). Assume unit transmission.

For exit coordinates (x, y) the plane irradiance relative to the input
is the reciprocal of the signed area ratio, provided the map is
one-to-one and upright.

```text
J = xᵤ yᵥ − xᵥ yᵤ
G = 1/J
dP = 1 W/m² × du dv = G W/m² × dx dy
```

Both area elements are in parallel planes. An extra cosine of the
outgoing angle would count the projection twice. For the scalar
amplitude convention in [W25](singlet-contrast.md), use √G.

| Launch (u, v) in mm | G at slope −0.05 | G on axis | G at slope +0.05 |
| --- | ---: | ---: | ---: |
| (0, 0) | 0.934158889 | 0.934444444 | 0.934158889 |
| (5, 0) | 0.937154851 | 0.936650152 | 0.935520959 |
| (−5, 0) | 0.935520959 | 0.936650152 | 0.937154851 |
| (0, 5) | 0.936364165 | 0.936650152 | 0.936364165 |
| (3, 4) | 0.936845003 | 0.936650152 | 0.935864423 |

The axial center is (29/30)². At (3, 4) and slope +0.05, xᵥ is
+0.001671567 and yᵤ is −0.001118974. At slope −0.05 both are
negative at that same point. Reflecting the field also requires
reflecting **u** to follow the mirror ray. Checking only J would
miss a transpose of the two derivatives.

## Integrate the footprint

The [CPU example](../crates/meridian-core/examples/field_illumination.rs)
uses N radial intervals and 16N sectors. Map the corners, split each
quadrilateral into two triangles and use the signed triangle areas
and centroids. At the origin each sector gives one triangle. For the
power and its first moment, multiply each area by G at the midpoint
in radius and azimuth. This independently estimates the area on which
the local irradiance acts. Multiplying G by its own computed J would
cancel a derivative error.

Take centered coordinate differences with h = 0.1/N mm. Probes just
outside the beam sample the smooth optical map without adding power.
A lost probe, nonpositive determinant or reversed triangle stops the
calculation. The samples alone cannot exclude folds between rays.

| N, slope +0.05 | Area (mm²) | Power (µW) | Area center x (µm) | Power center x (µm) |
| ---: | ---: | ---: | ---: | ---: |
| 8 | 83.947818 | 78.507495 | 3.598961 | 2.564900 |
| 16 | 83.973110 | 78.531735 | 3.597964 | 2.558051 |
| 32 | 83.979433 | 78.537796 | 3.597715 | 2.556335 |
| 64 | 83.981014 | 78.539311 | 3.597653 | 2.555906 |
| Continuous | 83.981541 | 78.539816 | 3.597632 | 2.555763 |

Reversing the slope reverses both x centroids. On axis the area is
83.955270 mm² and both centroids vanish. All y centroids vanish by
symmetry. The CSV gives both centroids in **millimetres**.

## Independent calculation

The [Python check](../tools/test_field_illumination.py) solves the
sphere intersections and vector refractions with 60 decimal digits.
Use a 10⁻¹⁴ mm step for the local derivatives. On the counterclockwise
rim, Green’s theorem gives area A and its first moments.

```text
2A     = ∮ (x dy − y dx)
2A x̄   = ∮ x² dy
2A ȳ   = −∮ y² dx
```

For the power centroid, average the mapped positions directly over
the uniformly illuminated launch disk using Gauss–Legendre quadrature
in squared radius and equally spaced azimuths. Going from 8 × 16 to
16 × 32 changes each reference by less than 10⁻¹² in the CSV units.

At 64 rings require absolute errors below 0.0006 mm² in area,
0.0006 µW in power, 10⁻⁶ mm in each centroid coordinate and 10⁻⁹ in
the sampled gains and derivatives. The area, power and largest local
errors fall by roughly four per refinement. Extrapolating the last
two grids as (4Q₆₄ − Q₃₂)/3 must recover each integral within 10⁻⁸
in its own units. General clipping, folds, diffraction from this
off-axis field and its dispersive variants are outside the [axial workflow](image-quality.md).

## W28 · A thin crescent reverses the power centroid

Keep the 5 mm beam radius and the 10 mm rear clear radius. Reduce the
front clear radius to 5 mm. At slope +0.05, blocking **0.160%** of the
power moves the virtual pupil's power centroid from **+2.556 µm** to
**−3.927 µm**. The clipped rays were concentrated on the right edge.
A normalized point spread function alone would hide the loss.

```sh
cargo run --release --locked -q -p meridian-core --example clipped_pupil
cargo test --release --locked -p meridian-core --example clipped_pupil
python3 -B tools/test_clipped_pupil.py -v
```

### Locate the aperture independently

Use the same launch labels, virtual plane and irradiance as W27. All
distances here are in mm. The front spherical rim has sag
`z = 50 − √(2500 − R²)` at radius R. Projecting its points back to
z = 0 displaces the center by −δ along x, with δ = s z. For R = 5,
δ = 0.01253140723345 at s = +0.05. The slope times the maximum sag
derivative has magnitude below 0.0051, so this projection stays
one-to-one. The admitted aperture is the intersection of two disks.

```text
u² + v² ≤ R²                 (u + δ)² + v² ≤ R²
projected rim r(θ) = √(R² − δ² sin²θ) − δ cos θ
d = |δ|
power in µW = 2R² acos(d/(2R)) − d √(R² − d²/4)
launch x centroid = −δ/2
```

This gives **78.4145023002 µW** transmitted, **0.1253140395 µW**
blocked and **0.9984044521** transmitted fraction. The [Rust
example](../crates/meridian-core/examples/clipped_pupil.rs) locates
the boundary by tracing rays. It bisects along each azimuth and
separately finds where the 5 mm beam rim switches from clear to
clipped. Both searches use 44 steps. The test compares 257 directions
per field sign to the projected rim, with 10⁻¹⁰ mm tolerance on the
limiting radius. It also traces both sides of the physical stop
10⁻⁸ mm from the predicted edge, including outside the beam.

### Follow the power before normalization

Split at the two changes of limiting rim. On each arc use 8N azimuthal
midpoints and N radial midpoints up to the traced boundary. A surviving
sample carries `r Δr Δθ` µW. Accumulate its first moments at launch
and at the virtual pupil, then divide by transmitted power. Count the
blocked sector area separately. Flux is transmitted power divided by
the sum of transmitted and blocked power. Check that sum against the
incident area within 10⁻⁹ µW. Only an explicit front clip with no pupil
point can remove light. Unexpected loss, invalid input or a missing
interior ray stops the calculation.

| N, slope +0.05 | Power (µW) | Launch x (µm) | Virtual power x (µm) |
| ---: | ---: | ---: | ---: |
| 8 | 78.414489698 | −6.240889 | −3.922912 |
| 16 | 78.414499150 | −6.259500 | −3.926206 |
| 32 | 78.414501513 | −6.264153 | −3.927029 |
| 64 | 78.414502103 | −6.265316 | −3.927234 |
| Independent limit | 78.414502300 | −6.265704 | −3.927303 |

The [independent Python calculation](../tools/test_clipped_pupil.py)
uses 50-digit sphere intersections and Snell refraction. Split vertical
chords at u = −δ/2. From each outer tip, advance by
`(R − d/2)t²` for t from zero to one to remove the endpoint square
root. Gauss–Legendre orders 12 and 20 agree within 10⁻¹² in µW and mm.
A separate polar integration about the overlap midpoint gave the
same signed virtual centroid to nine decimal places in µm.

The CSV reports centroids in mm. At N = 64 require errors below
10⁻⁶ µW in power and 10⁻⁶ mm in each x centroid, allowing four times
that error per halving of N. Errors must decrease to at most 40% per
doubling until below 10⁻⁹ in those units. Both y centroids vanish
within 10⁻¹⁰ mm. Reversing the slope reverses both x centroids.

### Controls and limits

* **False agreement.** At N = 64 with 1,024 angles, both uniform-radius
  and equal-area midpoint grids on the original disk miss every blocked
  ray and give positive virtual x. Even the outer equal-area radius
  plus δ falls short of 5 mm. The 128-ring equal-area grid does reach
  the crescent. Always check the boundary separately.
* **Clear and centered.** With 10 mm front clearance the full disk
  reproduces the positive W27 power centroid. On axis a 4 mm front
  radius transmits 16/25 of the power with zero centroid.
* **Dark.** Illuminate only the annulus from 4.5 to 5 mm with the same
  on-axis 4 mm limit. All incident power is blocked. The CSV leaves
  all centroid fields empty. The diffraction API rejects a zero field
  with `DarkPupil` before normalization.

This fixture requires a convex projected front aperture containing
the axis and a clear rear surface. It does not reconstruct the complex
field of a tilted pupil or check whether the exit map folds. The
[image quality report](image-quality.md) requires a clear axial pupil.

## W29 · Two clear rays reach one pupil point

A ray can reach the detector even when its projected pupil coordinate
does not identify a unique launch. In this example **two rays reach
x = 2 mm** with opposite signs of the area determinant. Both transmitted.
Dividing by the magnitude of either determinant alone misses a branch.

```sh
python3 -B tools/pupil_fold_reference.py
cargo test --release --locked -p meridian-core --example singlet_contrast pupil_fold -- --nocapture
```

The [CPU regression](../crates/meridian-core/examples/singlet_contrast/pupil_fold.rs) launches
an axial beam in air from z = −1 mm. The beam radius is 6 mm. Use the
W20 phase convention at 587.5618 nm with observation and reference focus
gaps of 3 and 20 mm from the rear vertex. All lengths below are in mm.

| Surface | Vertex z | Radius of curvature | Clear radius | Index after |
| --- | ---: | ---: | ---: | ---: |
| Stop | 0 | Plane | 6.1 | 1 |
| Front | 8 | Plane | 6.2 | 1.5 |
| Rear | 11 | +10 | 6.2 | 1 |

With reduced angles, B = 8 + 3/1.5 = 10 and D = 1 + 0.05 B = 1.5.
The virtual pupil lies at z = 11 − B/D = 13/3. All rays reach the
rear at their launch height r. The largest sag is 2 and the largest
transmitted sine is 0.9. Neither clipping nor total internal reflection
explains the missing inverse.

### Independent calculation

Measure the outgoing angle φ from +z. Subtract the incidence angle from
the refracted angle about the rear normal. Continue backward in air
to obtain the signed pupil coordinate X. The radial and tangential
scale factors are X′ and X/r.

```text
n = 1.5                         A = √(100 − r²)
C = √(100 − n²r²)               L = 20/3 + 10 − A
φ = asin(nr/10) − asin(r/10)    t = tan φ = r(nA − C)/(AC + nr²)
X = r − L t                     J = (X/r) X′
X′ = 1 − rt/A − L (1 + t²)(n/C − 1/A)
```

At the origin J = (2/3)² by continuity. For 0 < r ≤ 6, both L
and φ have positive first and second derivatives. In particular,
φ″ = r(n³/C³ − 1/A³) > 0. Thus X is strictly concave. X′ falls
from 2/3 to −1.7913771095, with exactly one zero. Since X(6) =
1.5290657410 > 0 and X(0) = 0, the tangential scale stays positive.

Solve X′ = 0 between 4 and 5. Then solve X = 2 on either side.
The [75-digit calculation](../tools/pupil_fold_reference.py) uses the
radical form and bisection to obtain these limits.

| Launch r | Projected X | Signed J |
| ---: | ---: | ---: |
| 3.361354026606155 | 2 | +0.253655349608629 |
| 4.698427722111800 | 2.333673899920723 | 0 |
| 5.632200169116283 | 2 | −0.313815635373567 |

### What the regression establishes

Compare 257 signed meridional samples with the angle formula within
10⁻¹⁰ mm. Centered differences of the traced X locate the turning
point and estimate both determinants. Halve the step from 0.01 to
0.00125 mm. The three absolute errors must fall by a factor of
0.25 ± 0.002 per halving, finishing below 5 × 10⁻⁷ in mm or
dimensionless units. Each inverse radius must agree within 10⁻¹⁰ mm
and the peak within 10⁻⁹ mm.

Restricting the beam to 4 mm leaves only the increasing branch.
The fixture allows 1/J there and refuses a single gain over the
6 mm beam. An oversized derivative step crossing the physical stop
returns a clip. An invalid launch is unresolved. The W25 profile
builder accepts the 4 mm trace and rejects the 6 mm trace at 32,
128 and 512 rings before forming a normalized image. The proof of a
single fold is specific to this lens. Endpoint derivatives alone cannot
establish invertibility in a general optical system.
