# W25 · Does refocusing the singlet improve contrast?

At **100 cycles/mm**, the geometric minimum RMS setting transfers about
11.36% of the original modulation, compared with 3.46% at paraxial
focus. At an intermediate detector gap of **48.75 mm**, contrast nearly
vanishes and reverses sign. A bright stripe is darkest where it should
be brightest. Looking only at the magnitude would miss that reversal.

This is a scalar, monochromatic experiment for the
[worked singlet](optics.md) in air. Run the [CPU example](../crates/meridian-core/examples/singlet_contrast.rs)
and its [independent integration](../tools/test_singlet_contrast.py)
from the repository root after fetching the locked dependencies.

```sh
cargo run --release --locked -p meridian-core --example singlet_contrast
cargo test --release --locked -p meridian-core --example singlet_contrast
python3 -B tools/test_singlet_contrast.py -v
```

| Rear gap (mm) | Center PSF (µm⁻²) | Center relative to zero phase | Signed transfer at 100 cycles/mm |
| ---: | ---: | ---: | ---: |
| 49.152542 (paraxial) | 0.00400625 | 0.045581 | +0.034560 |
| 48.625408 (minimum RMS) | 0.02117533 | 0.236116 | +0.113623 |
| 48.750000 | 0.00852308 | 0.095492 | −0.005983 |

The table gives continuous integrals. The CSV reports successive sampled
approximations. The center is the optical axis. The comparison sets
phase to zero at the same amplitude, with no search for a peak elsewhere
in the image. None of the three settings is claimed to maximize contrast.

## Where the light goes

