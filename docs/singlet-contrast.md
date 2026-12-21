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
