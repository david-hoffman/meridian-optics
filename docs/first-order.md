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

## Reproducible checks

Run `cargo test --locked -p meridian-core first_order`. The following hand calculations use millimetres. Tests convert to SI and use an absolute tolerance of 10⁻¹² on the well-conditioned matrix entries, lengths and dimensionless results.

* **Singlet.** The two powers of 1/100 mm⁻¹ separated by a reduced gap of 10/3 mm give A = D = 29/30, B = 10/3 mm and C = −59/3000 mm⁻¹. The principal planes are +100/59 and −100/59 mm from their vertices. Independent finite ray tracing halves the launch height 14 times from 1 mm. At each step the absolute axial crossing error must fall to between 0.24 and 0.26 times its preceding value and finish below 10⁻¹² m.
* **Diverging train in immersion.** A plane enters index 1.5, a sphere of radius +100 mm at z = 30 mm exits to air, and a sphere of radius −50 mm at z = 70 mm enters index 1.25. The reduced gaps are 20 and 40 mm. Both powers are −1/200 mm⁻¹. For arbitrary input (y, u), the height at the second surface is y + 20u and its outgoing reduced angle is y/200 + 1.1u. At the third surface the height becomes 1.2y + 64u and the outgoing reduced angle becomes 0.011y + 1.42u. Hence the image EFL is −1250/11 mm and the back focus −1500/11 mm. This case checks the sign, the two unequal principal offsets and the image-index factor.
* **Afocal telescope.** Powers of 1/100 and 1/200 mm⁻¹ separated by 450 mm of index 1.5 give a reduced separation of 300 mm. A parallel ray at height y reaches the second surface at −2y. The two changes in reduced angle cancel. Increasing the separation by 10⁻¹² m must resolve negative EFL. A plane plate is a second afocal case.
* **Weak power.** A sphere of radius 5 × 10¹⁵ m into index 1.5 followed 5 mm later by a plane with no index change has both principal planes at the first vertex. This stress test checks the EFL of 1.5 × 10¹⁶ m to relative tolerance 10⁻¹² and the rear principal offset of −5 mm to absolute tolerance 10⁻¹² m.