Trace the 587.5618 nm plane wave from z = −1 mm to z = 6 mm and
continue it to the [W20 virtual pupil](wavefront-reference.md#w20--phase-at-the-exit-pupil)
at z = 45/29 mm. Use the axis ray as reference. The beam has uniform
irradiance and radius 5 mm. Its marginal ray reaches pupil radius
5.169506028 mm, well inside the paraxial image of the full stop.
Using the full stop would add light the lens never received.

Let r denote launch radius and ρ the radius in that exit plane. Assume
unit transmission. Conservation of power between annuli gives

```text
A² π d(ρ²) = π d(r²)
A = sqrt(r / (ρ dρ/dr))
```

This A is a scalar field amplitude defined by flux through the plane.
The on-axis limit is 29/30 and the edge value is 0.9678068774.
Trace 4,096 equal-area rings including both boundaries of the disk.
Use the square root of the area ratio in each annulus. Interpolate
unwrapped phase linearly in ρ² and set amplitude to zero beyond the
traced rim. A lost ray, negative projected radius or non-increasing
sampled radius stops the calculation. Sampling cannot prove that the
map has no folds between nodes.

## Measure the same physical frequency

Use [W23](sampled-diffraction.md) with F equal to the distance from
the virtual pupil to the detector. For f = 100 cycles/mm choose lag
L and pupil pitch d = λ F f / L. The pupil square has side 4L and
the padded side is 8L. The image pitch stays at 1.25 µm while the
period grows. The complex OTF at horizontal bin L is always evaluated
at f. Inspect its **real** part. Circular symmetry makes the imaginary
part zero.

Check incident power before normalizing any PSF. At L = 8 the
paraxial phase triggers a sampling warning. The 48.75 mm result at
that resolution has the wrong sign even without a warning. The sharp
aperture edge also needs refinement. At L = 256 the absolute error
in the sampled power fraction is below 0.0001 for all three gaps.
At fixed L = 64, doubling the number of radial rings from 2,048 to
4,096 changes relative center intensity and signed transfer by less
than 0.000001.

## Independent check

The Python calculation uses meridional angles and a chord through
the glass. It differentiates the exit radius by a complex step,
then inverts the map by Newton iteration. With P = A exp(2πi W),
Q = π (5 mm)² and displacement δ = λ F f, integrate

```text
PSF(0) = |∫ P dS|² / (Q (λ F)²)
H(f)   = ∫ P(x − δ/2, y) conj(P(x + δ/2, y)) dS / Q
```

Use squared exit radius for the first integral. For the second,
reflect the real part over both axes. In the positive quadrant set
y = R sin t and x = u (R cos t − δ/2) where R is the traced rim,
0 ≤ t ≤ arccos(δ/(2R)) and 0 ≤ u ≤ 1. This integrates only the overlap
of the two shifted disks. Compare 24- and 32-point Gauss–Legendre rules
per dimension to 10⁻⁹ absolute. The finest FFT must match the integral
within 0.0001 in signed transfer and relative central intensity, and
0.000005 µm⁻² in center density.

The model ignores Fresnel loss, vector polarization, additional
obliquity factors and multiple paths. It assumes an upright, monotone
radial map for this on-axis prescription. No off-axis, vignetted,
finite-source or general project prediction follows from this example.

## W26 · Can one wavelength predict the sign?

At the same **48.75 mm** gap, the middle of the 500–730 nm band
predicts reversed contrast. Integrating the whole band predicts a
weak positive response. This example holds the glass index at 1.5
to isolate the effects of phase and diffraction scale.

```sh
cargo run --release --locked -p meridian-core --example singlet_contrast -- --band
python3 -B tools/test_singlet_contrast.py BroadBand -v
```

Use a synthetic detected energy density per nanometre proportional
to 1 + 2t, where t = (λ in nm − 500) / 230. Its integral over t from
zero to one is two. For N equal bins use t = (i + ½) / N, starting
at i = 0. The weights for two bins are 3/8 at 557.5 nm and 5/8 at
672.5 nm. For this nondispersive model the ray paths stay fixed.
Divide the path difference by each wavelength to get waves, resample
the pupil at d = λ F f / L and [combine intensities](sampled-diffraction.md#w24--contrast-from-two-colors)
on the same grid. The image pitch stays at 1.25 µm. Even at 500 nm
the half-width of the sampling square is 5.220 mm, beyond the
5.170 mm illuminated rim.

| Wavelength bins | Continuous pupil, center (µm⁻²) | Continuous pupil, signed OTF | Sampled OTF at L = 128 |
| ---: | ---: | ---: | ---: |
| 1 (615 nm) | 0.00882056 | −0.00385568 | −0.00392187 |
| 2 | 0.00940636 | +0.00013906 | +0.00024854 |
| 4 | 0.00953143 | +0.00127948 | +0.00131197 |
| 8 | 0.00956060 | +0.00156194 | +0.00158267 |
| 16 | 0.00956776 | +0.00163236 | +0.00163942 |
| 32 | 0.00956954 | +0.00164995 | +0.00165632 |
| Continuous band | 0.00957013 | +0.00165581 | — |

All transfer values refer to 100 cycles/mm. These tiny modulations
give a sensitive test of the sign. They do not establish usable
contrast in a real detector.

### Separate the two errors

1. **Wavelength sampling.** For the band reference integrate the W25
   continuous pupil predictions over t with normalized weight ½ + t.
   Going from 12 spectral and 24 spatial Gauss points per dimension
   to 16 and 32 changes both results by less than 10⁻¹⁰. From four
   midpoint bins onward, doubling N roughly quarters both errors.
2. **Pupil sampling.** Compare each FFT with the continuous pupil at
   the same N. At N = 2 the sampled transfer is **−0.00016602** for
   L = 64 and **+0.00010915** for L = 256. Neither warns of phase
   aliasing. A direct sum over the L = 64 grid, using the independent
   pupil inversion and finite correlation, agrees within 10⁻⁸ in
   transfer and center density.
3. **Combined result.** At N = 32 and L = 128, the spectral error
   in transfer is −0.00000586 and the pupil error is +0.00000637.
   Their sum is much smaller than either. Checking only that sum
   would hide the cancellation.

The release example peaked at about 165 MiB of resident memory in
one Debian 13 run. The 32 pupils alone hold 128 MiB of samples.
Dispersive glass needs new rays at each wavelength. A general imaging
study also needs field-dependent illumination, vignetting and a
specified source and detector response.
