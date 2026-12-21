# D03 · CPU ray batches

Run `cargo test --locked -p meridian-core` for the [entry-point example](../crates/meridian-core/src/batch.rs) and [numerical checks](../crates/meridian-core/src/tests.rs). [Optical conventions](optics.md) apply throughout. Distances use metres, vectors use right-handed x, y, z components and all computations use `f64`.

## Request and results

- `System::new` validates an immutable table of centered planes and spherical caps. It checks each pair throughout its common clear aperture. The separation is monotone in radial height, so it suffices to compare the vertices and common rim. An empty system transmits the launch state.
- `System::trace` returns terminal results on CPU. Use `Cpu.trace_batch` through the `Backend` trait for cancellation or path selection. Pass a fresh `AtomicBool` initialized to false. Setting it to true requests cancellation. The CPU polls before starting and after each ray. A cancelled batch returns only `Err(Cancelled)`. Each ray visits at most one hit per interface.
- Launch positions are arbitrary finite points in incident air (index 1). Finite directions with positive z are scaled by their largest absolute component before normalization. A zero, backwards, nonfinite or unrepresentable forward direction fails with `InvalidInput` at index 0. A forward ray with no forward intersection fails with `Miss`. The legacy `trace` convenience function fixes z at −1 mm, assumes direction +z and additionally requires the whole prescription to follow that launch plane.
- Every input keeps its slot and caller-provided ID, even after failure. Use unique IDs to select individual rays. Repeated IDs select every match. Pass `Paths::None` for terminal states alone, `Paths::Selected` for a few IDs or `Paths::All` for a full diagnostic export. Path storage grows with the total number of recorded hits. For large exports, chunk the inputs.
- An interaction records the zero-based interface index, hit position and optional outgoing unit vector. A missed surface adds no point. A clip records where the ray would hit the extended cap or plane outside the clear radius. Clips, grazing hits, total internal reflection (TIR) and non-forward refraction end the path with no outgoing direction. If the hit itself cannot be computed, there is no coordinate to record. The first failure determines the outcome. The launch and detector remain separate from the interaction list.

## Intersections and D07 tangency checks

The CPU uses a [shared radius](radius.md) for clipping and axial
sphere hits. Round the transverse norm once before comparing it with
the stored radius. The separate oblique discriminant test below has
its own uncertainty bound.

Translate coordinates to the vertex. A spherical surface of signed radius `R` satisfies `P·P/R − 2 Pz = 0` on the cap `Pz/R ≤ 1`. Its incident-side normal is the unit vector along `P/R − (0,0,1)`. Plane intersections use the positive travel distance `(z_vertex − z_start)/dz`.

For an axis-parallel ray compare `h = hypot(x,y)` directly to `|R|`. Larger heights miss. At equality the tangent lies on the equator. For heights within the sphere, use

```text
w = sqrt((|R| − h) / |R| × (1 + h/|R|))
Pz = h (h/R) / (1 + w)
```

The factored root retains separation from the equator and the rationalized sag avoids subtracting nearly equal lengths. Require the hit to lie strictly ahead of launch. A finite intersection beyond the clear aperture clips before refraction. The aperture boundary itself is included.

For oblique rays first shift the local launch point `p` along direction `d` to the nearest point to the vertex. Compute `s = −p·d/(d·d)` and `q = p + s d`. Substitute `P = q + t d` and solve

```text
a = d·d/R
b = q·d/R − dz
c = q·q/R − 2 qz
D = b² − ac
t = (−b − √D)/a
```

Use `c/(√D − b)` when `b < 0`. This root has a negative derivative, which selects incidence from the object side for either sign of curvature. Reject other hemispheres and nonpositive travel measured from the actual launch.

Near tangency, the sign of D may change under rounding. Treat the following unresolved band as grazing and use the double root `−b/a` for the diagnostic endpoint.

```text
|D| ≤ 32 × 2⁻⁵² × [b² + |a| (|q·q/R| + 2 (|pz| + |s dz|))]
```

This relative guard allows rounding in the shifts and products and still resolves small discriminants for nearly flat caps. It is an engineering tolerance. Within that band a true near miss or shallow intersection can also be labelled grazing. Extreme coordinate scales, long extrapolations and incidence very near the critical angle require additional precision studies. Outside the band negative D means a miss.

For an incident unit vector `d` and incident-side unit normal `N`, Snell's law gives the outgoing tangent `T = (n_in/n_out) [d − (d·N)N]`. If `T·T > 1`, transmission fails with TIR. Otherwise normalize `T − N √(1 − T·T)` and require positive z. Reflected paths, Fresnel loss and polarization are outside this model.

## I42 · Can the aperture settle a grazing hit?

At a resolved contact, clipping still takes precedence over refraction.
For an axial tangent, the radial position is known. An oblique hit
in the D07 band has only an estimated position. Even a small change
in D can shift the incident root by √D / |a|. Keep the grazing
diagnostic when that estimated position falls outside the aperture.
If the double root falls behind the launch or on the far hemisphere,
report a numerical failure. No valid endpoint is established there.

In mm, place a point 100 before a plane, a sphere of radius 200 at
gap g = 46.410161513774 after the plane, and air everywhere. A disk
of radius 100 sampled by one ring sends each ray through the plane at
radius 100/√2. Thus sin θ = 1/√3. The sphere centre is q = 300 + g
from the point. The perpendicular distance q/√3 is just less than
200. The incident root in the meridional plane has radius

```text
ρ = (q√2 − √(120000 − q²)) / 3 = 163.299305589 mm.
```

