# First-order optics

For the [reference singlet](optics.md) with a 10 mm incident beam the effective focal length is **50.847458 mm**, the back focal length is **49.152542 mm** and the nominal beam is **f/5.085**. Light entering farther from the axis crosses it sooner. The best geometric RMS detector gap near 48.6254 mm therefore differs from both first-order lengths.

## Coordinates and transfer

`meridian_core::first_order::analyze` takes a validated centered system and a finite, positive incident beam diameter in metres. The object medium is air with index 1. Each column vector consists of height y in metres and reduced angle u = n θ, with θ in radians measured from +z toward +y. Positive radius places the center of curvature toward +z. The calculation starts just before refraction at the first vertex and ends just after refraction at the last vertex. Detector placement has no effect on these quantities.

For left multiplication on the ray column, a gap of axial length t and a surface of power P have the following matrices.

```text
g = t / n                       P = (n_after − n_before) / R

T(g) = [ 1  g ]                S(P) = [  1  0 ]
       [ 0  1 ]                       [ −P  1 ]
```

Translation adds t θ to height. At the interface the forward normal makes the small angle −y/R with the axis. Linearizing Snell's law gives n_after (θ_after + y/R) = n_before (θ_before + y/R), hence u_after = u_before − P y. A plane has zero power and still changes the index used in the next gap.

The matrix M = S_last … T(g₁) S₁ has entries A, B on the first row and C, D on the second. A and D are dimensionless, B is in metres and C in inverse metres. The system power is −C. In image medium n′, an incident parallel ray exits at height A y with angle C y / n′ and reaches the axis at −A n′ / C from the last vertex.

## Cardinal points

Let h and h′ be the positions of the front and rear principal planes relative to the first and last vertices respectively. All distances are signed toward +z. Factoring M into T(−h′ / n′) S(−C) T(h) gives these quantities when the power is resolved.

| Result | Formula | Interpretation |
| --- | --- | --- |
| Effective focal length | −n′ / C | Image focal point relative to the rear principal plane |
| Back focal length | A × EFL | Same focal point relative to the last vertex |
| Front principal plane | (D − 1) / C | h from first vertex in incident air |
| Rear principal plane | (A − 1) × EFL | h′ from last vertex |
| Nominal f-number | abs(EFL) / beam diameter | Based on the configured collimated beam before clipping |

Negative back focal lengths are valid. An axial parallel bundle then has a virtual focus behind the exiting rays when extrapolated backward. The nominal f-number assumes the given diameter is illuminated. Aperture loss must be checked with the finite rays. Computing the entrance pupil of an internal stop and working f-number at a finite conjugate requires a field and pupil model.

## Numerical safeguards

The implementation accumulates A − 1 and D − 1 separately to preserve small principal-plane offsets even when A or D rounds to one. The effective power is a sum of contributions −Pᵢ Aᵢ, with Aᵢ evaluated at the corresponding interface. For N interfaces and ε = 2⁻⁵² the implementation treats |C| ≤ 8 N ε Σ |Pᵢ Aᵢ| as afocal at working precision. The result retains the matrix and omits all focal data. The relative threshold allows a very weak isolated power while suppressing spurious finite focal lengths from cancellation in a telescope. A nearly afocal design can be highly sensitive to the input precision.

All elementary matrices have determinant one. A nonfinite determinant or |AD − BC − 1| greater than √ε signals severe numerical loss. The solver reports a numerical error in this case and for nonfinite focal results. These are diagnostic checks. Accuracy outside the tested designs requires separate verification.

## U41 · Can the detector reach paraxial focus?

For the collimated 1.0 model, the requested gap is the signed back focal
length `−n′ A/C` measured from the last vertex in the image medium. The
command uses the paraxial solution independently of clipping or sampled
RMS. A negative EFL alone cannot disqualify it. The sign of A matters too.

A small positive computed gap can represent contact. For example, a
+18 mm spherical face from air into index 1.5 followed by a plane 54 mm
away puts the paraxial focus exactly at the plane. Rounding during the
transfer can leave a residual of about 6.3 × 10⁻¹⁸ m. Testing that residual
against zero would allow an unresolved placement.

`Design::paraxial_gap_m()` checks the computed gap and its conversion to
file units and back. It returns the original binary64 BFL in metres if
the position is resolved. The worker can prepare eligibility with the
rest of the display. On activation `Editor::set_paraxial_focus()` repeats
the check against the committed design and changes only the final gap
through the usual compiler and history. An identical SI position or an
unchanged file value creates no revision. No tolerance applies to the
distance from the current detector position. For example, the singlet's
stored 49.152542372881356 mm differs by one binary64 step from the
computed 49.15254237288135 mm. One explicit edit can move between them.

### Resolution test

The check bounds the first matrix column from independent intervals for
the initial height and reduced angle, A = 1 and C = 0. Each translation
updates A by `(t/n) C`. Each powered interface updates C by `−P A`.
The extrema of each update occur at interval endpoints because the
expression is affine in each argument separately. Each fused multiply-add
rounds once. Expanding the resulting minimum down and maximum up by one
representable number gives outward bounds. The uncertainty accumulates
with the operations and surface powers, including cancellation in A and C.

