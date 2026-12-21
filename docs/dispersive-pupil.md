# W30 · Does changing color only change the number of waves?

In the [100 mm comparison](achromat.md), using the d-line
ray paths for blue light reverses the **sign** of the marginal
phase in both lenses. In the crown singlet it gives +0.216384 waves
instead of −2.538422. In the achromat it gives −0.058423 waves
instead of +0.100315. Glass dispersion changes the ray, the optical
length and the location of the virtual pupil.

Run the [CPU example](../crates/meridian-project/examples/dispersive_pupil.rs)
and the [independent calculation](../tools/test_dispersive_pupil.py)
from the repository root with the locked dependencies available.

```sh
cargo run --release --locked -p meridian-project --example dispersive_pupil
cargo test --release --locked -p meridian-project --example dispersive_pupil
python3 -B tools/test_dispersive_pupil.py -v
```

## One image plane for six traces

Load the [crown](../examples/crown.json) and [achromat](../examples/achromat.json).
Use the on-axis field, the 5 mm stop at z = 0 and the saved detector
at z = 103.39 mm throughout. The incident wave is planar at z = −1 mm.
F, d and C denote 486.1327, 587.5618 and 656.2725 nm in vacuum.
The table gives the independent values at the positive rim and
the mean signed phase over the incident disk.

| Lens | Line | Pupil z (mm) | Rim x (mm) | Rim OPD (nm) | Rim (waves) | Mean (waves) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Crown | F | 1.299015 | 5.118823 | −1234.010118 | −2.538422 | −1.182956 |
| Crown | d | 1.289793 | 5.117790 | +105.191174 | +0.179030 | +0.160223 |
| Crown | C | 1.285673 | 5.117329 | +700.035441 | +1.066684 | +0.596386 |
| Achromat | F | 2.522542 | 5.054598 | +48.766508 | +0.100315 | +0.045153 |
| Achromat | d | 2.497882 | 5.056005 | −28.401224 | −0.048337 | −0.024141 |
| Achromat | C | 2.487328 | 5.056503 | +28.909048 | +0.044050 | +0.023414 |

Image the stop paraxially at each wavelength. Starting with the second
column (B, D) = (0, 1) in height and reduced angle, propagate through
a gap g in index n and then refract at radius R into index n′.

```text
B ← B + g D/n
D ← D − B (n′ − n)/R
zₚ = z_last − B/D                in image air
paraxial radius = 5 mm / D
```

