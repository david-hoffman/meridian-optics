# W05 · Signed phase on a planar pupil

Moving the reference focus downstream by 0.1 mm gives **−1.23824435 waves**
at the rim of this pupil. Reversing the shift gives +1.24317030 waves. The
signed samples catch reversals that RMS alone would miss.

Run the [independent calculation](../tools/wavefront_reference.py) and its
[checks](../tools/test_wavefront_reference.py) from the repository root.
Both use only Python's standard library.

```sh
python3 tools/wavefront_reference.py
python3 -m unittest discover -s tools -p test_wavefront_reference.py -v
```

## Geometry and phase

Use right-handed coordinates with light traveling toward +z. The exit pupil
is a uniformly weighted disk of radius a = 5 mm in the plane z = 0. Its
center is the origin. The medium has constant refractive index n = 1.25.
The vacuum wavelength λ₀ = 500 nm corresponds to 400 nm in the medium.
Lengths in the program and its JSON output use metres.

An ideal spherical wave converges to (0, 0, F) with F = 50 mm. Hold this
wave fixed. The reference sphere has center (0, 0, B), radius B and vertex
at the origin, where B = F + Δ. Positive Δ moves the reference center
downstream. **Evaluate both waves at the same points on the flat pupil.**
The sphere specifies the reference phase. Sampling points along that curved
surface would be a different calculation.

Use the phasor exp(iφ − iωt). A positive optical path difference (OPD)
increases unwrapped phase by 2π OPD/λ₀. At pupil radius r = √(x² + y²)
define L(z) = √(z² + r²). The converging wave must cancel the extra optical
path to its focus. Its phase path relative to the chief is −n[L(F) − F].
Subtract the corresponding reference phase path and add any relative chief
offset p in waves.

```text
W = p + (n/λ₀) [(L(B) − B) − (L(F) − F)]
  = p − (n Δ/λ₀) [r/(L(F) + F)] [r/(L(B) + B)] [1 + (F + B)/(L(F) + L(B))]
OPD = λ₀ W                         φ = 2π W
```

The second form preserves weak defocus near equal distances. Even at
Δ = 10⁻²⁰ m the signed rim value is −1.240702447502716 × 10⁻¹⁶ waves.
The spherical examples use p = 0. Matching the chief phase does not remove the mean.
The tests add 2.25 waves to check that only piston and raw RMS change among
the reported coefficients and RMS values. Keep the full signed phase even
when its magnitude exceeds one cycle.

## Disk modes and predicted values

Let X = x/a, Y = y/a and u = X² + Y². Use the mean over the full projected
disk, equivalently uniform u in [0, 1] and uniform azimuth. The four real
Zernike modes in order are 1, 2X, 2Y and √3(2u − 1). Each has unit RMS.
Project W onto each by averaging their product. Compute RMS directly from
the samples before removal, after subtracting the piston, and after also
subtracting both tilts. Retain defocus in all three RMS values.

The separate imposed phase combines a quarter-wave piston, linear OPD
n(0.00002x − 0.00001y) and a centered quadratic √3(u − 1/2)/16 in waves.
The +x rim exceeds the −x rim by 1/2 wave. The +y rim is lower than the
−y rim by 1/4 wave. These differences test orientation independently of
the mode projections. At +x the unwrapped phase is +3.48168003438 rad,
greater than π.

| Case | Piston | x tilt | y tilt | Defocus | Raw RMS | Without piston | Without piston and tilts |
|---|---:|---:|---:|---:|---:|---:|---:|
| Ideal, Δ = 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Downstream, Δ = +0.1 mm | −0.62065923 | 0 | 0 | −0.35744815 | 0.71623148 | 0.35744881 | 0.35744881 |
| Upstream, Δ = −0.1 mm | 0.62313448 | 0 | 0 | 0.35887012 | 0.71908610 | 0.35887079 | 0.35887079 |
| Imposed | 1/4 | 1/8 | −1/16 | 1/32 | √85/32 | √21/32 | 1/32 |

