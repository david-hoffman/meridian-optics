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