For the true rim, intersect each sphere on its vertex cap and apply
Snell's law. Continue the outgoing ray backwards through image air
to zₚ. With t the **signed** distance from the last hit along the
outgoing unit direction, X its height at the pupil, and L the optical
length to the last hit, use the [W20 convention](wavefront-reference.md#w20--phase-at-the-exit-pupil).

```text
F = z_detector − zₚ
OPD = L + t − (L + t)_axis + sqrt(F² + X²) − F
waves = OPD / λ
```

The achromat rim extends 12–13 µm beyond the paraxial radius.
Clipping there would remove real rays. At ±5 mm the pupil positions
are opposite and phase agrees. At 5.01 mm the physical stop blocks
the ray. Missing samples and non-increasing sampled radii stop the
integral. This check cannot exclude a fold between nodes.

## Power and convergence

Illuminate each design separately at each line with 1 W/m². A lossless
launch annulus carries its incident power. The total for a clear disk
is 25π µW. The mean is the integral of waves with respect to
u = (r/5 mm)² from zero to one. The CSV uses N equal intervals in u
and samples their midpoints. This measures power carried by transmitted
launch rays. Exit-grid power, diffraction normalization and the saved
1:2:1 spectral mix require a separate check.

The 60-digit Python reference evaluates the catalog Sellmeier
coefficients, solves the sphere quadratics and refracts the tangential
component at each hit. It starts at the stop since the common incident
path cancels. Compare 8- and 16-point Gauss–Legendre means to 10⁻²⁰
waves. An independent 70-digit meridional angle calculation confirmed
all six rim phases within 3 × 10⁻¹² waves on Debian 13.

Require absolute errors below 10⁻¹⁰ mm for pupil z and both radii,
10⁻⁶ nm for marginal OPD, 2 × 10⁻⁹ waves for marginal phase and
10⁻⁹ µW for power. At N = 8, 16, 32, 64 the mean error must be below
1.2 × 10⁻⁵ (64/N)² waves and below 35% of its previous value down
to a 10⁻⁹ wave floor. The largest 64-ring error was 1.053 × 10⁻⁵
waves in crown F. These tolerances test numerical agreement for the
specified model. They exclude glass variability, coatings, polarization
and manufacturing tolerances.

## W31 · Contrast at the saved detector

At 100 cycles/mm a bright stripe in red light is slightly **darker**
than its surroundings through the crown. The achromat keeps the
contrast positive at all three lines. With the saved 1:2:1 weights,
the crown transfers about 12.63% of the modulation and the achromat
30.24%. Both numbers refer to the optical axis and the same detector.
They say nothing about the 6° field or other frequencies.

```sh
cargo run --release --locked -p meridian-project --example dispersive_pupil -- --contrast
python3 -B tools/test_dispersive_contrast.py -v
```

| Lens | Line | Center PSF (µm⁻²) | Signed OTF at 100 cycles/mm |
| --- | --- | ---: | ---: |
| Crown | F | 0.00055955 | +0.005047 |
| Crown | d | 0.01977915 | +0.256551 |
| Crown | C | 0.00032562 | −0.013077 |
| Crown | Weighted | 0.01011087 | +0.126268 |
| Achromat | F | 0.03229822 | +0.389697 |
| Achromat | d | 0.02267439 | +0.295680 |
| Achromat | C | 0.01820313 | +0.228696 |
| Achromat | Weighted | 0.02396253 | +0.302439 |

These are continuous scalar integrals. The CSV gives sampled results.
Hold the d-line ray paths, pupil and OPD fixed but vary the diffraction
scale and phase with wavelength. The crown would then give **+0.216329**
in red and **+0.252886** overall. The first result has the wrong sign
and the second exceeds twice the correctly traced contrast.

### Sampling and units

The [example](../crates/meridian-project/examples/dispersive_pupil/contrast.rs)
traces 4,096 equal-area annuli per line. Use the [W25 amplitude](singlet-contrast.md#where-the-light-goes)
A² = d(r²)/d(ρ²), where ρ is exit radius, and interpolate phase in
ρ². Set amplitude to zero outside the mapped rim. No pupil is clipped
at its paraxial radius. Assume unit transmission and interpret the
saved weights as relative detected energy.

For each wavelength use its own propagation distance F = z_detector − zₚ
and pupil pitch d = λ F f / L at f = 100 cycles/mm. The square has
4L samples per side, padded to 8L, for L = 8, 32, 64, 128, 256.
This gives 1.25 µm image pixels for **all** lines. Giving the pupils
equal pitch instead causes the solver to reject the mismatched image
axes. Combine [incoherent PSFs](sampled-diffraction.md#w24--contrast-from-two-colors)
on those axes. Transform the combined intensity before taking the
magnitude for MTF. The signed response here is the real part at bin L.

Read `power_ratio` before using the normalized image. It is d² Σ A²
divided by the incident area. The mix reports its weighted average.
At L = 8, crown F samples only 97.246% of the incident power despite
the PSF integrating to one. The phase warning appears on that line
and its mixture. A hard rim can still be poorly sampled without a
phase warning.

### Independent comparison

The [reference](../tools/dispersive_contrast_reference.py) uses the W30
decimal traces at Chebyshev extrema in squared launch radius. Construct
Newton polynomials for r² and physical OPD versus ρ². Differentiate
the first to get irradiance. Integrate the complex field on axis and
the real product over the [overlapping disks](singlet-contrast.md#independent-check).
No FFT or Rust interpolation enters this integral. Changing polynomial
degree from 8 to 12 and quadrature order from 24 to 32 separately must
change the result by less than 10⁻¹⁰ in the displayed units. A second
calculation with meridional angles, inverse rays and vertical chords
agreed to 12 decimal places.

At L = 8 check the six unnormalized power ratios against direct sums
of this independent irradiance to 10⁻⁶. For all grids require unit
integrated PSF and zero imaginary transfer within 2 × 10⁻¹².
The absolute error limits below apply separately to each line and
the weighted combination. Rim digitization can make individual
errors nonmonotonic.

| L | Power fraction | Center (µm⁻²) | Signed transfer |
| ---: | ---: | ---: | ---: |
| 32 | 0.006 | 0.00018 | 0.004 |
| 64 | 0.0018 | 0.000035 | 0.002 |
| 128 | 0.001 | 0.000016 | 0.0005 |
| 256 | 0.00045 | 0.000011 | 0.00013 |

At L = 256 the sampled mixtures gave +0.126199 and +0.302427.
The largest individual power fraction error was 0.000390. Separately,
doubling the number of annuli from 2,048 to 4,096 at L = 64 changed
power fraction and signed transfer by less than 10⁻⁶, and center
density by less than 10⁻⁷ µm⁻². The same assumptions and [model
limits](singlet-contrast.md#independent-check) apply as for W25.
