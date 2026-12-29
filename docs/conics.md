# Centered conics and polynomial surfaces

## W01 · Trace an aspheric lens

Run the [two-surface example](../crates/meridian-core/examples/aspheric_lens.rs)
from the repository root. The CSV gives the launch, detector intercept and
optical path length (OPL) for each ray.

```sh
cargo run --release --locked -p meridian-core --example aspheric_lens
cargo test --release --locked -p meridian-core --lib conic::
python3 -B -m unittest discover -s tools -p test_image_quality.py -k aspheric_lens
```

This synthetic singlet combines the two [W04 profiles](#two-polynomial-checks).
Both surfaces have a 6 mm clear radius. The lens has constant index 1.5 in
air. Launch at z = −3 mm and observe at z = 26 mm.

| Interface | Vertex z, mm | R, mm | K | A4, mm⁻³ | A6, mm⁻⁵ |
| --- | ---: | ---: | ---: | ---: | ---: |
| Front | 0 | 20 | −1 | 10⁻⁴ | −8 × 10⁻⁷ |
| Rear | 4 | −30 | 0.5 | 3 × 10⁻⁶ | −10⁻⁸ |

| Ray | Launch xy, mm | Direction before normalization | Detector xy, mm | OPL, mm |
| --- | --- | --- | --- | ---: |
| 1 | 0, 0 | 0, 0, 1 | 0, 0 | 31 |
| 2 | 3, 4 | 0, 0, 1 | −0.241004595686, −0.321339460915 | 31.074391273956 |
| 3 | 3, 4 | 0.05, −0.03, 1 | 0.941647664986, −1.044600243476 | 31.077436357788 |

The [independent check](../tools/test_image_quality.py) uses 80-digit
decimal arithmetic, bisection in a 5 mm bracket for each hit, symmetric
differences of explicit sag for the normals and tangential Snell continuity.
The [Rust controls](../crates/meridian-core/src/conic/sequential/tests.rs)
compare both skew hits, normals and refracted directions at W04 tolerances.
They also check all 61 clear heights on the exact ellipsoid. For the three
well-conditioned CSV rays the stricter 10⁻¹⁰ mm absolute budget allows
roundoff in millimetre-scale intercepts near zero and accumulated path
arithmetic. It amounts to 0.0000002 waves at 500 nm. On Linux the largest
absolute detector and OPL differences were below 4 × 10⁻¹⁵ mm.

### Using the CPU trace

Construct [`meridian_core::conic::System`](../crates/meridian-core/src/conic/sequential.rs)
from `conic::Surface` rows, launch z and detector z in **metres**.
Each row wraps a standard surface plus K and [A4, A6] in m⁻³ and m⁻⁵.
The constructor checks every pair of overlapping apertures, including
both end planes, with W11. Clearance numbers the launch as sheet 0,
the interfaces as sheets 1 through N and the detector as sheet N+1.

Call `trace_batch` with rays on that launch plane and a cancellation
flag. The CPU follows each row once, in order. The original plane and
sphere kernel handles unmodified rows. For an asphere, W14 or W15
selects the first incident or grazing contact and applies the physical
aperture. The search extends at least to the detector. A power-of-two
segment length keeps the binary64 direction components exact when
scaling. The upper root bound supplies the hit and geometric length.
The W04 implicit gradient uses the signed axial factor at each bound,
avoiding a square root from rounded transverse coordinates near the rim.
Both Snell results must agree on the status and, for transmission,
within 10⁻¹² per unit direction component. A disagreement stops the
ray as numerical. This test detects sensitivity to rounding the root.
It gives no global error bound near grazing incidence or a critical angle.

Each trace keeps its ray ID and confirmed interactions. On success the
detector result contains xyz and the compensated sum of index times
distance, all in metres. A stop names the zero-based surface or N for
the final propagation. A clipped, grazing or totally internally reflected
hit retains its position without an outgoing direction. An undecided
polynomial interval returns `Stop::Unresolved` with distance bounds
from the preceding point and the split count. Use `with_split_budget`
to vary the default 256 splits per contact. Keep unresolved rays distinct
from physical loss. Later rays keep their slots and cancellation discards
the batch.

This API is for sequential forward transmission with explicit launches.
It does not model re-entry into a previous surface, reflections or
automatic aiming. The saved formats, workbench, image quality command
and GPU experiment continue to use their plane and sphere prescriptions.

## W04 · Independent reference for centered conic and polynomial surfaces

The [offline reference](../tools/conic_reference.py) defines a set of
checks for W01. A clear aperture can exceed the magnitude of the
vertex radius. A surface can intersect a detector between the axis
and the rim. Even a single ray can enter the same polynomial surface
twice. The examples below distinguish these cases before extending
the [sphere and plane engine](batch.md).

## Geometry and signs

Use the right-handed Meridian frame. The local vertex is at zᵥ. A positive signed vertex radius R places the center of curvature toward +z. A plane base has curvature c = 0, otherwise c = 1/R. Write u = x² + y², h = √u and β = 1 + K. The conic constant K is dimensionless. Test the following vertex sheet.

```text
q² = 1 − β c² u                  q ≥ 0
B  = c u / (1 + q)
P  = A4 u² + A6 u³ + …
z  = zᵥ + B + P
```

The fourth-order start leaves vertex curvature c unchanged, so the first-order power remains (n′ − n)c. Expansion gives B = cu/2 + βc³u²/8 + …. For c ≠ 0 and P = 0, K = 0 recovers a sphere, K = −1 gives a paraboloid and K < −1 gives a hyperboloid. A nonzero polynomial on c = 0 remains curved. The test fixtures cover A4 and A6 without deciding a maximum supported order.

Use m and unit directions in the CPU. Numerical examples below use mm. A coefficient `A[2j]` multiplies `h^(2j)` and has length dimension 1−2j. If one source unit is L metres, multiply the coefficient by `L^(1−2j)` to convert to SI. For example 10⁻⁴ mm⁻³ becomes 10⁵ m⁻³, and −8×10⁻⁷ mm⁻⁵ becomes −8×10⁸ m⁻⁵. Use scaled powers or an equivalent dimensionless evaluation when intermediate powers would overflow. When P vanishes, preserve the existing plane path for c = 0 and sphere path for K = 0 and c ≠ 0.

If β > 0 and c ≠ 0, the domain ends at h = |R|/√β. Reject apertures extending beyond it. For β ≤ 0 there is no radial domain cutoff from the square root. Near a finite rim, factor the radicand or use a tracked error bound. A negative value beyond roundoff is a domain error. At q = 0 the radial derivative diverges but a finite unit normal exists.

At any trial point set b = z − zᵥ − P(u). Evaluate the signed factor s before differentiating the implicit residual F.

```text
F  = [c u + β c b²]/2 − b
s  = 1 − β c b
∇F = ((c + 2s P′(u)) x, (c + 2s P′(u)) y, −s)
```

Accept the vertex sheet where F = 0 and s ≥ 0. There s = q because s² = 1 − βc²u + 2βcF. At arbitrary trial positions using q in place of s would generally change the gradient. On the selected sheet use N = ∇F / |∇F|. For q > 0 implicit differentiation gives dB/du = c/(2q). Thus this gradient is the sag normal scaled by q. It avoids division by h at the axis and division by q on the rim. At a forward incident crossing N points into the incident medium, with d·N < 0. A zero dot product identifies a tangent, including possible rim tangencies. An oblique ray can reach q = 0 with d·N < 0.

## Exact worked refraction

Take R = +5 mm, K = −16/25, P = 0, zᵥ = 0, clear radius 6 mm. Go from incident air to n′ = 5/4. The conic domain radius is 25/3 mm, so the clear aperture is valid even though it exceeds |R|. Let all incoming rays be axial from z = −1 mm.

For every clear radius, u = 10 B − (9/25)B². Consequently the optical path from the vertex plane to (0,0,25) is constant.

```text
B + (5/4) √[u + (25 − B)²] = 125/4 mm
```

This follows by substituting u and taking the positive distance. Constancy along the surface gives tangential continuity of the optical momentum. The incoming plane at z = −1 adds exactly 1 mm to all paths. This also supplies a zero-difference input for a later W02 check.

| For the launch (3, 4, −1) mm | Expected result |
|---|---|
| Forward hit | (3, 4, 25/9) mm |
| q | 4/5 |
| Incident-facing normal | (3, 4, −4)/√41 |
| Outgoing direction | (−27, −36, 200)/205 |
| Detector at z = 25 mm | (0, 0) mm |
| OPL from launch to focus | 129/4 mm |

Check n′d′ − d = (−9/164)(3,4,−4), parallel to N. This is an exact transmitted-ray reference. A separate normal check addresses the paraboloid in [the optics conventions](optics.md). With R = −20, K = −1 and the same launch, the hit is at z = −5/8. The reflected direction d − 2(d·N)N equals (−24,−32,−75)/85 and intersects the axis at z = −10. The half-radius rule describes reflection. A unit test can evaluate this identity without adding mirrors or reflected routing to W01.

## Two polynomial checks

Both use clear radius 6 mm, air to n′ = 1.5 and a detector at z = 30 mm. Inputs use mm. The full results are in the [machine-readable example](../data/validation/conic-reference.json).

| Quantity | Axial polynomial | Skew polynomial |
|---|---|---|
| R, K | 20, −1 | −30, +0.5 |
| A4, A6 | 10⁻⁴, −8×10⁻⁷ | 3×10⁻⁶, −10⁻⁸ |
| Launch | (3,4,−1) | (3,4,−3) |
| Direction before normalization | (0,0,1) | (0.05,−0.03,1) |
| Hit | (3,4,0.675) | (3.12888121981424, 3.92267126811145, −0.42237560371515) |
| Detector xy | (1.34326208351280, 1.79101611135040) | (5.21408233209890, 4.65532860193301) |

For the axial case B = 0.625, P = 0.05 and ∇F = (0.171,0.228,−1). For the skew case t measures axial advance in mm in p+t(0.05,−0.03,1). The physical path length is t times the direction norm. Over t in [0,3], u = 25 + 0.06t + 0.0034t² increases and the net sag decreases, so the increasing ray z encounters a unique first hit. The root lies between 2 and 3. Bisection of the implicit equation gives t = 2.57762439628485048 mm.

## Failure cases that distinguish plausible solvers

| Input | Required observation |
|---|---|
| Spheres R = ±5, h = 3, axial launch at z₀ = −12 | Keep local z = ±1. Both roots are forward. For R = −5 the excluded z = −9 sheet is reached first. Verify status, path and direction parity with the current kernel. |
| R = +10, K = 3, axial h = 5 | z = 2.5, horizontal normal, grazing at an inclusive 5 mm rim. With radius 4 the physical hit clips first. At h > 5 there is no axial conic hit. A declared aperture greater than 5 is invalid. |
| Same rim, launch (8,0,−0.5) along (−1,0,1) | Reach (5,0,2.5) with a strictly negative incidence dot product. A blanket grazing status based on q = 0 would be incorrect. |
| R = 1, K = −1, radius 2, y = t, z = t − 1/2, x = 0 | Tangent at t = 1. Subtract 1/8 from launch z for a miss. Add 1/8 for roots 1/2 and 3/2. Select 1/2. Endpoint residuals at t = 0,2 have the same sign. |
| c = 0, P = u²(4 − u)/16, radius 2 | Center and rim have zero sag, interior maximum 16/27 mm at u = 8/3. A plane at z = 1/2 intersects this surface at u = 2 and 1+√5. Reject a detector or downstream interface there. A narrow stop between surfaces must not hide the crossing. |
| Same polynomial, x = 0, y = t, z = t/4 − 1/16 | Three positive roots of −t⁶ + 4t⁴ − 4t + 1 = 0 occur at 0.2541016883650524, 1 and 1.8608058531117034. Both outer roots have negative derivative. Select the first. |
| Tightened solver budget on the skew polynomial | Return an explicit unresolved root diagnostic with row and ray ID, iterations and a finite residual or bracket when available. Preserve subsequent rays. No detector coordinates or substituted sphere result. |
| Regression suite with tiny signed c, K < −1, field reversal, x,y rotation, index matching and TIR | Keep the old degeneracies exact and test boundary classifications separately from well-conditioned numeric tolerances. |

The three-root count follows from the signs at t = 0, 1/2, 3/2 and 2, together with the polynomial’s three sign changes. A Newton iteration converging to an arbitrary incident-side solution is insufficient. For pure conics substitution of the line gives a polynomial of degree at most two. Handle the linear and constant cases explicitly. For R = 1, K = −2 and (x,y,z) = (t,0,t−1), the residual 2F = t² − (t−1)² − 2(t−1) = 1 is a nonzero constant. This is a miss for every t. For polynomial sag, isolate possible roots in increasing parameter order and check extrema for even multiplicity. Safeguard refinement within the earliest eligible interval. A finite grid by itself cannot certify absence. If an earlier candidate cannot be separated from a tangent or domain edge, report unresolved. Test non-convergence with a deliberately limited iteration budget. Distinguish it from a proved miss, clipping and TIR.

## Integration hazards

* The existing meridian-core validation in [lib.rs](../crates/meridian-core/src/lib.rs) uses endpoint monotonicity for spherical pairs. A polynomial can reverse slope inside the clear aperture. Prove strict separation over the full overlap for every pair, including nonadjacent ones. Apply bounds to launch, detector, automatic placement, editor and layout checks. Reject uncertain clearance instead of admitting overlap.
* Keep the actual-hit aperture test ahead of grazing and refraction, as in [batch.rs](../crates/meridian-core/src/batch.rs). Retain clipped and TIR points without outgoing directions. A mathematically unresolved root establishes no physical loss. Prevent unresolved positive area from silently improving metrics.
* [field.rs](../crates/meridian-core/src/field.rs) extends upstream apertures to their mathematical cap during aiming. Use the conic domain for an asphere. Include the exact sag at the stop target and revisit the local edge-normal correction. Trace the accepted launch with physical apertures.
* In project compilation, the sphere-only radius bound is inappropriate for a conic. Select an explicit versioned schema before accepting new shapes. Continue rejecting unknown fields in 1.0 and 1.1. Keep the existing sphere and plane shader ineligible for nonzero aspheric terms.

## How to reproduce

Run from the repository root on Python 3.9 or newer.

```sh
python3 -B tools/conic_reference.py
python3 -B -m unittest discover -s tools -p test_conic_reference.py -v
```

The standard-library reference uses 80-digit Decimal, analytic axial hits, hand-selected brackets for the skew and polynomial bump roots, an explicit sag check, two symmetric sag derivatives at ±10⁻²² mm and tangential momentum continuity. It checks 61 pupil radii for exact focus. The seven tests verify the published JSON and cover binary64 refraction, both sphere sheets, the constant-residual miss, domain and rim behavior, SI conversion and the two entering roots. The axial and skew detector coordinates are pinned to an independent 102-digit direct-sag secant solve with radial and azimuthal tangent refraction. Its 31-significant-digit coordinates are compared within 10⁻³⁰ mm in the Decimal calculation only. Linux Python 3.12.14 and 3.13.5 passed and produced the same 28-significant-digit JSON. The near-zero detector residues in the exact case are Decimal roundoff. The W04 examples are independent of the W08 point evaluator below.

For the specified well-conditioned CPU examples use existing absolute tolerances of 10⁻¹² m per position component, 10⁻¹² per unit normal and direction component, and exact identity, order, status and first surface. Check near-axis results against the paraxial limit. Keep analytic topology checks separate from error budgets. These examples supply neither a global error bound near grazing rays nor a general-purpose polynomial root solver.

## W08 · Local CPU profile

Use [`meridian_core::conic::evaluate`](../crates/meridian-core/src/conic.rs)
to sample one point in local coordinates. A positive radius places
the curvature centre at positive z. The sag is relative to the vertex.
For an example with a 50 mm paraboloid and 5 mm pupil height, the
sag is 0.25 mm. The normal points toward the incident half-space.

```rust
let p = meridian_core::conic::evaluate(
    Some(0.050), -1.0, &[], [0.003, 0.004],
).unwrap();
assert!((p.sag_m - 0.00025).abs() < 1e-18);
assert!(p.normal[0] > 0. && p.normal[1] > 0. && p.normal[2] < 0.);
```

Use `None` for a plane base. Supply the coefficients in ascending
order starting with A4 in m⁻³ and A6 in m⁻⁵. For example,
use `None` and `&[1e5, -8e8]` on a plane base to model A4 = 10⁻⁴ mm⁻³
and A6 = −8×10⁻⁷ mm⁻⁵. Supply explicit zeroes
between orders. This function does no aperture, intersection, clearance
or refraction calculation. See [W01](#w01--trace-an-aspheric-lens) for complete traces.

### Arithmetic and range

The [radial coordinate](radius.md) h is rounded once. Use u = h²
in the sag, domain and radial polynomial. Retain the original x and y
when forming the normal. This distinction affects the last step at a
rim. Write a = |R|, s = sign(R) and w = √(R² − u − Ku). Then

```text
sag = [s u + a P(u) + w P(u)] / (a + w)
g   = s + 2 w P′(u)
N   = normalize(g x, g y, −w)
```

For a plane base use a = s = 0, w = 1 in these expressions. The
limiting normal at a real conic rim has zero axial component. The
routine evaluates the radicand as three separate terms to retain the
distinction between an interior point and a miss. It accumulates the
polynomial and its derivative together by Horner's method. Products
use a fused residual. Sums retain up to ten binary64 terms with
separate exponents. Two corrections to w preserve low-order terms
when the base and polynomial oppose one another. The normal length uses
a scaled vector. Each original component is divided by that length
before rounding a subnormal result.

* `InvalidInput` identifies zero radius or any nonfinite input.
* `OutsideDomain` reports a negative radicand. There is no tolerance
  that moves the point onto the rim.
* `Numerical` covers overflow of the required radius, insufficient
  separation from discarded terms and unrepresentable results. A
  retained value must have at least 42 bits of separation from the
  accumulated tail bound. The general calculation also declines
  magnitudes near the rounding boundaries for zero and overflow.
  It reserves a relative margin of 2⁻³⁸ at 2⁻¹⁰⁷⁵ and 2¹⁰²⁴.
  Some representable answers, including an exact maximum finite sag,
  therefore produce a diagnostic. A zero from exact cancellation is valid.

Unmodified spheres and planes retain their established arithmetic
including limiting zeros. A plane with no polynomial needs no radius
calculation. The range policy guards the new calculation and supplies
no general guarantee of correct rounding for sag or normals.

### Reproduce the numerical checks

```sh
cargo test --offline --locked -p meridian-core conic::
python3 -B tools/check_profile.py
```

The [reference](../tools/profile_reference.py) checks both squared
midpoints around h, evaluates direct powers using rational numbers
and takes the alternative root R(1−q)/(1+K) where applicable. Each
case must agree at two Decimal precisions before comparison. The
[checker](../tools/check_profile.py) exchanges binary64 bit patterns
with the [Rust example](../crates/meridian-core/examples/profile_probe.rs).
It uses 10⁻¹² m times the test's uniform length scale or 32 ulps,
whichever is larger, for sag. The normal limits are 10⁻¹² per
component and 4×10⁻¹⁵ on unit length. Range and cancellation tests
also check zero, the signed least subnormal and relative error.

On Linux the 5,484 cases comprised 4,264 finite points, 1,036 outside
the domain, 17 invalid inputs, 86 range diagnostics and 81 unresolved
cancellations in the two deliberately ill-conditioned families.
The 546 bitwise controls included 13 legacy underflows. Across the
measured finite comparisons, the largest differences were two ulps
in sag and 2.22×10⁻¹⁶ in a normal component. These are observations
on these cases. Conic intersections and high-order clearance still
require separate validation.

The separate [implicit surface check](https://github.com/david-hoffman/meridian-optics/issues/156#issuecomment-7885215846)
varies the radius magnitude by one binary64 step on either side
of 2,688 exact rims. It uses integer Pythagorean triples for the
coordinates and differentiates the translated implicit equation.
On Linux all 8,064 domain decisions matched. Every double root had
a horizontal normal. Among these cases the largest sag difference
was one ulp. The largest normal component difference was 1.11×10⁻¹⁶.

### W09 · Opposing sag terms

For a near cancellation the rounded first correction to the square
root can change the remaining sag by many binary64 steps. Write D
for the squared root argument and w₀ for its initial approximation.
With c = (D − w₀²)/(2w₀), evaluate

    e = ((D − w₀²) − 2w₀c − c²)/(2w₀).

Use the original residual expansion and both parts of the product
2w₀c. Multiply the polynomial and its derivative by w₀, c and e
separately before combining opposing terms. Reusing 2w₀ in the last
division avoids rounding w₀ + c. If the second residual is unresolved,
omit e. In both cases the same error allowance on c and the same
42-bit test still apply.

The regression uses R = 1.1704325305809515×10²⁹ m,
K = −3.720973920347427, h = 7.648238549872457×10²⁸ m and
A₄ = −5.912570111536066×10⁻⁸⁸ m⁻³. Multiply R and h by 2⁻¹⁰⁰
and A₄ by 2³⁰⁰ to get h ≈ 60.334 mm. The reference sag is then
−4.3174384335222344×10⁻²⁰ m. The former error of 36 ulps is only
2.17×10⁻³⁴ m at this scale.

The 36 cases cover these scales and 2⁸⁰, both radius signs with
matching polynomial reversal, two axes and the two adjacent A₄
values as well as the original. They require sag within four ulps.
The largest observed error fell from 36 ulps to one. All 5,448
earlier probe responses were bitwise unchanged on Linux. This
stress test measures arithmetic accuracy near cancellation.
In a paired Linux replay, twelve sag errors went from 36 ulps to
one, twelve stayed at one and twelve rose from zero to one.

### W10 · Stationary sag

A nearly flat point can have both a tiny sag and a tiny slope.
An absolute error check alone could miss a reversal of its transverse
normal. To test both quantities together, take the conic base sag
B as a function of u = h². Use a prime for differentiation with
respect to u. Require the sag and its derivative to vanish at a
chosen positive height before rounding the coefficients.

    B + A₄u² + A₆u³ = 0
    uB′ + 2A₄u² + 3A₆u³ = 0

Solving gives A₄u² = uB′ − 3B and A₆u³ = 2B − uB′. For positive
R and w = √(R² − (1 + K)u), use B = u/(R + w) and B′ = 1/(2w).
Reversing R reverses both coefficients. Scaling lengths by s
multiplies A₄ by s⁻³ and A₆ by s⁻⁵. Their SI units are m⁻³ and
m⁻⁵. The test covers interior points where w is positive.

The [fixture generator](../tools/profile_reference.py) chooses 12
profiles at h = 1 m, both signs of R, five scales from 2⁻¹⁶⁰ to
2¹⁶⁰ and four directions. For A₄ and A₆ it crosses the rounded
coefficient with its two binary64 neighbors in each dimension.
The reference evaluates the **actual rounded inputs** at 110 and
290 decimal digits. It uses the once-rounded height and original
x and y coordinates. Both reference results must round identically.

| R in m | K | A₄ in m⁻³ | A₆ in m⁻⁵ | Sag in m | Normal x |
|---:|---:|---:|---:|---:|---:|
| 7 | 47 | 0.125 | −0.25 | 0 | 0 |
| 1 | −2 | −0.8890872965260114 | 0.47487373415291634 | 1.4349369327986523 × 10⁻¹⁷ | 6.268583589525109 × 10⁻¹⁷ |

Both examples use x = 1 m and y = 0. Run the [control tests](../tools/test_stationary.py)
and the complete probe from the repository root with dependencies cached.

```sh
python3 -B tools/test_stationary.py
python3 -B tools/check_profile.py
```

All 4,320 cases must resolve with correct signs and zeros. Allow four
ulps per component, as for W09 sag, to check the final rounding of
these small residuals. The [Linux and macOS runs](https://github.com/david-hoffman/meridian-optics/issues/211#issuecomment-7887349393)
agreed on a peak sag difference of one ulp and an exact axial
normal component. The largest transverse difference fell from five
to two ulps with W09. Independent review matched every reference at
480 bits. Sag and slope both vanished in 80 cases. Another 40 had
zero slope alone. This check covers the local point evaluator.
W12 and W13 below cover ray intersections and root selection.

## W11 · Clearance over the full aperture

The [clearance check](../crates/meridian-core/src/conic/clearance.rs)
answers a geometric question. Is each later vertex sheet strictly
downstream of every earlier one at each shared height? A positive
center gap and edge gap alone cannot answer it.

Take the polynomial above with zero curvature, A4 = 0.25 mm⁻³,
A6 = −0.0625 mm⁻⁵ and a 2 mm clear radius. Put a plane 0.5 mm
behind its vertex. At both the center and edge the gap is 0.5 mm.
At h² = 8/3 mm² the sag is 16/27 mm, so the plane cuts into the
surface by 5/54 mm. Insert a stop 0.25 mm from the vertex with a
0.75 mm radius. Both adjacent pairs are clear. The first and last
sheets still conflict.

Use `meridian_core::conic::clearance::check(&sheets, splits)`. Supply
`Sheet` values in propagation order, in metres with the W08 coefficient
convention. Each aperture must be positive and inside its own domain.
The result covers mathematical separation of these binary64 inputs.

* Success requires a strictly positive lower bound on the gap for
  every interval of every pair. There is no clearance epsilon.
* `Invalid` identifies the zero-based sheet and the profile error.
* `Conflict` gives the two zero-based indices and a height in metres
  where the later sheet is at or before the earlier sheet.
* `Unresolved` gives the pair and an undecided height interval.
  Do not accept it. More subdivisions can help with a broad interval.
  A near touch, an exact touch or extreme scaling may require higher
  precision. The interval need not contain the global minimum.

### How the check encloses a gap

First check the scaled conic radicand at each full aperture with the
W08 sign test. Its square-root argument is affine in u = h², so a
valid rim and vertex cover all intermediate heights. For every pair
use the smaller clear radius. Subtract the vertices and corresponding
polynomial coefficients before summation, enclosing the subtractions.
Identical base profiles cancel. For different bases use

```text
w = sqrt(R² − (1 + K) u)
B = sign(R) u / (|R| + w)
dB/du = sign(R) / (2w)
```

The base and its derivative vanish for a plane. Horner evaluation
propagates both the polynomial and its derivative, including the two
trailing zero coefficients. Each finite interval operation expands
rounded endpoints by one representable step in each direction.
A lost range bound contributes no evidence of a sign.

Let g be the downstream minus upstream height along z. For an interval
U of squared heights use the natural interval bound on g(U). Also
bound g(u₀) + (U − u₀) g′(U), where u₀ is the squared midpoint
height. This follows from the mean value theorem and sharpens the
bound near a stationary gap. At a rim where w may vanish, skip the
derivative bound. Either strictly positive lower bound clears the
interval. A nonpositive upper bound at a physical point proves
conflict. Otherwise bisect in height, retaining both closed halves.
The stack shares one split budget across all pairs. Adjacent binary64
heights have no representable midpoint and can remain unresolved.

### Reproduce the clearance evidence

Run from the repository root with the locked dependencies cached.

```sh
cargo test --locked --offline -p meridian-core --lib conic::clearance
python3 -B tools/check_clearance.py
```

The [independent reference](../tools/clearance_reference.py) uses
exact fractions for 1,190 distinct pairs of plane and paraboloid
bases with fourth- and sixth-order terms. It compares both endpoints
and every interior stationary point of the cubic gap in u. The mixed
cases use rational stationary roots or have no real roots.
A [separate factorization](../tools/test_clearance.py) verifies
each minimum. Subtract it and factor out the distance from the
minimizing endpoint, or the squared distance from an interior
minimizer. The remaining polynomial has degree at most two.
Check that it is nonnegative over the full interval. The
[comparison](../tools/check_clearance.py) checks each reported
conflict at the actual returned height with exact arithmetic.
Of the 577 crossings, 207 have positive gaps at both endpoints.
There are also 565 clear pairs and 48 exact touches.

| Splits per pair | Clear | Confirmed conflicts | Unresolved |
| ---: | ---: | ---: | ---: |
| 0 | 429 | 357 | 404 |
| 8 | 516 | 532 | 142 |
| 256 | 528 | 532 | 130 |

On [Linux and macOS](https://github.com/david-hoffman/meridian-optics/issues/221#issuecomment-7888599933)
all earlier decisions held as the budget increased.
At 256 splits all 778 ordinary cases resolved. The remaining 130
include 37 clear pairs, 45 crossings and all 48 touches. Additional
Rust tests exercise finite conic rims, hyperboloids, reversed radii
and a narrow intervening stop. This check alone does not establish
representable sag at every point, ray intersection or refraction.
W01 checks clearance before tracing the submitted stack.

## W12 · Locate a pure conic contact on a segment

The [reference solver](../crates/meridian-core/src/conic/intersection.rs)
takes a finite nonzero signed radius R, a finite conic constant K,
a starting point p and a displacement d. Coordinates are in metres
relative to the vertex, with dz > 0. The segment is p + t d,
0 < t ≤ 1. The start is excluded and the endpoint is included.
The supplied binary64 values define exact real numbers for this
comparison. A non-finite input, zero radius or nonpositive dz
returns an invalid-input error. Do not normalize the displacement or precompute 1 + K
in a single rounded operation.

For example, take R = −5 mm, K = 0, p = (3, 0, −12) mm and
d = (0, 0, 16) mm. Both intersections are forward. The root at
t = 3/16 gives z = −9 mm on the wrong sheet. At t = 11/16 the
ray reaches the vertex sheet at z = −1 mm. The solver returns two
equal bounds of 11/16 and reports incident contact.

### Choose the incident root

Let σ = sign(R), r = |R| and β = 1 + K. With no polynomial,
write the implicit residual above as

```text
H(t) = 2r F = A t² + 2 B t + C
A = σ (dx² + dy² + β dz²)
B = σ (px dx + py dy + β pz dz) − r dz
C = σ (px² + py² + β pz²) − 2r pz
w(t) = r − σ β (pz + t dz)
```

The vertex sheet requires w ≥ 0. At contact its incident-facing
normal is parallel to (σ x, σ y, −w). Its unnormalized dot product
with d is A t + B. Thus only the descending root can enter from
the incident side, even if A is negative and the incident root
is the larger one. A double root grazes. With A = 0 a descending
linear equation has B < 0. An increasing line or a nonzero
constant gives no eligible hit. An identically zero restriction
would lack an isolated root and returns a numerical error.

For A ≠ 0, reject a negative discriminant D = B² − A C. Otherwise
the required root u satisfies A u + B = −√D. To compare u with n/d₀
for a positive denominator d₀, form L = A n + B d₀.

* For L < 0, the test point is on the descending branch. The
  sign of u − n/d₀ is the sign of A n² + 2 B n d₀ + C d₀².
  This also handles a decreasing linear equation.
* For L = 0 and D = 0, the test point is the double root.
* Otherwise −√D − L/d₀ is strictly negative. The comparison
  has the opposite sign to A.

Use the same comparison at the zero of w, with a positive
denominator, before deciding the sheet. Equality includes the rim.
For R = 10 m, K = 3, p = (8, 0, −1/2) m and d = (−9, 0, 9) m
the root is t = 1/3, w = 0 and the contact is incident. These
lengths are exactly representable in metres. Increasing the
starting z by one binary64 step moves the root onto the excluded
sheet. Rounding t before checking w could lose this distinction.

### Error model and reproduction

The solver grows nonoverlapping expansions using magnitude-ordered
error-free sums and products with fused residuals. See Shewchuk,
[Adaptive Precision Floating-Point Arithmetic and Fast Robust
Geometric Predicates](https://www.cs.cmu.edu/~quake/robust.html).
Each term carries its exponent separately.
All residuals are retained for these fixed-degree predicates. The
most significant nonzero term determines the sign. This assumes
ordinary binary64 round-to-nearest arithmetic, including subnormals.
There is no geometric epsilon. Bisection of positive binary64 bit
patterns between zero and one takes at most 62 steps. Return equal
bounds for a representable parameter, otherwise consecutive
values enclosing it. A positive root smaller than the least
subnormal has zero as its lower bound.

The [independent calculation](../tools/segment_reference.py)
clears rational denominators and represents the root as a rational
plus a rational multiple of a square root. When the terms of a + b√D oppose,
compare a² with b²D exactly, retaining equality. Require agreement
on the contact type and both parameter bounds, bit for bit.

```sh
cargo test --locked --offline -p meridian-core --lib conic::intersection
python3 -B tools/check_segment.py --stress
```

On [Linux and macOS](https://github.com/david-hoffman/meridian-optics/pull/231)
the standard 3,189 cases gave 891 incident hits, 103
grazing contacts and 2,195 misses. Of the 994 contacts, 861 needed
two adjacent bounds. The extended sweep adds 7,500 large-range
cases and three launches at each of 2,200 rims. Its 4,777 hits and
9,323 misses agreed with the independent calculation.

The W12 function alone supplies no aperture test, transmitted
direction or detector coordinates. W14 adds clipping. A miss excludes
an eligible contact only on this segment. The existing tracer retains
its [grazing convention](batch.md) for rounded ray data. Polynomial
terms require separate root isolation. Project schemas, production
sphere tracing and GPU eligibility remain unchanged.

## W13 · Find the first contact with polynomial sag

The [reference search](../crates/meridian-core/src/conic/intersection/asphere.rs)
uses the W12 segment convention on a plane or a signed conic with
additional terms A4 and A6. Use vertex-local metres, A4 in m⁻³ and
A6 in m⁻⁵. The radius is optional for a plane. Require finite inputs,
a nonzero radius when present and a positive z displacement. The
polynomial part can produce more than one incident crossing.

For the W04 three-root example, take x = 0, y = 2t, z = t/2 − 1/16
and P = u²(4 − u)/16 in metre units. This scales all lengths in
the illustration by 1,000 without changing the dimensionless
parameter. The first contact lies between the consecutive binary64
values 0.12705084418252618 and 0.1270508441825262. The contact
at t = 1/2 is exiting. A second incident contact near t = 0.9304
would give the wrong path length if used in place of the first.

### Count roots on an open interval

Consider (a, b] in parameter space. Map its interior onto v > 0 using
D = 1 + v and t = (a + bv)/D. For each axis use the exact linear
numerator, for example X = (pₓ + a dₓ) + (pₓ + b dₓ)v.
The W12 expansion operations retain the full coefficients.

```text
U = X² + Y²
B = Z D⁵ − U² (A4 D² + A6 U)
```

Then u = U/D² and the axial coordinate less the polynomial sag is
B/D⁶. On a plane the signed residual has numerator H = −B. The
whole sheet is valid. For a conic let σ = sign(R) and β = 1 + K.
Use the following numerators.

```text
H = σ (U D¹⁰ + β B²) − 2 |R| B D⁶
W = |R| D⁶ − σ β B
```

Here H = 2|R| F D¹². Positive scaling and the increasing change of
parameter preserve the slope sign at a root. A contact requires
W ≥ 0. When W has only nonpositive coefficients with at least one
negative coefficient the whole interior is on the wrong side of the
sheet test. All nonnegative coefficients certify the sheet. Mixed signs
require further investigation if there may be a contact.

By [Descartes’ rule of signs](https://mathworld.wolfram.com/DescartesSignRule.html),
the number of strictly positive roots of H, counting multiplicity,
is bounded by the number of coefficient sign variations after
skipping zeros. The difference is even. Zero variations exclude an
interior contact. One variation gives a simple crossing. Its initial
sign must be positive to count as incident. With several variations
the algorithm retains all possibilities, including tangency. An
identically zero polynomial would give no isolated root and returns
a numerical error.

Test the right endpoint separately only after ruling out the interior.
Keep all coefficients through degree 6 or 12, including leading zeros.
The coefficient of highest degree evaluates the endpoint residual.
When it vanishes, the next coefficient has the opposite sign to the
derivative at b. This follows by substituting 1/v, which moves
backwards from b. Check the leading coefficient of W for the sheet
and retain equality. Zero derivative means grazing even for a triple
root. A split point belongs to its left interval only.

### Work limit and verification

Search the lower interval first. Only a proved miss permits a move
to the higher interval. When the lower bound is zero and the upper
bound exceeds 1/256, halve the upper bound. Otherwise bisect the
ordered binary64 bit patterns. This keeps the first test near ordinary
parameters instead of starting near 10⁻¹⁵⁴, which makes products of
expansions with very different exponents expensive. The tree has
at most eight initial halvings and 62 further levels, with one shared
split budget.

After one simple descending interior root is certified on the vertex
sheet, evaluate H only at each new midpoint. A positive residual
puts that root to the right and a negative residual to the left.
Equality gives an exact contact. Endpoints of the original interval
can have their own roots, so the signs at those endpoints need not
be strictly opposite. An adjacent pair suffices to enclose a single
certified incident root. If multiplicity, other roots or sheet choice remain
ambiguous there, return **Unresolved** with that interval and the
split count. Exhausting the budget also returns the first unresolved
interval. A possible contact in that interval can be spurious.
No conclusion follows about later intervals.

The [independent oracle](../tools/asphere_reference.py) constructs
the polynomial in t with rational coefficients. It counts distinct
roots on half-open intervals by Sturm variations and evaluates
sheet and derivative signs there with signed remainder sequences
(Sturm–Tarski queries). At a root r of multiplicity m the function
H′g/H has residue m g(r). Its Cauchy index therefore sums the signs
of g over distinct roots. Use g = 1 for the count, then the sheet
factor and the derivative for the two decisions. Take signs just
to the right of both endpoints to exclude the left endpoint only.
See Basu, Pollack and Roy, *Algorithms in Real Algebraic Geometry*,
second edition (Springer, 2006). Subdivision uses rational midpoints
until one root remains. Only then does it find binary64 bounds. Every resolved
classification and both bounds must agree exactly. Increasing the
budget must retain previous proofs.

```sh
cargo test --offline --locked -p meridian-core --lib conic::intersection::asphere
python3 -B -m unittest discover -s tools -p test_asphere_reference.py
python3 -B tools/check_asphere.py
```

On Debian 13 both Python 3.12 and 3.13 gave the following counts.
[Ubuntu and macOS](https://github.com/david-hoffman/meridian-optics/pull/236)
reproduced these counts and the skew results below.

| Total splits allowed | Incident | Grazing | Miss | Unresolved |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 18 | 1 | 357 | 180 |
| 16 | 22 | 3 | 374 | 157 |
| 256 | 172 | 3 | 374 | 7 |

The seven remaining intervals straddle 1/3. The oracle found three
incident contacts, two tangencies and two misses. For example, on
a plane with x = 3t, y = 0, z = 12t − 3 and A4 = 1, the choice A6 = 0
gives a tangent at t = 1/3. With A6 = −2⁻²⁵⁶ two distinct roots fall
inside the same binary64 interval. With A6 = +2⁻²⁵⁶ there is no hit.
These cases caution against using a tolerance to classify a small
residual as either a hit or a loss.

A second deterministic suite uses 192 skew launches at length scales
2⁻⁹⁰, 1 and 2⁹⁰. At 16 splits the solver proved 174 misses and left
18 unresolved. At 256 splits it confirmed all 18 incident roots and
retained all misses. A4 and A6 scale inversely with the third and
fifth powers of length. Regenerate both suites with the same command.

The W13 search is a local CPU reference. W15 adds an aperture decision.
W01 uses these results for refraction and retains surface and ray identifiers on unresolved paths.

## W14 · Test the aperture at the contact

Use [segment_with_aperture](../crates/meridian-core/src/conic/intersection.rs)
for a pure conic and a circular aperture centered on the optical
axis. Supply the clear **radius** a in metres. It must be positive
and finite. Require R² − (1 + K)a² ≥ 0 before returning a hit or
a miss. The same W12 contact can now carry a clipped flag. Check
that flag before deciding what to do with a grazing ray. A clipped
contact retains its enclosure. No outgoing direction is implied.

### Why the parameter bounds alone are insufficient

On the R = 5 m sphere take p = (4, 0, 0) m, d = (−3, 0, 3) m and
a = 3 m. The incident contact is (3, 0, 1) m at t = 1/3. The exact
tie is admitted. Raising the launch by the smallest positive
binary64 number moves the hit to a smaller t, where the height
exceeds a. Lowering it puts the hit inside. The parameter bounds
remain identical for all three launches.

An irrational root can also lie exactly on the aperture. For R = 7 m,
p = (−6, 1, 1) m and d = (12, 0, 12) m, the ray satisfies x = z − 7
and y = 1. The sphere gives 2x² + 1 = 49. At the incident root
x = −√24, so the exact height is 5 m. The two bounding parameters
place the point on opposite sides of that radius.

### Exact radial comparison

Let Q(t) = u t² + v t + w be the signed radial excess, with

```text
u = dx² + dy²
v = 2(px dx + py dy)
w = px² + py² − a²
```

Only Q > 0 clips. Use H = A t² + 2 B t + C from W12. At a root of H,

```text
A Q(t) = (A v − 2 B u)t + (A w − C u).
```

When A ≠ 0 the sign on the right follows from the W12 comparison
with a rational threshold. Keep the denominator positive and reverse
the sign for a negative slope. With zero slope only the constant
matters. Reverse the result once more for negative A. With A = 0
and B < 0, substitute t = C/(−2B) into Q and multiply by (−2B)²
before comparing. All operations use the scaled expansions from W12.

The [independent reference](../tools/segment_reference.py) instead
substitutes t = (n + m√D)/q directly into Q. After clearing
denominators its two terms are

```text
w q² + v n q + u(n² + m²D)
+ (v m q + 2u n m)√D.
```

Compare their sum exactly as in W12. Require identical aperture
status, contact kind and both binary64 bounds. The probe reports
invalid input and invalid domain together. Rust tests distinguish
the two errors.

```sh
cargo test --offline --locked -p meridian-core --lib conic::intersection
python3 -B -m unittest discover -s tools -p test_segment_aperture.py
python3 -B tools/check_aperture.py
```

On Debian 13 the following counts agreed with the oracle.
[Linux and macOS CI](https://github.com/david-hoffman/meridian-optics/pull/242)
reproduced the results.

| Suite | Incident | Grazing | Clipped incident | Clipped grazing | Miss | Invalid |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Boundary cases | 271 | 1 | 155 | 2 | 2 | 3 |
| W12 with a = abs(R) | 483 | 97 | 207 | 0 | 1,013 | 1,389 |

The second run deliberately uses the same ratio a/abs(R) across
conics. Positive K then puts the rim outside the domain. Neither
a domain error nor a numerical failure is a physically lost ray.
For W13 polynomial terms use the separate test at the isolated root in W15.
W01 uses both aperture tests in the sequential CPU trace.

## W15 · Clip the first polynomial contact

Use [asphere::segment_with_aperture](../crates/meridian-core/src/conic/intersection/asphere.rs)
with the W13 convention and a positive finite clear radius in metres.
For a conic base validate the whole disk as in W14. The A4 and A6
terms leave the base domain unchanged. Classify the first eligible
contact, including a possible grazing event, **before** considering
the aperture. If clipped, stop there. A later clear crossing cannot
stand in for the first hit. Preserve the W13 split count and bounds
for an unresolved interval.

For example, reverse the W13 three-root profile and reflect its sag.
With lengths in metres let y = 2 − 2t, x = 0, z = −7/16 + t/2 and
P = −y⁴/4 + y⁶/16 on a plane. The first incident contact near
t = 0.0696 is outside a 1 m aperture. The later incident contact
near t = 0.8729 is inside it. Searching just the part of the segment
inside the cylinder would incorrectly admit the ray.

### Compare the boundaries before rounding

Let Q be the W14 radial excess and h = a². For a contact at an
exact binary64 parameter evaluate Q directly. A purely axial ray
has constant Q. Otherwise Q is strictly convex. A negative
discriminant clips every point. For real cylinder roots, admit
exactly the closed interval between them. The right root of Q is
the descending root of −Q, so W14's exact comparison works at both
boundaries. With a double cylinder root only equality passes.

For a strict W13 bracket the selected surface contact lies inside
it and is the only interior root. First check a cylinder boundary
against the bracket endpoints. Even if another surface root coincides
with an endpoint, it cannot be the selected one. For a boundary
strictly between the endpoints, the signed surface residual is
positive before the selected contact and negative after. At either
cylinder boundary the radial variable is exactly h. This leaves a
quadratic in t at most.

```text
B = pz + t dz − h² (A4 + A6 h)
H = −B                                            for a plane base
H = sign(R) (h + (1 + K) B² − 2 R B)             for a conic base
```

Evaluate the sign of H at the cylinder root using the same quadratic
reduction as W14. No rounded root position enters the comparison.
A cylinder tangency need not be a surface tangency. With p = (−1, 1, 0),
d = (3, 0, 3), A4 = 1, A6 = 0 and a = 1, a plane-based asphere
has a simple incident contact at t = 1/3. The ray touches the cylinder
there. Moving the axial launch by the smallest binary64 step in either
direction clips it with the same two parameter bounds.

### Independent check

The [reference](../tools/asphere_reference.py) instead queries the
sign of Q at the selected surface root using the W13 Sturm–Tarski
calculation. Check the clipped flag, incidence, both parameter bounds
and agreement with the search without an aperture.

```sh
cargo test --offline --locked -p meridian-core --lib conic::intersection
python3 -B -m unittest discover -s tools -p test_asphere_aperture.py
python3 -B tools/check_asphere_aperture.py
```

On Debian 13, Python 3.12 and 3.13 produced the same counts.
[Linux and macOS CI](https://github.com/david-hoffman/meridian-optics/pull/242)
also reproduced the counts and bounds.

| Cases | Splits | Incident | Grazing | Clipped incident | Clipped grazing | Miss | Unresolved |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 245 boundaries | 0 | 0 | 0 | 0 | 0 | 0 | 245 |
| 245 boundaries | 256 | 157 | 2 | 85 | 1 | 0 | 0 |
| 748 W13 segments | 16 | 0 | 3 | 22 | 0 | 548 | 175 |
| 748 W13 segments | 256 | 51 | 3 | 139 | 0 | 548 | 7 |

For the W13 segments use half the absolute base radius, or 1 m for
a plane. The same seven intervals remain unresolved. This reference
supplies no refracted ray. W01 preserves unresolved intervals in the ray result.

## W16 · Follow a contact through refraction

The [integration checks](../crates/meridian-core/src/conic/transmission.rs)
exercise both ends of each W14 or W15 parameter interval. For each
endpoint compute the Cartesian hit in metres and evaluate the sag and
normal at its transverse coordinates. Normalize the incoming segment,
apply the scalar CPU Snell calculation and project to a fixed detector.
Require agreement to 10⁻¹² m on positions and optical path, and 10⁻¹²
per component on unit vectors. The bracket bounds and failure reasons
must match exactly.

For the [ideal refracting surface](#exact-worked-refraction), let
w = 5 − 9B/25 and L = 25 − 4B/5 in millimetres. The direction from
the hit to the focus is d′ = (−x, −y, 25 − B)/L. For an axial incident
unit vector d, (5/4)d′ − d = −5(x, y, −w)/(4L), parallel to the surface
normal. The optical path from z = −1 mm is 1 + B + (5/4)L = 32.25 mm.
Trace heights from 0 through 6 mm in steps of 0.1 mm, including the
clear rim. All 61 must reach (0, 0, 25) mm. At (3, 4) mm the same
normal with indices 1.5 to 1 gives a Snell radicand of −61/164.
Expect total internal reflection.

For the [two polynomial checks](#two-polynomial-checks) use a segment
advancing 3 mm in z. The bounds below are fractions of that segment
for the actual binary64 inputs in SI. The exact rational test evaluates
the implicit residual on each side and checks the sheet and adjacency.
The optical paths use the decimal design in millimetres.

| Launch | Lower bound | Upper bound | Optical path, mm |
| --- | ---: | ---: | ---: |
| Axial | 0.5583333333333332 | 0.5583333333333333 | 45.857066888326 |
| Skew | 0.8592081320949501 | 0.8592081320949502 | 48.335833327094 |

The skew ray travels 2.582002639410 mm before refraction, although
its axial advance is only 2.577624396285 mm. The Rust test joins the
Cartesian points and weights each distance by the corresponding index.
The [Python check](../tools/test_conic_reference.py) divides axial
advances by direction cosines. A separate 105-digit calculation of
explicit sag and its radial derivative confirmed both detector positions
and optical paths.

Check both signed sphere limits against the product trace. A tangent
on a 5 mm spherical rim is grazing at a 5 mm clear radius and clipped
at 4 mm. Keep the same hit and no outgoing ray in both cases.

```sh
python3 -B -m unittest discover -s tools -p test_conic_reference.py
cargo test --release --locked -p meridian-core --lib conic::transmission
```

These tests cover well-conditioned local refractions and specific
failure controls. They do not bound errors near a tangent or a critical
angle. W01 checks the agreement of the two endpoint refractions and
reports ambiguous results separately from physical loss.

On `f333c25`, [Linux](https://github.com/david-hoffman/meridian-optics/actions/runs/50658886775/job/156316995703)
and [macOS](https://github.com/david-hoffman/meridian-optics/actions/runs/50658886775/job/156316995299)
passed all five Rust controls in debug and release and the independent
Python checks. All 61 clear heights focused at 25 mm with an optical
path of 32.25 mm. The same seven polynomial intervals remained unresolved.
