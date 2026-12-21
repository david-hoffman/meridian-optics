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
no area or flux weights. Exit pupil construction, finite object fields,
vignetting, caustics and mode projection on traced pupils remain open.