Length intervals include the neighboring binary64 file values, the
unit scale and rounding of their product. Each translation also includes
the actual difference between compiled vertices. For a nonzero index
change, the bound on each decimal index's rounding error is half the
larger adjacent spacing. Incident air is exactly 1. Equal stored indices
denote identical media for this test and give exactly zero power.
For adjacent indices, rounding preserves their order, so an interval
for the magnitude of one interface power can include zero. Only the
signs of the final A and C need to be resolved.

A and C must have resolved opposite signs. This gives a lower bound on
forward BFL from the smallest possible `n′ |A|` and largest `|C|`. For
each positive-radius cap, the highest rim is bounded using the largest
height h and the smallest radius R. With `u = min(h/R, 1)`, the sag is
`h u / (1 + sqrt(1 − u²))`, at most h. A plane or a negative-radius cap
has its maximum z at its vertex. The lowest plausible detector z, including
file conversion, must strictly exceed every vertex and rim upper bound.

This is a conservative numerical guard. It may decline a real but
unresolved clearance, especially in a long train, near an afocal
cancellation or close to a rim. It supplies no physical tolerance for
assembly or manufacture. It leaves signed first-order reports unchanged.

## Reproducible checks

### Independent detector placement checks

Run `cargo test --locked -p meridian-project --test prescription paraxial`.
The [tests](../crates/meridian-project/tests/prescription.rs) exercise the
editor action on 13 synthetic inputs. Distances below are in millimetres.
At the rear surface let L be the signed distance to the first surface's
focus. Refraction gives `BFL = n′ / (n/L + (n′ − n)/R)`, with zero surface
power for a plane. This gives an independent check by axial conjugates.

* A +50 front radius into index 1.5 focuses at 150. At spacing 5, a −50 rear radius into index 1.25 gives BFL = 7250/89. With a −100 rear radius into air at spacing t, BFL = 200(150 − t)/(450 − t). At t = 200 the focus is virtual (−40). At t = 450 the system is afocal. At t = 500 the focus lies ahead (+1400) despite the negative EFL.
* A +225 front radius into index 6 focuses at 270. Its rim at height 180 reaches z = 90. A narrow rear plane to air at 54 + d gives BFL = 36 − d/6 and detector z = 90 + 5d/6. For d = −10⁻⁹, 0 and +10⁻⁹, only the last position clears the front rim. Repeat the same physical design in m, mm and µm.

The 10⁻¹⁴ m tolerance on accepted gaps is below the smallest tested
change in BFL. Acceptance itself must match exactly. These cases check
placement and unit conversion. They establish no general clearance tolerance.

A separate development sweep used rational axial conjugates on decimal
inputs. For each positive spherical radius R and candidate detector
distance D from that vertex, the exact clearance test for 0 < D ≤ R is
`D(2R − D) > h²`. A distance greater than R clears the entire cap.
The sweep checked the predicted focus and the actual SI and file positions
against all surfaces. Among 11,034 designs the action rejected all 9,631
invalid targets and accepted 1,251 clear targets, including three exact
no-ops. It declined another 131 nominal positives within a spacing
perturbation of 10⁻¹¹ mm from contact and 21 near afocal cancellation.
Those counts describe a one-time stress test. The small reproducible
fixtures above cover the key acceptance boundaries.

### Transfer matrix checks

Run `cargo test --locked -p meridian-core first_order`. The following hand calculations use millimetres. Tests convert to SI and use an absolute tolerance of 10⁻¹² on the well-conditioned matrix entries, lengths and dimensionless results.

* **Singlet.** The two powers of 1/100 mm⁻¹ separated by a reduced gap of 10/3 mm give A = D = 29/30, B = 10/3 mm and C = −59/3000 mm⁻¹. The principal planes are +100/59 and −100/59 mm from their vertices. Independent finite ray tracing halves the launch height 14 times from 1 mm. At each step the absolute axial crossing error must fall to between 0.24 and 0.26 times its preceding value and finish below 10⁻¹² m.
* **Diverging train in immersion.** A plane enters index 1.5, a sphere of radius +100 mm at z = 30 mm exits to air, and a sphere of radius −50 mm at z = 70 mm enters index 1.25. The reduced gaps are 20 and 40 mm. Both powers are −1/200 mm⁻¹. For arbitrary input (y, u), the height at the second surface is y + 20u and its outgoing reduced angle is y/200 + 1.1u. At the third surface the height becomes 1.2y + 64u and the outgoing reduced angle becomes 0.011y + 1.42u. Hence the image EFL is −1250/11 mm and the back focus −1500/11 mm. This case checks the sign, the two unequal principal offsets and the image-index factor.
* **Afocal telescope.** Powers of 1/100 and 1/200 mm⁻¹ separated by 450 mm of index 1.5 give a reduced separation of 300 mm. A parallel ray at height y reaches the second surface at −2y. The two changes in reduced angle cancel. Increasing the separation by 10⁻¹² m must resolve negative EFL. A plane plate is a second afocal case.
* **Weak power.** A sphere of radius 5 × 10¹⁵ m into index 1.5 followed 5 mm later by a plane with no index change has both principal planes at the first vertex. This stress test checks the EFL of 1.5 × 10¹⁶ m to relative tolerance 10⁻¹² and the rear principal offset of −5 mm to absolute tolerance 10⁻¹² m.
