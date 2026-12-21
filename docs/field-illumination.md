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
off-axis field and dispersive pupils remain open.
