# W07 · Signed image displacement from pupil tilt

A positive x tilt and a smaller negative y tilt move the diffraction peak
to **(+1, −0.5) µm**. At 250 cycles/mm along +x the optical transfer
function (OTF) is **−0.39100222i**. Reversing the tilt reverses the shift
and conjugates the OTF. The contrast stays the same, so a contrast plot
alone cannot catch a sign error.

Run the [reference](../tools/tilt_reference.py) and the independent
[integration tests](../tools/test_tilt_reference.py) from the repository
root with Python 3.9 or newer. Both use only the standard library.

```sh
python3 tools/tilt_reference.py
python3 -m unittest discover -s tools -p test_tilt_reference.py -v
```

## From phase to displacement

Start with the [W06 clear disk](diffraction-reference.md) of diameter
D = 10 mm at z = 0 and image plane at F = +50 mm. Both planes share
the same x and y directions, with light traveling toward +z. Use only
the linear part of the [W05 optical path difference (OPD)](wavefront-reference.md).
Set piston and defocus to zero. With pupil position **p** in metres,
choose the dimensionless slope **g** = (2 × 10⁻⁵, −10⁻⁵). The medium
has index n = 1.25 at vacuum wavelength λ₀ = 500 nm.

```text
λ = λ₀/n                     s = λ F/D
OPD(p) = n g·p               P(p) = exp(+2πi OPD(p)/λ₀) inside the disk
P(p) exp(−2πi p·x/(λ F)) = exp(−2πi p·(x − F g)/(λ F))
```

The last line is the integrand for the field at image position **x**
after removing common phase. The disk average reaches unity at **Δ** = F **g**.
The translated Airy pattern retains the W06 widths and unit total energy.

```text
q = |x − Δ|/s                A = 2 J₁(πq)/(πq),  A(0) = 1
PSF(x) = π A²/(4 s²)
```

The JSON reports the real signed field as `amplitude_ratio`, the point
spread function (PSF) in m⁻² and fixed positions in metres. On a screen
with downward row indexing, physical +y goes toward smaller row numbers.

| Physical (x, y) in µm | A | PSF in µm⁻² |
|---|---:|---:|
| (0, 0) | 0.66094953 | 0.08577614 |
| (+1, 0) | 0.92485024 | 0.16794718 |
| (−1, 0) | 0.15186010 | 0.00452811 |
| (0, +0.5) | 0.49771703 | 0.04864015 |
| (0, −0.5) | 0.72170284 | 0.10226964 |
| (+1, −0.5) | 1 | 0.19634954 |
| (−1, +0.5) | 0.07526107 | 0.00111217 |

## Complex incoherent transfer

At image frequency **f** in cycles/m, use the forward Fourier transform
of the intensity PSF. Substitute **x** = **u** + **Δ** to separate the
phase of the translation from the [W06 disk overlap](diffraction-reference.md#incoherent-contrast-and-sampling).
Write fc = 1/s for the incoherent cutoff.

```text
H(f) = ∫ PSF(x) exp(−2πi f·x) d²x
     = MTF(|f|/fc) exp(−2πi f·Δ)
```

The JSON gives real and imaginary components and `contrast` = |H|.
H(0) = 1 and H(−**f**) = conjugate(H(**f**)). Each nonzero row below
the cutoff has the same frequency magnitude and a different phase.
At and above cutoff the OTF vanishes and phase is undefined.

| (fx, fy) in cycles/mm | Real | Imaginary | Phase in radians |
|---|---:|---:|---:|
| (250, 0) | 0 | −0.39100222 | −π/2 |
| (0, 250) | 0.27648032 | 0.27648032 | +π/4 |
| (150, 200) | 0.37186521 | −0.12082633 | −π/10 |
| (500, 0), (600, 0) | 0 | 0 | — |

One test sets (slope_x, slope_y) = (−5.5 × 10⁻⁵, 0). The shift is
(−2.75, 0) µm. At (250, 0) cycles/mm the phase is 11π/8, equivalent
to −5π/8. Compare complex values to avoid ambiguity at a phase wrap.

## Wavelength and index

Keep the **physical sample coordinates and slopes fixed**. Changing λ₀
or supplying a different n changes s and fc. The n in OPD cancels the
propagation index in the shift, so **Δ** stays fixed. The OTF phase at
a fixed frequency is unchanged while contrast remains nonzero.

| λ₀ in nm | n | s in µm | fc in cycles/mm | Contrast at 250 cycles/mm |
|---:|---:|---:|---:|---:|
| 450 | 1.50 | 1.50 | 666.667 | 0.53397454 |
| 500 | 1.25 | 2.00 | 500 | 0.39100222 |
| 600 | 1.50 | 2.00 | 500 | 0.39100222 |
| 650 | 1.25 | 2.60 | 384.615 | 0.23507481 |

Calling `reference(vacuum_m=450e-9, index=1.5)` gives a field of
−0.11765941 at (−1, +0.5) µm, in the first bright ring. These are separate
monochromatic inputs. They prescribe no glass dispersion law. A fixed
OPD gradient **b** would require **g** = **b**/n, giving **Δ** = F **b**/n.

## Accuracy and limits

The tests integrate the complex pupil phasors at 32 azimuths with
uniform squared radius. For H, integrate P(**p** − **h**) times the
conjugate of P(**p** + **h**) over their common support, normalized by
one disk area, with **h** = λ F **f**/2. The order of conjugation sets
the sign. In pupil-radius units along **f**, let d = 1 − |**f**|/fc.
Use strips at |x| = d(1 − t²) for 0 ≤ t ≤ 1 to smooth the overlap tips.

Write Sₙ for Simpson integration with n subintervals and extrapolate with
Iₙ = (16 Sₙ − Sₙ/₂)/15. For the opposite corner field and oblique OTF,
double n from 8 through 512. Each refinement must reduce |Sₙ − I₂₀₄₈|
to 0.060–0.065 times its previous value. Require |S₅₁₂ − I₂₀₄₈| < 5 × 10⁻¹³
and |I₅₁₂ − I₂₀₄₈| ≤ 10⁻¹⁵.

For the seven tested settings, compare the analytic field, PSF divided
by the peak, complex OTF and contrast to the extrapolated integrals
within 2 × 10⁻¹⁴ absolute. The maximum observed difference was below
4 × 10⁻¹⁶ on Debian 13 with Python 3.12.14 and 3.13.5. Check shifts
within 5 × 10⁻²² m. Components that vanish analytically can retain
roundoff near 10⁻¹⁶. Cutoff comparisons use the computed binary64 scale.

The program requires finite real inputs, positive wavelength and index,
and representable scales and displacements. All seven points must satisfy
0 ≤ q ≤ 2 for the W06 series. An unsupported point fails the whole
reference. This scalar paraxial calculation assumes uniform illumination
and a single planar pupil. W03 still needs traced phase, spectral
combination on shared coordinates, and sampling and alias checks.
