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

These are prescribed phases on an unobscured disk. W02 still needs to trace
actual optical paths, establish pupil and reference geometry for each field
and handle loss and unresolved samples. W03 covers diffraction and image
contrast. This reference gives no sampling guarantee for other phase maps.
