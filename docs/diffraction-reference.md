# W06 · Diffraction from a clear circular pupil

An ideal f/5 pupil in this medium puts **83.7785%** of the energy inside
the first dark ring at radius **2.43934 µm**. It preserves about 39.10% of
the contrast at 250 cycles/mm. Contrast reaches zero at 500 cycles/mm.

Run the [reference](../tools/diffraction_reference.py) and its
[checks](../tools/test_diffraction_reference.py) offline from the repository
root with Python 3.9 or newer. Both use only the standard library.

```sh
python3 tools/diffraction_reference.py
python3 -m unittest discover -s tools -p test_diffraction_reference.py -v
```

## Image plane and point spread

Use the [W05 geometry](wavefront-reference.md). A uniformly illuminated
exit disk of diameter D = 10 mm at z = 0 has zero residual phase. The
image plane is at F = +50 mm. Use scalar, paraxial diffraction at vacuum
wavelength λ₀ = 500 nm in a uniform medium of index n = 1.25. The
wavelength λ = λ₀/n is 400 nm. All lengths in the JSON are in metres.

Let s = λ F/D = 2 µm, r be the image radius, q = r/s and u = πq. With
pupil and image coordinates **p** and **x**, the normalized field is the
disk average of exp(−2πi **p**·**x**/(λ F)) after removing common phase.
The angular integral gives J₀ and integrating over pupil radius gives A.

```text
A(q)   = 2 J₁(u)/u                     A(0) = 1
PSF(r) = π A(q)² / (4 s²)              per square metre
E(r)   = ∫₀ʳ 2πρ PSF(ρ) dρ = 1 − J₀(u)² − J₁(u)²
```

The derivative of E with respect to u is 2 J₁(u)²/u. Both Bessel terms
decay to zero at infinity, giving unit total energy. The field crosses
zero at the first dark radius and is negative in the first bright ring. A disk through
r = 4 µm captures only 90.6372% of the light. Rescaling that disk to unit
energy would inflate the peak above its true value of π/16 µm⁻².

| Quantity | Image plane |
|---|---:|
| Full width at half maximum, diameter at A² = 1/2 | 2.05798793992438 µm |
| First dark radius, first positive zero of A | 2.43933978253301 µm |
| Encircled fraction at that radius | 0.837784869173314 |
| First dark radius with n changed to 1 | 3.04917472816626 µm |

The [Bessel series](https://dlmf.nist.gov/10.2.E2) give J₀ as the sum of
bₖ = (−u²/4)ᵏ/(k!)² and A as the sum of bₖ/(k+1). For 0 ≤ q ≤ 2 the
alternating tails after k = 24 are bounded by π⁵⁰/(25!)² < 3 × 10⁻²⁶
before roundoff. Summing J₀ − 1 separately preserves E near the origin.
Bisection on 0 ≤ q ≤ 1.5 finds the first crossings of A = 1/√2 and
A = 0. See also the [angular integral](https://dlmf.nist.gov/10.9.E1),
[recurrences](https://dlmf.nist.gov/10.6) and
[large-argument behavior](https://dlmf.nist.gov/10.17).

## Incoherent contrast and sampling

The Fourier transform of the intensity PSF is the normalized autocorrelation
of the pupil. At radial image frequency f in cycles/m, the disks have
center separation λ F f. Write ν = f/fc, with fc = 1/s = 500,000 cycles/m.
The overlap area divided by the area of one disk gives the modulation
transfer function (MTF) for spatially incoherent imaging.

```text
MTF = (θ − sin θ)/π,   θ = 2 arccos ν,   0 ≤ ν < 1
MTF = 0,                                   ν ≥ 1
```

Use the odd series through θ¹¹ for θ < 0.25 rad to retain contrast just
below cutoff. MTF is 1 at zero and 0.391002218955771 at half cutoff.
The largest image sample pitch that reaches cutoff at Nyquist is
1/(2 fc) = 1 µm. Coarser samples alias contrast into lower frequencies.

For a future Fourier grid with N pupil samples across D and K N total
samples per side including zero padding, image pitch is s/K. K = 2 just
reaches Nyquist. More padding refines the pitch while the periodic field
width stays N s. Increase N separately to check the pupil edge and the
effect of the omitted PSF tails.

## Independent checks and limits

The tests integrate pupil strips at x = cos t over 0 ≤ t ≤ π with 32
midpoints. The disk weight is 2 sin²t/π and the rim weight is 1/π.
These checks use cos(u cos t) directly. Require signed amplitudes within
10⁻¹⁴, absolute energy errors below 3 × 10⁻¹⁴ and widths and radii within
10⁻²⁰ m. Check the central disk energy again by integrating that field's
squared magnitude with the radial area measure.

For MTF, integrate (4/π) √(1 − x²) over x from ν to 1 to find the disk
overlap. Set x = 1 − (1 − ν)t² to smooth the endpoint. For the energy
integral and for ν = 1/4, 1/2 and 3/4, double the Simpson subinterval
count from 16 to 512. Each doubling must reduce error to 0.05–0.075
times its previous value, near the fourth-order prediction 1/16. Final
absolute errors must be below 2 × 10⁻¹¹.

With Python 3.12.14 and 3.13.5 on Debian 13, 512 subintervals gave
8.45 × 10⁻¹² absolute error in first-ring energy and at most
1.66 × 10⁻¹² in the three overlap integrals. The same test suite checks
the tiny positive contrast at the last binary64 value below cutoff.
For an independent calculation near cutoff, set d = 1 − ν, expand
√(1 − t/2) = Σ cₖ tᵏ in the integral with x = 1 − t, and integrate.
With c₀ = 1 and cₖ = cₖ₋₁ (2k − 3)/(4k), the result is

```text
MTF = (8 √2 / (3 π)) d^(3/2) Σ 3 cₖ dᵏ / (2k + 3).
```

At ν = 255/256 this gives 0.0002928999358522704. This series avoids
subtracting nearly equal areas and provides a check on the angle series.

The tool rejects invalid geometry, non-finite values and scales too small
or large to resolve the tabulated samples in normal binary64 arithmetic.
The [sampled solver](sampled-diffraction.md) compares this ideal disk
with a discrete pupil at several resolutions and padding factors. [W03](image-quality.md)
uses traced phase and weighted spectra on shared physical axes. The symmetric disk cannot detect a reversed
axis or phase sign. The [tilted pupil](tilt-reference.md) checks both
by introducing a known off-axis displacement. No qualification of an actual lens follows from these
analytic values.