All entries are in waves. A difference of two spherical phases contains
higher radial orders, so its centered RMS can exceed the magnitude of the
defocus coefficient.

## Convergence and limits

The calculation uses two Gauss points in each of 64 equal panels in u and
eight equally spaced azimuths per radius, or 1,024 equally weighted samples.
Eight angles integrate the angular harmonics here, which have order at most
two after multiplication. The independent test expands each L(z) in powers
of u through degree 16 using 55-digit decimal arithmetic. The expansion
parameter (a/z)² is below 0.011. The combined omitted terms are bounded by
(2500 × 100.1) × 0.011¹⁷ / (1 − 0.011) < 2 × 10⁻²⁸ waves using mm.
Integrate each uʲ term as 1/(j+1), including in the squared series.

For both nonzero shifts, each doubling from 2 to 64 panels must reduce the
piston-removed RMS error by a factor near 16. Require successive error
ratios of 0.055–0.070 and final coefficient and RMS errors at most 10⁻¹²
waves. Check the signed rim values within 10⁻¹⁴ waves. Invalid focal
geometry, nonpositive index or wavelength, out-of-disk radii, invalid panel
counts and non-finite pupil samples must fail.

These prescribed phases on an unobscured disk give no sampling guarantee
for other phase maps. W03 covers diffraction and image contrast.

## W18 · Signed phase on a traced plane

Use the [worked singlet](optics.md) with constant indices and a vacuum
wavelength of 587.5618 nm. At 1 mm beyond the rear vertex the 5 mm
on-axis marginal ray has **−3.22844952 waves** relative to the axial
ray, with the sphere centered at paraxial focus. The absolute optical
paths to the two distinct hits on the focal plane differ by **+5.88038 µm**.
Those paths terminate at different points from the ones used here.

The [CPU API](../crates/meridian-core/src/wavefront.rs) uses a common
plane wave in air. Give it a system at the chosen wavelength, a reference
launch, an observation gap, a focus gap and the vacuum wavelength, all
in metres. Both gaps start at the rear vertex or, for an empty system,
the launch plane. The reference sphere is centered at C, where the
reference ray meets the downstream focus plane. The observation plane
must be beyond each exit hit in the same homogeneous image medium.

