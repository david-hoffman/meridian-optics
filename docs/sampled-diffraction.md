# W23 · Sampled diffraction

A pupil tilt can move the image while preserving the contrast of every
sinusoidal pattern. Run the [CPU example](../crates/meridian-core/examples/diffraction.rs)
to see the displacement and the phase of the optical transfer function
(OTF) change together.

```sh
cargo run --release --locked -p meridian-core --example diffraction
cargo test --release --locked -p meridian-core --test diffraction --test sampled_pupil
```

The [W06 disk](diffraction-reference.md) is 10 mm across. The propagation
distance is 50 mm, the vacuum wavelength 500 nm and the final index 1.25.
With 128 samples across the disk padded to 512, one pixel spans 0.5 µm.
The [W07 ramp](tilt-reference.md) adds half a wave across x and subtracts
a quarter wave across y.

| Ramp | Peak x, y (µm) | OTF at (+250, 0) cycles/mm | MTF |
| --- | --- | --- | --- |
| None | 0, 0 | 0.391561 | 0.391561 |
| Forward | +1, −0.5 | −0.391561 i | 0.391561 |
| Reversed | −1, +0.5 | +0.391561 i | 0.391561 |

Each peak is 0.196716309 µm⁻². Integrated energy over one period is one
to within 10⁻¹¹. Taking the magnitude before comparing the OTF would
hide a sign error.

## From a pupil to an image

[The solver](../crates/meridian-core/src/diffraction.rs) uses scalar
paraxial propagation. Supply an N × N square of field amplitudes A and
unwrapped phase W in waves relative to a converging sphere. Sample with
pitch d in metres on both axes. Set A to zero in the obscured region.
With λ equal to vacuum wavelength divided by image index, F the propagation
distance and M the padded side, the discrete calculation is

```text
a       = A / max(A)
P       = a exp(+2π i W)
U       = DFT(P padded with zeros to M × M)
mass    = |U|² / (M² Σ a²)
Δx      = λ F / (M d)
PSF     = mass / Δx²                per square metre
OTF     = DFT(mass)
Δf      = 1 / (M Δx)                cycles per metre
MTF     = |OTF|
```

Both transforms use an unscaled negative exponent. Parseval's identity
sets the scale from the incident power. The OTF is computed before
centering either output. The returned arrays have their origins at
column and row M/2. Columns increase toward +x and rows toward +y.
Reverse the row order on a display with y increasing down the screen.

Choose a power of two M ≥ 2N to prevent overlap of opposite correlation
lags. The largest supported M is 2,048, with 96 MiB for the two output
arrays. Increasing M refines image sampling while keeping the periodic
width λ F / d fixed. Reduce d at fixed aperture size to widen that field.
Check both refinements before interpreting a crop.

## Independent checks

* [An asymmetric 3 × 3 pupil](../crates/meridian-core/tests/sampled_pupil.rs)
  checks all 64 bins against direct complex field sums and nonperiodic
  pupil autocorrelation. The absolute tolerances for pixel mass and each
  transfer component are 2 × 10⁻¹⁴. Common piston and amplitude scale
  cancel. Invalid grids, darkness and unresolved scales fail explicitly.
* [Midpoint disk tests](../crates/meridian-core/tests/diffraction.rs)
  count illuminated cells and their overlap at half cutoff. At N = 32,
  64, 128 and 256 the counts are 812, 3,228, 12,892 and 51,468. The
  overlap counts are 320, 1,264, 5,048 and 20,120. At 256 the peak
  in µm⁻² and the half-cutoff transfer agree with the continuous values
  π/16 and 0.391002219 within 10⁻⁴. The tilted cases also check both
  signs, an oblique frequency and zero contrast at and beyond cutoff.
* Summing each pupil row as a finite geometric series gives separate
  predictions for the energy inside a circular crop. Include pixels by
  center position. At N = 64 the fractions within the first dark radius
  of 2.439340 µm are 0.83467005, 0.83806796 and 0.83780824 for M/N of
  2, 4 and 8. The continuous value is 0.83778487. With 8× padding the
  nearest sampled minimum is at 2.5 µm and has positive intensity.
  The release test at N = 256, M = 2,048 retains 0.90595306 within
  4 µm. Renormalizing that crop would hide the remaining 9.4%.

