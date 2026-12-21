# I40 · How much light reaches the singlet?

A point source 100 mm in front of the [singlet](first-order.md#i39--where-does-a-finite-object-form-an-image)
has its paraxial image 100 mm behind the last vertex. A detector there
gives a 56.709 µm RMS radius on axis. With the selected entrance disk
illuminated by a point of constant radiant intensity, the minimum is
**18.786 µm at 98.504621 mm**. Giving the same rays equal weights
moves the minimum about 1.70 µm closer to the glass.

Use the [CPU example](../crates/meridian-core/examples/point_source.rs)
and the [independent calculation](../tools/test_point_source.py) from
the repository root.

```sh
cargo run --release --locked -p meridian-core --example point_source
cargo test --release --locked -p meridian-core --lib spot::point
cargo test --release --locked -p meridian-core --test point_source
python3 -B tools/test_point_source.py -v
```

## From object height to best focus

The object lies at (0, h, −100) mm and emits **1 W/sr** in every
direction of interest. Include rays through a 5 mm projected radius
on the first cap of the 10 mm clear-radius lens. Use geometric
transmission with no Fresnel or absorption losses. All these rays
pass. Each minimum below is fitted separately about the moving
centroid of one field.

| h (mm) | Power (mW) | Centroid y at 100 mm (mm) | RMS there (µm) | Best gap (mm) | RMS at best (µm) | Centroid y at best (mm) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| −5 | 7.771322 | +4.998242 | 78.311 | 97.899664 | 20.391 | +4.896370 |
| 0 | 7.800211 | 0 | 56.709 | 98.504621 | 18.786 | 0 |
| +5 | 7.771322 | −4.998242 | 78.311 | 97.899664 | 20.391 | −4.896370 |

These are the independent high-order integrals. The example prints
midpoint estimates from 8 × 8 to 256 × 256. The equal projected-area
control uses the same rays and changes only their weights. That
minimum approaches 98.502923 mm on axis and 97.897823 mm at ±5 mm.

## I41 · Check the saved detector

Run the [read-only preview](prescriptions.md#preview-a-finite-object)
with h = +5 mm. The command keeps the detector gap from the file.
The second radius in the table is evaluated at the predicted minimum.
The job discards a candidate inside any clear cap, even if all sampled
exits precede it. A paraxial image uses the [small-angle calculation](first-order.md#i39--where-does-a-finite-object-form-an-image)
and does not guarantee clearance or transmission.

| Rings × angles | Saved RMS (µm) | Best gap (mm) | Best RMS (µm) |
| --- | ---: | ---: | ---: |
| 128 × 16 as saved | 1754.971037 | 97.899687 | 20.390512 |
| 256 × 32 | 1754.970602 | 97.899670 | 20.390712 |
| 512 × 64 | 1754.970494 | 97.899666 | 20.390762 |
| 1024 × 128 | 1754.970466 | 97.899665 | 20.390775 |
| Independent rim integral | 1754.970457 | 97.899664 | 20.390779 |

Double `analysis.rings` and `analysis.azimuths` in a separate copy
to reproduce the refinement. In the independent integral below, also
project the rays to z = 5 + 49.152542372881356 mm. The centroid is
−2.532004877941 mm. At each doubling the error in the saved RMS
drops by about four. The last grid differs by 0.000010 µm or less
in RMS and 0.0000004 mm or less in best gap. Clipping can destroy
this convergence pattern. A dark sample set can miss a small opening.

```sh
cargo test --release --locked -p meridian-project --test point_preview
cargo test --release --locked -p meridian-cli --test point_cli
```

The project tests also place the detector at 100 mm for comparison
with the first table. They trace both signs in all three file units
and repeat the original collimated analysis afterwards. The
[entrance sampler](../crates/meridian-core/src/spot/point.rs) and
[project job](../crates/meridian-project/src/job.rs) both poll for
cancellation. An [uncertain oblique hit](batch.md#i42--can-the-aperture-settle-a-grazing-hit)
has no reliable transmission classification. The preview stops before
printing either a power or a focus.

## Incident power

Call [`spot::point_source`](../crates/meridian-core/src/spot/point.rs)
with absolute object coordinates in metres, projected radius a in
metres, rings N and azimuths M. The returned rays start at the object.
Their **unnormalized weights in steradians** give incident power in
watts when multiplied by radiant intensity in W/sr. Keep the ray order
and feed both the batch results and weights to [spot analysis](spot.md).
Later apertures can reduce valid flux. A completely blocked sample
set retains its incident flux and has no measured spot or focus.

Use the [equal-area nodes](spot.md#sampling-the-illuminated-disk) on
the transverse projection of the entrance. At each node (x,y), let
z be the first cap height and Δ = (x,y,z) − object. For planes both
derivatives are zero. For spheres use signed radius R and radial
coordinate ρ. The [projected area law](references.md#what-to-compare)
gives the weight of one sample.

```text
c = √(1 − ρ²/R²)
zₓ = x/(R c)                       zᵧ = y/(R c)
Q = Δz − zₓ Δx − zᵧ Δy
w = π/(NM) × (a/|Δ|)² × Q/|Δ|
```

The surface element has oriented area vector (−zₓ,−zᵧ,1) dx dy.
Its projection perpendicular to the incident direction supplies
Q/|Δ|. Dividing that area by distance squared gives solid angle.
An additional incidence cosine would count the projection twice.
The [existing study](imaging.md) keeps its specified projected-area
weights. This calculation does not select a law for an internal stop,
an extended object, a spectrum or the saved project format.

## Check the whole disk before sampling

A positive Q is necessary on the entire disk. Write d for the positive
axial distance from object to first vertex, b for the transverse
distance of the object from the axis and S(ρ) for the unsigned sag.
The object must precede every clear face. On a **convex** entrance
(R positive) the smallest Q at fixed ρ lies opposite the object's
transverse offset. The required distance increases with ρ. Check

```text
d > [S(a) + a b / |R|] / c(a).
```

For example, d = 0.2 mm on axis clears the single midpoint ring
at 5/√2 mm but hides the edge at 5 mm. Solving the line–sphere
quadratic to that edge gives another positive root before the target.
At tangency both roots coincide. Reject either condition.

On a **concave** entrance, check the full clear radius A, even for
a smaller selected disk. An outer portion of the cap could otherwise
intercept an incident ray first. The least Q at each ρ lies toward
the transverse offset. It is d − |R| + (R² − ρ b)/√(R² − ρ²).
The radial derivative has the sign of ρ − b. For b ≤ A, d > S(A)
already implies d > S(b). For b > A check the edge. Together require

```text
d > S(A) + (A/|R|) max(b − A, 0) / c(A).
```

The solver requires a margin above the bound of more than √ε d,
where ε = 2⁻⁵², and rejects a singular tested rim. This is a
first-face visibility test for a sequential model. It cannot rule
out intersections outside the prescribed surface order. Each direction
must reach its intended point with transverse error at most 2 × 10⁻¹² a
using the batch tracer's own normalization. Unresolved lengths, grazing
hits and nonpositive or subnormal weights fail. A coarse estimate above
2π sr cannot fit in a forward hemisphere and also fails. A smaller sum
alone cannot establish convergence.

## Two independent power checks

1. The visible disk subtends the same cone as the flat disk **through
   the actual rim**. Its distance from the source is L = 150 − √2475 mm.
   On axis, Ω = 2π(1 − L/√(L² + 25)). Putting this disk at the vertex
   instead gives 7.839286 mW, about 0.50% too high.
   For |h| = 5 mm the source projects onto the rim. In polar coordinates
   about that projection the inward half-plane has radial extent
   10 cos φ. Integrate 1 − L/√(L² + 100 cos² φ) over −π/2…π/2.
   The binomial series gives −π Σ binom(2k,k)² [−100/(16L²)]ᵏ
   starting at k = 1. Successive term magnitudes shrink by a factor
   below 0.01. Summing through k = 29 suffices here.
2. Independently integrate on that flat disk by Gauss–Legendre
   quadrature in squared radius and uniform azimuth. Trace the actual
   spherical interfaces from each incident line at z = −1 mm. Evaluate
   the variances V at 99, 100 and 101 mm and fit the vertex
   100 + (V₉₉ − V₁₀₁) / [2 (V₉₉ − 2 V₁₀₀ + V₁₀₁)] in mm. Reevaluate
   both centroid and variance there. The 55-digit 16 × 32 and 32 × 64
   calculations must agree to 10⁻³⁶ in watts and mm. The second power
   check must agree with the first to 10⁻⁴⁸ W.

At N = M = 256 require absolute error below 1.2 × 10⁻¹² W in incident
power, 4 × 10⁻⁹ and 4 × 10⁻⁷ mm in initial and final centroid y,
3 × 10⁻⁷ and 10⁻⁷ mm in the two RMS radii, and 7 × 10⁻⁶ mm in both
fitted gaps. Scale these bounds by (256/N)² on coarser grids. Require
each error to fall below 30% of its previous value or below 10⁻¹⁴ in
the same units. These bounds apply to the three clear cases only.
