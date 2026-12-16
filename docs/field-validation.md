# I02 · Independent field and pupil fixtures

Run `python3 tools/field_reference.py` to print the six reference rays and
apparent pupils as JSON. [The script](../tools/field_reference.py) uses
60-digit decimal arithmetic for an independent stationary optical path
calculation. It needs only Python's standard library. JSON numbers are
rounded to binary64 for comparison to the CPU solver.

## Tilted field with an internal stop

Use [Meridian's signs](optics.md) and **millimetres** throughout this fixture.
Light travels toward +z in incident air of index 1. The vectors below are
ordered (y, z) with x = 0. Positive field angle sends light toward +y. The
following synthetic system has a plane stop inside a uniform glass element.

| Interface | Vertex z | Radius | Clear radius | Index after |
| --- | ---: | ---: | ---: | ---: |
| Front | 0 | +50 | 12 | 1.5 |
| Stop | 18 | Plane | 3 | 1.5 |
| Rear | 24 | −75 | 12 | 1 |

Aim an infinite field of projected angle `atan(0.1)` at launch z = −1
and a finite field from object point (−10, −100). A chief ray passes
through the stop center. The two meridional marginal rays pass through
the stop edges at y = ±3. Include both edges in the clear aperture.

| Field | Target y | Launch y | Incident dy | Front hit y | Rear hit y | Outgoing dy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Infinite | −3 | −4.872968184092 | 0.099503719021 | −4.750351194798 | −2.412948768112 | 0.163301872692 |
| Infinite | 0 | −1.461859869342 | 0.099503719021 | −1.360009900175 | 0.453699242033 | 0.110092002284 |
| Infinite | +3 | 1.950894964420 | 0.099503719021 | 2.055120269061 | 3.311851637319 | 0.056736040583 |
| Finite | −3 | −10 | 0.057914071082 | −4.188660133353 | −2.602885971517 | 0.117297367971 |
| Finite | 0 | −10 | 0.087671776356 | −1.197670500823 | 0.399471097272 | 0.096994121818 |
| Finite | +3 | −10 | 0.117261999057 | 1.811536947218 | 3.391802431977 | 0.076383825451 |

All six transmit. Reduce only the front clear radius to 3 mm. The two
negative-edge paths now clip at the front. The other four transmit. The
mathematical target of a clipped ray describes its continuation with the
front aperture removed. Its physical path ends at the first clip.

To reproduce the statuses, aim at the specified targets. Rounding an
analytic launch to binary64 and tracing it directly can move a marginal
hit a few ulps beyond the rim. Compare the solved launch with the script
within tolerance and retrace the solver's own launch with the actual
aperture to verify the reported outcome.

To check both transverse coordinates, rotate every transverse height and
direction component y to (3y/5, 4y/5) in x and y. This gives projected
infinite angles `[atan(0.06), atan(0.08)]` and finite object coordinates
(−6, −8, −100). The marginal targets are ±(1.8, 2.4) mm. Axial coordinates
and clipping classifications are unchanged.

## Solving for a stationary path

Let H = (h, z) lie on the front, S = (target, 18) on the stop, and O at
the finite object. At signed radius R and vertex v use

```text
w = sign(R) √(R² − h²)
z = v + R − w
T = dH/dh = (1, h/w)
```

For the finite object, the variable part of optical path to S is
`|H − O| + 1.5 |S − H|`. For a plane wave replace the first term by
`I · H` where I is the incident unit vector proportional to (0.1, 1).
In the finite case set I to the unit vector along H − O. Let G be the
unit vector along S − H. The derivative vanishes at

```text
I · T − 1.5 G · T = 0.
```

Bisect this scalar residual in h between −12 and +12. For these fixtures
the derivative of the residual stays positive. In particular the term
`1.5 (T · T − (G · T)²) / |S − H|` exceeds 0.019 per mm over this bracket.
The finite-object distance adds nonnegative curvature. The remaining term
`(I_z − 1.5 G_z) z''` is bounded below by −0.012 per mm. The script verifies
opposite endpoint signs. This construction solves directly for the front hit
with the requested stop point fixed. No launch estimate or paraxial seed
enters the root search.

The internal stop has zero power. To find the rear hit (k, Z), solve
`(k − target) G_z − (Z − 18) G_y = 0` on the rear cap. For rear unit tangent
t and forward normal N = (−t_z, t_y), the outgoing direction is
`s t + √(1 − s²) N` with `s = 1.5 G · t`. These transmitted cases remain
well away from the critical angle.

## Entrance and exit pupils

Use reduced angle u = nθ and first-order powers in inverse mm. At the front,
power is 1/100 and reduced distance to the stop is 12. An incident ray
(y, u) therefore arrives at height `y_s = (22/25)y + 12u`. Extending
the incident ray to z = 150/11 makes its apparent height `(25/22)y_s`.

From the stop to the rear, a ray of reduced angle q reaches height
`y_r = y_s + 4q`. Rear power is 1/150. The emerging angle in air is
`q − y_r/150`. Backward extrapolation by 300/73 from the rear eliminates q
and gives height `(75/73)y_s`.

| Paraxial pupil | Absolute z (mm) | Radius (mm) |
| --- | ---: | ---: |
| Entrance | 150/11 ≈ 13.636363636364 | 75/22 ≈ 3.409090909091 |
| Exit | 24 − 300/73 ≈ 19.890410958904 | 225/73 ≈ 3.082191780822 |

For a finite-ray cross-check, aim two plane waves of slopes 0 and ε
through the same height 3ε on the stop. Intersect their incident lines,
then their outgoing lines. At each intersection the z value estimates
pupil location and height divided by ε estimates pupil radius. The largest
absolute discrepancy among the four quantities drops from 2.2952e−4 mm
at ε = 0.01 to 2.2953e−12 mm at ε = 1e−6. The script requires an error
ratio between 0.009 and 0.011 per decade, consistent with quadratic
convergence in a centered system.

## Geometric vignetting check

For two equal circular apertures of radius r in air, choose a parallel
field whose transverse shift over their separation is exactly r. Under
uniform area sampling of the stop, the accepted fraction is the intersection
area of two disks divided by πr². Each circular segment subtends 120°,
giving `2/3 − √3/(2π) ≈ 0.39100222`. For squared normalized radius u, the
allowed angular fraction is `acos(√u/2)/π` for u > 0. This decreases by
1/6 over the disk. Midpoints of N equal-area annuli therefore give absolute
radial quadrature error at most 1/(6N). Sampling M equally spaced azimuths
per annulus adds at most 1/M because there is one contiguous allowed arc.
This fraction assumes equal weights in the stop plane and omits Fresnel
loss and irradiance variation.

## Comparison tolerances

Use the script values for comparisons. Both bisections use up to 160 steps
and require absolute residual below 1e−36 (dimensionless at the front and
mm at the rear). Convert lengths to metres before comparing with Rust.
At the 3 mm stop, an aiming tolerance of 2e−12 times radius corresponds to
6e−15 m. For these well-conditioned rays use absolute 1e−12 m for launch,
hit and pupil coordinates and 1e−12 per unit direction component. These
budgets accommodate root error propagated across centimetre-scale gaps
and binary64 rounding. Require exact first-failure status and surface,
including after the front aperture change. The fixtures give no accuracy
guarantee for grazing, near-critical or multiple-root systems.