The alias warning flags a difference of at least half a wave between
illuminated horizontal or vertical neighbors. It cannot detect variation
between samples or exclude energy wrapping from the edge. Input phase
must be finite and the spacing of representable illuminated values must
be at most 10⁻⁸ waves. The caller supplies the sampled field. [W02](image-quality.md)
maps the traced axial pupil and checks its power. W24 below combines supplied lines on common physical axes.

## W24 · Contrast from two colors

A lens can transfer contrast at each wavelength and lose it in the
combined image. In this [two-color example](../crates/meridian-core/examples/spectral_diffraction.rs),
a 4 µm period pattern shifts 1 µm to the right in blue light and 1 µm
to the left in green light. The bright bands in one image line up
with dark bands in the other.

```sh
cargo run --release --locked -p meridian-core --example spectral_diffraction
cargo test --release --locked -p meridian-core --test spectral_pupil --example spectral_diffraction
```

### Put the lines on one grid

Use a common image origin, orientation and detector plane. For each
[Line](../crates/meridian-core/src/diffraction.rs), supply its own
sampled pupil and a positive relative **detected energy**. Include the
source spectrum, throughput, detector response and any wavelength
integration weights in that energy. Omit dark lines. Each pupil shape
gets unit integrated energy before weighting, so multiplying all its
amplitudes by a constant cannot change the color balance.

Choose the same padded side M for every line. Select pupil pitch d
so that λ F / (M d) is common, with λ in the image medium. This also
matches the OTF spacing. The solver checks pitch against the first
line within eight binary64 machine epsilons relative. It cannot check
the physical origin or orientation. Sample each field at the required
pupil coordinates. Changing d in the metadata of an existing array
would change the optical system.

| Input | Blue | Green |
| --- | ---: | ---: |
| Vacuum wavelength | 450 nm | 500 nm |
| Image index | 1.5 | 1.25 |
| λ F / D | 1.5 µm | 2 µm |
| Samples across diameter D | 8k | 6k |
| Image shift (x, y) in µm | (+1, −0.5) | (−1, +0.5) |

Both disks have D = 10 mm, F = 50 mm and M = 32k. For pupil position
**p** in metres and shift **t** in metres use the phase ramp
W = **p**·**t** / (λ F). One pixel spans 0.375 µm. The periodic width
is 12k µm. The bin at (+3k, 0) always represents 250 cycles/mm.

### Sum intensity before measuring contrast

For mutually incoherent lines, normalize their energies to fractions
wᵢ, then sum the W23 pixel masses with those fractions. One transform
of that sum gives the complex OTF Σ wᵢ Hᵢ. **Take the magnitude last.**
Recentering the individual images would erase the relative shifts.

At k = 1 the lit disks have 52 and 32 cells. At a lag of three cells
their overlaps are 28 and 14 cells. Including phase gives −7i/13 and
+7i/16. Detected energies in the ratio 13 to 16 therefore cancel the
contrast exactly. With a ratio of 1 to 3 the expected transfer is
+0.1935096154 i and the central density is 0.08351592372 µm⁻².

The [continuous disk](diffraction-reference.md) predicts magnitudes
0.5339745414 and 0.3910022190. Their cancellation needs a blue energy
fraction of 0.4227157219. Hold this fraction fixed and refine both
pupils. The signed imaginary part changes from +0.024946 at k = 1 to
−0.001761 at 8, −0.000429 at 16 and +0.000083 at 32. The residual can
change sign as the sampled aperture edge changes.

[Independent tests](../crates/meridian-core/tests/spectral_pupil.rs)
compare every bin of a separate asymmetric pair with direct field
sums and finite pupil correlations. A warning on either line flags
the combined result. Incompatible axes, invalid weights and unresolved
nonzero weighted pixel masses fail the calculation. At M = 2,048
the field and compensated sums together use 128 MiB plus inputs and
transform roots. The sum buffer is released before creating the
output density. This example assumes supplied pupils and two discrete
lines. [W26](singlet-contrast.md#w26--can-one-wavelength-predict-the-sign)
checks a continuous spectral band on the traced axial singlet.
The [offline report](image-quality.md) covers axial dispersive designs.
Off-axis diffraction requires a field-dependent pupil model.
