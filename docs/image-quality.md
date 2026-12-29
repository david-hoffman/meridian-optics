# M4 · Does a smaller spot improve contrast?

Open [Quality.html](../Quality.html) offline. Leave **Weighted** and
**100 cycles/mm** selected. Moving the achromat to its common RMS focus
improves the weighted geometric spot across four fields. The axial
spot grows, and the fine pattern at the center of the image loses
most of its contrast. Choose **Signed OTF · real** to see the reversal.
Select **F**, **d** or **C** to see how the colors contribute.
Change frequency with the arrow keys or click the transfer plot.

| Achromat, F/d/C weights 1/2/1 | Saved | Common RMS |
| --- | ---: | ---: |
| Gap from rear vertex (mm) | 95.390000 | 94.938860 |
| All-field geometric RMS radius (µm) | 27.672 | 22.545 |
| Axial geometric RMS radius (µm) | 1.026 | 16.172 |
| Axial PSF at center (µm⁻²), lag 64 | 0.0239758 | 0.0004250 |
| Signed transfer at 100 cycles/mm, lag 64 | +0.302618 | −0.012941 |
| [Independent continuous estimate](dispersive-pupil.md#w33--axial-contrast-after-common-focus) | +0.302439 | −0.013148 |

The geometric solve uses the prescription's 32 × 16 equal-area rays per
field and line. It minimizes the weighted RMS about each field's own
centroid. It does not optimize contrast. At the new gap the blue
response is positive while green and red are negative. Combining
their magnitudes would overstate contrast.

## Run a study

From a [source checkout](../README.md#build-from-source), run the
following commands. Each report needs a **new** output path.

```sh
cargo run --release --locked -- quality examples/achromat.json --report focus.html
cargo run --release --locked -- quality examples/crown.json --lag 128 --report crown.html
cargo run --release --locked -- quality examples/achromat.json --gap-mm 95 --report trial.html
cargo run --release --locked -- quality examples/achromat.json --lag 64
```

A report compares the saved detector with a fresh trace at common
geometric RMS focus or at the supplied gap in millimetres. It contains
both full prescriptions, including source text. Keep it private for
private designs. Download either JSON file and run the last command
with that file to reproduce the corresponding detector. The report
needs JavaScript and uses no network. Its controls select precomputed
values. They never change a project or start a calculation.

Without `--report`, the command writes a single `meridian-quality-1`
JSON result to standard output at the saved or specified gap. It
includes the evaluated prescription, local revision, grid and per-line
phase and profiles. Reopening starts a new revision sequence. Bin
`i` is at `i × pitch_m` along +x in the PSF and
`i × frequency_step_per_m` cycles/m in the transfer data. Complex OTF
samples are [real, imaginary]. Multiply PSF per m² by 10⁻¹² for µm⁻².

## What the calculation covers

* Use a centered [1.1 study](prescriptions.md) with a 0° field and the
  first surface as stop. Both supplied dispersive examples qualify.
  The geometric fit can use off-axis fields. **Diffraction is axial.**
  The [sequential asphere tracer](conics.md#w01--trace-an-aspheric-lens)
  is a separate CPU API. Files and the native editor retain their
  established plane and sphere schemas.
* [W02](../crates/meridian-project/src/quality/pupil.rs) traces the
  illuminated disk separately at every vacuum wavelength. It projects
  outgoing rays to the [paraxial exit plane](wavefront-reference.md#w20--phase-at-the-exit-pupil),
  including signed propagation back to a virtual pupil. For exit height
  X, image index n and distance F to the on-axis detector, subtract the
  chief optical path and add n(√(F² + X²) − F). Divide by vacuum
  wavelength for unwrapped waves W. Positive phase is exp(+2πiW).
* The traced rim normalizes the exit disk. The mode coefficients use
  uniform exit **area**, with basis 1, 2x, 2y and √3(2ρ² − 1).
  Both tilts vanish by symmetry. Two Gauss points per interval in
  squared exit radius integrate the piecewise linear phase against
  these modes and its squared residual. Residual RMS removes all
  four modes. The diffraction calculation keeps them all.
* [W03](../crates/meridian-project/src/quality.rs) transports equal
  incident power per annulus, with amplitude proportional to the
  square root of incident area divided by exit area. The sampled map
  must be clear, upright and strictly increasing. Sampling cannot
  exclude a fold or blockage between rays. There is no modeling of
  absorption, polarization, scattering or vector diffraction.
* The [scalar FFT](sampled-diffraction.md) gives a periodic 2D
  point spread function (PSF) of unit integrated energy and its
  optical transfer function (OTF). Normalize the saved relative energy
  weights to sum to one. Average intensities and complex OTFs on
  common physical axes, then take the modulus for MTF. The report
  shows +x cuts. Changing spectrum also selects that line's wavefront.
  In weighted mode the wavefront has its own wavelength selector.

## Accuracy and sampling

The default resolution parameter L = 64 uses a 256 × 256 pupil padded
to 512 × 512. Use `--lag 8`, `32`, `64`, `128` or `256`.
For the examples, bin L is 100 cycles/mm. For other apertures, the
engine scales this frequency by powers of two to keep the largest
incoherent cutoff (2nR/λF) between 1.75L and 3.5L bins. Each pupil pitch
is λFΔf/n. The slider selects only shared frequencies if the grid
changes between detectors. Increasing L resolves the pupil edge and
widens the periodic image at fixed image pitch. Padding alone cannot
recover lost pupil detail.

A warning appears if illuminated neighbors differ by at least half a
wave, if a line's sampled pupil power differs by over 1%, or on the
coarsest grid. These are diagnostic thresholds. At L = 8 even the sign
of crown F at 187.5 cycles/mm is wrong. Check convergence at a fixed
physical frequency. Small signed values near zero can change sign
within the sampling error. [W31–33](dispersive-pupil.md) compare
multiple refinements and separate phase, edge, focus and FFT errors.

```sh
python3 -B tools/test_image_quality.py -v
cargo test --release --locked -p meridian-core --test diffraction --test sampled_pupil
cargo test --release --locked -p meridian-project --test quality
```

The [independent replay](../tools/test_image_quality.py) uses decimal
ray tracing, inverse pupil mapping, quadrature and direct cosine sums.
The Debian release run covered nine pupils across the saved pair and
refocused achromat. Maxima below include the three weighted profiles
where applicable.

| Quantity | Maximum absolute difference | Acceptance bound |
| --- | ---: | ---: |
| Rim phase (waves) | 1.29 × 10⁻¹¹ | 2 × 10⁻⁹ |
| Phase samples (waves) | 7.68 × 10⁻⁹ | 2 × 10⁻⁸ |
| Modes and RMS (waves) | 5.16 × 10⁻⁹ | 2 × 10⁻⁸ |
| PSF against discrete sums (µm⁻²) | 1.24 × 10⁻¹⁰ | 10⁻⁸ |
| Cutoff (cycles/mm) | 5.7 × 10⁻¹⁴ | 10⁻⁸ |
| Integrated energy | 1.12 × 10⁻¹⁶ | 2 × 10⁻¹² |
| Sampled pupil power fraction, L = 64 | 0.001595 | 0.0018 |
| Center PSF against continuous pupil (µm⁻²) | 0.00002721 | 0.000035 |
| Signed transfer at 100 cycles/mm | 0.001653 | 0.002 |

At 4,096 annuli the measured curvature in normalized squared radius
predicts about 8 × 10⁻⁹ waves of linear interpolation error. Independent
8- and 16-point quadratures agree within 10⁻²⁰ waves for the projected
modes. The larger [continuous-pupil differences](dispersive-pupil.md#w31--contrast-at-the-saved-detector)
come mainly from the pixelated hard edge. At 100 cycles/mm they are
under 0.17 percentage points and preserve the observed reversal.
The [ideal disk and tilt controls](sampled-diffraction.md#independent-checks)
separately verify the 2.439340 µm Airy radius, energy, cutoff and
axis signs. These are numerical checks of the stated optical model.