At a clear radius of 163.299315 mm all four samples pass in exact
arithmetic. The double root gives 163.299316186 mm, which previously
made the [point preview](point-source.md) report four clips and
zero transmitted power. The preview now names the unresolved rear
ray. At g = 46.41016151377 it resolves four hits, and at
g = 46.4101615138 it resolves four misses. These checks exercise the
tolerance for this geometry. The band is an engineering guard.
Independent exact conic contacts retain their own aperture tests.

```sh
cargo test --locked -p meridian-core --lib approximate_oblique_contacts
cargo test --locked -p meridian-core --lib an_uncertain_double_root
cargo test --locked -p meridian-project --test point_preview grazing
```

## I43 · Why one uncertain ring can change best focus

The [collimated example](../data/validation/grazing-lens.json) has two
spheres. Their signed radii are −10 and +5 mm. The indices after them
are 1.5 and 2. Six equal-area rings × four azimuths put the second
ring at height h = 2.5 mm. A meridional ray leaves the first cap
at z₁ = √(100 − h²) − 10 mm with angle
θ = asin(h/10) − asin(h/15) from +z toward +y by Snell's law.

For a second sphere of radius R centered on axis at g + R, the
line from (h, z₁) passes the centre at perpendicular distance

```text
b = h cos θ + (g + R − z₁) sin θ.
```

Tangency requires b = R. Solving for g gives 24.15625251722813 mm
to the precision of the example. The first ring transmits. All
four azimuths of the second ring fall in the D07 band. The last
four rings miss. Treating the uncertain ring as lost gave a nearly
zero RMS radius at 23.365111 mm, using only four survivors.

In the [two-field study](../data/validation/grazing-study.json),
the first surface is a plane in air. Put z₁ = 0, R = 10 mm and
θ = +30°. The +y ray at the same h is tangent at g = 10 − 2.5√3 mm.
The other azimuths have different perpendicular distances. At nonzero
x use b² + x² for squared distance to the centre, with signed y in
place of h. All 24 samples at 0° transmit. The two fields have equal
weight. One uncertain sample at +30° accounts for 1/48 of the total.
The grazing fan probe at that same height has **zero weight**.

Shortening either gap makes the perpendicular distance smaller.
The first root of these shallow secants is on the incident cap.
At the rear both examples enter a higher index, so there is
no total internal reflection there. A 10⁻⁸ mm gap
change gives a leading change of ∓2 R sin θ × 10⁻⁸ mm² in R² − b².
Either sign lies outside the numerical band in both examples.
The counts below include only positive-area rays.

| Case | Change to first gap (mm) | Transmitted | Grazing | Missed |
| --- | ---: | ---: | ---: | ---: |
| Collimated | −10⁻⁸ | 8 | 0 | 16 |
| Collimated | 0 | 4 | 4 | 16 |
| Collimated | +10⁻⁸ | 4 | 0 | 20 |
| Study at +30° | −10⁻⁸ | 20 | 0 | 4 |
| Study at +30° | 0 | 19 | 1 | 4 |
| Study at +30° | +10⁻⁸ | 19 | 0 | 5 |

At the nominal gaps the sign depends on the precision of the inputs
and direction calculation. Do not infer the continuous power loss
from the weight of an uncertain midpoint. These deliberately coarse
examples test status and propagation. They do not estimate an optimal
detector setting for a real lens.

```sh
cargo test --release --locked -p meridian-project --test study_export grazing
cargo test --release --locked -p meridian-project --lib unresolved_rays_never
cargo test --release --locked -p meridian-cli --test grazing
```

For the probe-only control, use g = 10 − 5√3 mm in the study.
Only the positive fan rim at h = 5 mm is tangent. All area nodes
transmit, focus remains available and the CLI warns about the
unresolved fan probe. See [the diagnostic exports](prescriptions.md#diagnose-an-unresolved-ray).

## Reproducible checks

Positions of well-conditioned fixtures must agree to 1e−12 m, directions to 1e−12 per component. IDs, statuses, failing surfaces and ordering must agree exactly.

| Fixture | Independent expectation |
| --- | --- |
| Parallel glass plate | With transverse unit vector (3/5, 4/5), a 30° ray has transverse direction magnitude 1/2 in air and 1/3 in glass of index 1.5. After 1 mm in air and 5 mm of glass, transverse travel is 1/√3 + 5/√8 mm. The exit direction equals the incident direction. |
| Skew spherical incidence | For R = ±13 mm, hit P = (3, 4, ±1) mm has normal N = (±3, ±4, −12)/13. With tangent U = (−4, 3, 0)/5, direction −N√3/2 + U/2 must refract to −N√8/3 + U/3 at index 1.5. Launch 4 mm before P. |
| Reversal | Propagate a skew ray through the symmetric singlet. Reverse its direction and reflect z about the lens midplane. The unchanged lens must recover the launch position and reversed transverse slopes. |
| D07 axial | For every signed radius from ±1 to ±100 mm in 1 mm increments, launch an axial ray at the full-radius aperture. Require grazing at equality, transmission one representable height inside and a miss one outside. |
| D07 oblique | In units of 2⁻¹⁰ m, a sphere of R = ±5 has normal (±3, 0, −4)/5 at (3, 0, ±1). Direction (±4, 0, 3) is tangent. Shifting launch x by ±1e−9 of that unit resolves the miss and transmission. Repeat with the 91–4140–4141 triple at scale 2⁻¹⁶ m to exercise cancellation in qz. A near-plane control with D ≈ 1e−16 must transmit. |

The mixed-batch test compares the two CPU entry points, including invalid input, clips and a miss. Additional tests check selected paths, TIR endpoints and cancellation. See the [independent file-based comparison](validation.md) for end-to-end reference calculations.
