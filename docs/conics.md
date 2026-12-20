# W04 · Independent reference for centered conic and polynomial surfaces

The [offline reference](../tools/conic_reference.py) defines a set of
checks for W01. A clear aperture can exceed the magnitude of the
vertex radius. A surface can intersect a detector between the axis
and the rim. Even a single ray can enter the same polynomial surface
twice. The examples below distinguish these cases before extending
the [sphere and plane engine](batch.md).

Meridian's current project formats and CPU and GPU traces still
support only planes and spheres. W01 and W02 depend on I05. The
tests below establish reference values for the specified geometry.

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

The standard-library reference uses 80-digit Decimal, analytic axial hits, hand-selected brackets for the skew and polynomial bump roots, an explicit sag check, two symmetric sag derivatives at ±10⁻²² mm and tangential momentum continuity. It checks 61 pupil radii for exact focus. The seven tests verify the published JSON and cover binary64 refraction, both sphere sheets, the constant-residual miss, domain and rim behavior, SI conversion and the two entering roots. The axial and skew detector coordinates are pinned to an independent 102-digit direct-sag secant solve with radial and azimuthal tangent refraction. Its 31-significant-digit coordinates are compared within 10⁻³⁰ mm in the Decimal calculation only. Linux Python 3.12.14 and 3.13.5 passed and produced the same 28-significant-digit JSON. The near-zero detector residues in the exact case are Decimal roundoff. No Rust aspheric implementation or desktop behavior is claimed.

For the specified well-conditioned CPU examples use existing absolute tolerances of 10⁻¹² m per position component, 10⁻¹² per unit normal and direction component, and exact identity, order, status and first surface. Check near-axis results against the paraxial limit. Keep analytic topology checks separate from error budgets. These examples supply neither a global error bound near grazing rays nor a general-purpose polynomial root solver.