Call the two launch positions P and P₀. They share a z coordinate and
an incident unit direction d. Let A and A₀ be the corresponding hits on
the observation plane and L and L₀ the [optical lengths](optics.md#w17--optical-length-to-the-detector)
to those hits. Subscript 0 denotes the reference ray. At image index n
the signed phase in the W05 convention is

```text
OPD = d · (P − P₀) + (L − L₀) + n (|C − A| − |C − A₀|)
W   = OPD / λ₀                φ = 2π W
```

The first term accounts for different launch phases on the same tilted
plane wave. The plus sign in the last term subtracts the phase of the
converging reference sphere. Keep the full signed result, including
tilt and defocus. Evaluate the distance difference by dividing
(A₀ − A) · [(C − A) + (C − A₀)] by the sum of the radii. Only the
transverse terms enter the numerator. Use the difference of the specified
gaps for axial separation to avoid rounding at a large absolute z.

### Reproduce the signed samples

```sh
cargo run --offline --locked -q -p meridian-core --example wavefront
python3 -B tools/test_wavefront_plane.py -v
cargo test --offline --locked -p meridian-core --test wavefront
```

The [example](../crates/meridian-core/examples/wavefront.rs) prints CSV.
Launch from z = −1 mm along (s, 0, 1) before normalization. The reference
ray starts at (−s, 0) mm to pass through the front vertex. Add (u, v)
in mm for a sample. Define the focus gap as 2900/59 mm plus the shift.

| Slope s | Offset (u, v) in mm | Shift (mm) | Unwrapped waves |
| ---: | ---: | ---: | ---: |
| 0 | (5, 0) | −0.1 | −2.41303982 |
| 0 | (5, 0) | 0 | −3.22844952 |
| 0 | (5, 0) | +0.1 | −4.04050362 |
| 0.05 | (5, 0) | 0 | −2.62087505 |
| 0.05 | (−5, 0) | 0 | −7.10620227 |
| 0.05 | (0, 5) | 0 | −4.01154922 |

For the fourth row the launch, path and sphere terms are +249.688085,
−255.047910 and +3.819899 µm. Omitting the launch term changes the
answer by more than 400 waves. Another control uses a flat interface
into n = 1.5 with equal optical paths. Sphere radii of 5 and 4 mm
give +1.5 mm of OPD or +3,000 waves at 500 nm in vacuum.

The [60-digit calculation](../tools/test_wavefront_plane.py) projects
the sphere center onto each ray, finds the cap from the half chord
and conserves tangential optical momentum. It checks the coordinates
within 10⁻¹² m and all three phase outputs within the equivalent of
10⁻⁸ waves across 729 combinations of slope, shift and offset. These
tolerances apply to the fixtures. Report an unresolved path if a single
floating-point step at either optical length exceeds 10⁻⁸ waves.
Passing this check alone cannot bound accumulated tracing errors.
Keep transverse coordinates close enough to the optical axis that the
launch offsets and differences from the sphere center remain resolvable.

A failed reference prevents evaluation. Each lost sample keeps its ray
ID and first failure, with no phase. This calculation follows one ray
branch. The caller chooses the reference and plane. The grid carries
no area or flux weights. W20 adds a paraxial exit pupil and W22 adds
finite object points. W19 uses explicit plane-wave launch coordinates.

## W19 · Modes over the launch disk

For the [W18 singlet](#w18--signed-phase-on-a-traced-plane), changing
the incident x slope from +0.05 to −0.05 reverses the fitted x tilt.
The residual stays at 0.39747772 waves. The fit uses uniform projected
area on the **launch disk**, centered on the chosen reference ray. Each
ray carries its signed phase from the common observation plane back
to its launch label. A 5 mm on-axis rim maps to about 4.726 mm at
that plane. These are different coordinates and different area measures.

The [CPU projection](../crates/meridian-core/src/wavefront/disk.rs)
uses the four real W05 modes in the same order and normalization.
Write X and Y for the transverse offsets from the reference launch
divided by the launch radius. For each phase W in waves, average W
times each mode over the disk. The modes are orthonormal with the
probability measure du dθ/(2π), where u = X² + Y². The coefficients
are signed and the piston is the mean, even though W is referenced
to a single ray.

Use P equal panels in u. Panel j from zero contributes the two nodes
(j + 1/2 ± √3/6)/P. At each node, sample A azimuths equally spaced
from +x toward +y, starting at zero. Each of the 2PA samples has
weight 1/(2PA). Accumulate coefficients with compensated sums. In a
second pass evaluate all four RMS values directly from the samples.
The final residual removes piston, both tilts and defocus. Subtracting
large integrated energies can lose a small residual. A unit piston
with an added 10⁻⁹-wave RMS astigmatism tests this case.

### Reproduce the projection

```sh
cargo run --offline --locked -q -p meridian-core --example launch_disk
python3 -B tools/test_launch_disk.py -v
cargo test --offline --locked -p meridian-core --test launch_disk
```

The [CSV example](../crates/meridian-core/examples/launch_disk.rs) varies
the field slope and reference focus shift from W18. At 128 panels and
32 azimuths the following values are in waves. The y tilt is zero
within 10⁻⁸ waves in these examples.

| Slope | Shift (mm) | Piston | x tilt | Defocus | Raw RMS | Without piston | Without piston and tilts | Residual |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | −1.07481281 | 0 | −0.93151215 | 1.44261264 | 0.96224147 | 0.96224147 | 0.24123383 |
| +0.05 | 0 | −1.68144672 | +0.74922460 | −1.28054865 | 2.27736558 | 1.53594625 | 1.34081818 | 0.39747772 |
| −0.05 | 0 | −1.68144672 | −0.74922460 | −1.28054865 | 2.27736558 | 1.53594625 | 1.34081818 | 0.39747772 |
| 0 | +0.1 | −1.48235868 | 0 | −1.16593360 | 1.90122459 | 1.19049052 | 1.19049052 | 0.24055461 |

### Independent checks and limits

The [60-digit calculation](../tools/test_launch_disk.py) traces the
reference and sample rays with the independent W18 geometry. It uses
Gauss–Legendre quadrature on the full u interval with 8, 16 and 32
nodes and twice as many azimuths. It derives residuals from the mean
square and the squared fitted coefficients. The Rust example refines
from 8 × 8 to 128 × 32 panels and angles in five steps. For each of
the four cases, require at least an eightfold decrease in the largest
error at each step and at most 10⁻⁸ waves at the final grid. The worst
final discrepancy on Linux was 4.494 × 10⁻¹⁰ waves.

An [analytic control](../crates/meridian-core/tests/launch_disk.rs)
traces a tilted plane wave in air and integrates a degree-30 expansion
of its reference sphere using exact disk moments. Rotating the incident
direction from (3, 4, 12) to (−4, 3, 12) rotates the signed tilt pair
from (0.40366618, 0.53822157) to (−0.53822157, 0.40366618) waves.

Refine radius and angle separately when interpreting a new phase map.
A single panel can fit u² with just piston and defocus at both nodes,
although the true residual is 1/√180 waves. Four angles overestimate
the RMS of √6 (X² − Y²) by a factor of √2. Eight give unit RMS.

The API requires a positive normal radius in metres, at least one panel
and three angles, and at most 1,048,576 samples. It rejects launch offsets
that move by more than 10⁻¹² of the radius in either coordinate after
rounding. A failed sample stops the projection and identifies the ray.
No node is on the rim. A clear sample grid cannot prove absence of
vignetting. A call with cancellation discards partial results. W02 still
needs pupil weights for obscured regions and finite fields.
These launch-area coefficients cannot establish image contrast.

## W20 · Phase at the exit pupil

[W27](field-illumination.md) uses the same plane to check how a tilted
beam changes the illuminated footprint and its irradiance.

For the W18 singlet the 5 mm marginal ray has **−3.23763607 waves**
at the virtual exit pupil. The value at the physical plane 1 mm
behind the glass was −3.22844952 waves. Moving the evaluation plane
changes where the ray and the converging reference sphere are compared.

Create a W18 reference with indices evaluated at the vacuum wavelength
and a physical observation plane clear of every exit hit. Call
[`exit_pupil(stop)`](../crates/meridian-core/src/wavefront/pupil.rs)
with the zero-based stop index. Its `geometry()` gives the axial coordinate
and clear radius of the paraxial image. Call `sample(id, [x, y])` with
absolute launch coordinates in metres. The physical trace still ends
on the original plane. The separate pupil point carries position and
unwrapped phase. A lost ray has no pupil point.

### Geometry and sign

Use the [stop imaging](field.md) matrix from the stop through the
rear surface, in height and reduced angle. Let B and D denote its
second column, a the clear stop radius and n the image index. The
signed pupil gap from the rear vertex is gₑ = −nB/D and the paraxial
radius is a/|D|. The singlet has B = 10/3 mm and D = 29/30. The
front stop images to z = 45/29 mm with radius 300/29 mm. This is the
image of the full 10 mm radius, even though our launch offsets only
span 5 mm.

For a transmitted ray at A on the physical plane with gap g, unit
exit direction q and optical path L, use

```text
t = (gₑ − g) / q_z
E = A + t q
Lₑ = L + n t
```

Continue the reference ray separately. Substitute both projected
points and lengths into W18, keeping the incident term and the same
sphere center C. Use the difference of the specified focus and pupil
gaps in the sphere calculation. A virtual image uses a negative t,
continuing the outgoing ray in the image medium without a second
pass through glass. For the axial 5 mm ray from z = 6 mm,
t = −4.47036440 mm and xₑ = 5.16950603 mm.

### Reproduce the check

```sh
cargo run --locked --offline -q -p meridian-core --example exit_pupil
cargo test --locked --offline -p meridian-core --test exit_pupil
python3 -B tools/test_exit_pupil.py -v
```

The [example](../crates/meridian-core/examples/exit_pupil.rs) uses the
same slopes, focus shifts and launch offsets as W18. Each result is
computed twice, via the physical planes at z = 6 and 10 mm. At u = 5 mm
and v = 0 the reference results are

| Incident slope | Focus shift (mm) | Pupil x (mm) | OPD (µm) | Waves |
| ---: | ---: | ---: | ---: | ---: |
| 0 | −0.1 | 5.16950603 | −1.42194621 | −2.42007939 |
| 0 | 0 | 5.16950603 | −1.90231128 | −3.23763607 |
| 0 | +0.1 | 5.16950603 | −2.38086643 | −4.05211236 |
| +0.05 | 0 | 5.17432720 | −1.54277210 | −2.62571886 |
| −0.05 | 0 | 5.16713662 | −4.19260001 | −7.13558983 |

The [70-digit calculation](../tools/test_exit_pupil.py) solves both
sphere quadratics, refracts by vector Snell and continues directly
from the rear cap. Compare 1,458 samples within 10⁻¹² m in position
and radius and 10⁻⁸ waves in each reported phase unit. On Linux
the largest phase error was 5.482 × 10⁻¹² waves. The two routes
differed by at most 6.090 × 10⁻¹² waves.

An [immersed control](../crates/meridian-core/tests/exit_pupil.rs)
puts a 1.01 mm radius stop on a plane into index 1.5. At z = 100 mm
a −10 mm radius refracts into index 1.2. The stop has a real image
at z = 180 mm. Use an axial reference with C at z = 220 mm.
A ray at x = 1 mm emerges at z = 90 + √99 mm. Its incidence and
transmission sines are 1/10 and 1/8. It reaches xₑ = −1.01451909 mm
with OPD +30.81184442 µm, or +52.44017636 waves at 587.5618 nm.
The physical apertures passed this ray. The paraxial radius does
not clip it again. Changing the rear radius to −20 mm puts the
pupil at infinity.

### Resolution and limits

Both W18 and W20 reject phase inputs that cannot resolve 10⁻⁸ waves.
For a curved hit, check the spacing at the larger absolute vertex or
hit z times the larger adjacent index. Even a zero-sag reference can
fail this conservative test during construction. Translating a 5 mm
radius to z = 2⁴² m rounded a 1 mm sag to 0.9765625 mm, changing
phase by over 17 waves before the guard. A translated plane plate
with exactly representable thickness still gives +4,000 waves for
a 6–8–10 mm sphere triangle at 500 nm.

Check the spacing of the absolute paths, launch terms, signed
continuation, projected paths, sphere contribution, final OPD and
waves. A short result can hide a coarse term after cancellation.
These are necessary resolution checks. They cannot bound accumulated
intersection, refraction or near-singular imaging error.

A finite pupil and a sphere center downstream of both planes are
required. The result follows one geometric ray branch, with no caustic
phase correction. The immersed example crosses a focus. Its signed
path checks the geometry only. Pupil distortion, flux, vignetting
and coherent combination of multiple branches require separate models
before predicting diffraction.

## W21 · Is the focus beyond the pupil?

A rounded pupil coordinate can put the center of the reference sphere
on the wrong side of the stop image. For a 13.671875 mm thick lens
with a plane stop, index 1.5, rear radius −3.90625 mm and air behind
it, the exact image gap is 54.6875 mm. The computed gap rounds three
binary64 steps below the exact value. Comparing only the reported
positions admitted a center exactly on the pupil and two upstream
neighbors. The same error can be much larger near collimation.

Use a unit reduced angle from the stop center. Start with B = 0 m
and D = 1. For each subsequent surface propagate through thickness
t in index n and apply power P = (n′ − n)/R, zero on a plane.

```text
B ← B + (t/n) D
D ← D − P B
```

At the requested focus gap f the height times the final index is
H = n′B + fD = D(f − gₑ). Require H and D to have the same strict sign.
This checks ordering without dividing by D. The [interval arithmetic](../crates/meridian-core/src/span.rs)
starts with the supplied binary64 inputs and expands each rounded
endpoint outwards by one representable step. A sign interval touching
zero cannot authorize a sample. Keep the existing comparisons on the
returned gap and absolute coordinates too. A center just beyond the
true pupil can return `InvalidFocus` if the separation is unresolved.

Run `cargo test --locked -p meridian-core --test exit_pupil`.
The [controls](../crates/meridian-core/tests/exit_pupil.rs) use exact
binary fractions, an axial launch, a 1/1024 m observation gap and
500 nm vacuum wavelength. All distances in this table are metres.

| Stop and suffix | B | D | Final index | Exact gap |
| --- | ---: | ---: | ---: | ---: |
| Front plane, rear power 128/m at 7/512 | 7/768 | −1/6 | 1 | 7/128 |
| Internal plane, powers 128/m at 19/512 and 33/512 | −1/32 | +1/4 | 5/4 | 5/32 |

In the second case the first powered surface leaves a reduced angle
of −15/4. Propagation by 7/384 m in reduced coordinates gives
B = 19/512 − (15/4)(7/384) = −1/32 m. The old gap was 19 steps low.
Both prescriptions reject coincidence and every intervening upstream
neighbor. A center 1/1024 m beyond each pupil passes.

For a separate cancellation check set u = 2⁻ᵏ and L = u/256 m for
k = 0 through 44. Use the first lens with thickness (3 + u)L and
rear radius −L. Then D = −u/3 and gₑ = (6 + 2u)/256 m exactly.
All 45 cases reject equality and the immediately smaller gap, and
accept twice the exact gap. These synthetic scales test arithmetic.
The sign test certifies ordering only. In particular the reported
paraxial gap can still lose precision when D is small. It does not
supply an error bound on phase or change the reported pupil geometry.

### Independent slope check

Run `python3 -B tools/test_exit_pupil.py -v`. The
[rational calculation](../tools/test_exit_pupil.py) propagates
physical slopes rather than reduced angles. At height y the paraxial
normal has slope a = −y/R. Refraction changes slope s to
a + (n/n′)(s − a). The exact axis crossing is −y/s after the last
refraction. Enumerate 1,714 three-surface systems with finite nonzero
gaps of magnitude at most 2 m. Compare the [CPU probe](../crates/meridian-core/examples/pupil_order_probe.rs)
to those crossings at 3,691 focus positions.

| Position | Cases | Required outcome |
| --- | ---: | --- |
| At or upstream of the exact pupil | 1,036 | Reject every case |
| Separated downstream control | 1,714 | Accept every case |
| Downstream neighbor within rounding uncertainty | 941 | Allow conservative rejection |

Before W21 the first group included 40 false acceptances on Linux.
The corrected debug and release builds rejected all 1,036 and passed
all 1,714 separated controls. They also rejected all 941 downstream
neighbors. Use a resolvable separation for physical work.

## W22 · One finite object point

For a finite source, **keep the launch point fixed and vary direction**.
For a plane wave, keep direction fixed and vary launch position. The
distinction matters even in air. A field-dependent phase ramp at the
stop would count part of the point source's incident path twice.

Create a [reference](../crates/meridian-core/src/wavefront.rs) with a
ray leaving the object in air. Use `sample_from_point(id, direction)`
on the reference or its [exit pupil](../crates/meridian-core/src/wavefront/pupil.rs).
Pass a direction toward the lens, such as the launch direction from
an [aimed ray](field.md) at the same object point. The kernel normalizes
it. The caller chooses the reference ray. For a chief reference, aim
at the stop center. `sample(id, xy)` retains the W18 plane-wave convention.

Let L be the optical path from the common point to P, with signed
continuation through the image medium if evaluating at the pupil.
For reference path L₀ to P₀ and reference sphere center C, use

```text
OPD = L − L₀ + n′ (|C − P| − |C − P₀|)
waves = OPD / λ₀
```

The common origin contributes no initial phase difference. The trace
retains the physical detector hit even for a virtual pupil. A clipped
or invalid direction keeps the ray ID and its failure, without a phase.

### Reproduce the comparison

```sh
cargo test --locked --offline -p meridian-core --test finite_source
cargo run --locked --offline -q -p meridian-core --example finite_source
python3 -B tools/test_finite_source.py -v
```

The [example](../crates/meridian-core/examples/finite_source.rs) aims
253 rays from (−3, 0, −4) mm at a 0.5 mm grid within 4.5 mm of the
stop center. The stop is a plane at z = 0 entering index 1.5. A plane
at z = 6 mm exits into index 1.25. Use 500 nm in vacuum, a focus gap
of 10 mm, and detector gaps of 2 and 8 mm. The exit pupil lies 5 mm
before the rear face. The detector positions change the plane phase.
The projected pupil phase should agree from either detector.

The [70-digit reference](../tools/test_finite_source.py) starts with
the distance from the object to each known stop hit. The transverse
optical momentum **p** equals the transverse incident unit direction
in air and remains constant across these plane interfaces. For each
signed axial distance h through index n, compute

```text
p_z = √(n² − |p|²)
transverse advance = h p / p_z
optical length increment = h n² / p_z
```

Add the advance to the **actual stop coordinates**. The skew sample
below starts at y = 3 mm on the stop and reaches y = 6.712920489 mm
at z = 8 mm. Its optical length equals the chief's. The phase difference
therefore comes entirely from the sphere term.

| Stop hit (mm) | Plane z = 8 mm (waves) | Virtual pupil z = 1 mm (waves) |
| --- | ---: | ---: |
| (0, 0) | 0 | 0 |
| (−3, 0) | +7049.03226798 | +1999.15431139 |
| (−3, 3) | +15285.30757285 | +4443.59578581 |

Check all 1,012 rows at 10⁻¹² m in position and the equivalent of
10⁻⁸ waves in optical path difference, waves and radians. The maximum
phase discrepancy on Debian 13 was 3.261 × 10⁻¹¹ waves. Debug and
release CSVs matched byte for byte. These are geometric checks at
deliberately large phase excursions. The grid does not resolve a
diffraction pattern.

### A curved stop with both phase signs

The [signed test](../crates/meridian-core/tests/finite_source.rs)
uses a single interface from air to index 1.5, radius +50 mm. An
axial source 200 mm before the vertex images at 300 mm paraxially.
For a ray at height 5 mm, the cap sag is s = 50 − √2475 mm. With
a = atan(5/(200 + s)) and b = asin(5/50), Snell's law gives the
outgoing angle c = asin(sin(a + b)/1.5) − b. At gap g in mm use

```text
x = 5 + (g − s) tan(c)
L = hypot(5, 200 + s) + 1.5 (g − s) / cos(c)
OPD = L + 1.5 hypot(x, f − g) − (200 + 1.5 f)
```

For focus gaps f of 200 and 400 mm the phase at g = 2 mm changes
from +62.07802840 to −31.94880631 waves. Projection to the vertex
plane gives +61.87682457 and −32.00607984 waves. Mirroring the
launch gives the same phase. Signed continuation at g = 0 crosses
no additional interface. No flux weights, clipping correction or
diffraction prediction follow from these phase samples.
