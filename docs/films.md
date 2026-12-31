# P06 · Films, polarization and propagation

## Try a coating

1. In Design Studio choose **New**. In **Prescription**, set the single plane's
   medium after it to **Fixed index** (1.5). In **Fields & lines**, set the
   wavelength to 550 nm and leave the field at 0°.
2. Open **Films & polarization** with the centered, unpolarized ray. The bare
   air-to-glass surface transmits 96% of input power. Choose **+ Layer**.
   The initial index 1.38 and normal thickness 99.63768 nm give 98.58895%
   and a +90° transmission phase. Change index, then use **λ/4** to retune
   for the current line. Changing line alone keeps the physical film fixed.
3. Add layers in order from incident medium to substrate. Use the arrows to
   change order. Select other surfaces or fields to inspect local s and p
   coefficients and cumulative power. The reflectance curves scan incidence
   at this one interface from 0° to 85° in half-degree steps. A missed or
   clipped ray, total internal reflection on the geometric path or an invalid
   stack replaces the analysis with a diagnostic.
4. Choose linear or circular input, vary the polarized fraction, and rotate
   the analyzer. Pupil x and y are in units of the entrance radius. Detector
   power and analyzer power both use unit **incident** power. The latter
   includes the effect of the analyzer. The former excludes it.

**Save as** preserves the stack on each surface and the selected field and line
in the Studio JSON. Launch and beam controls are session settings. Reopening
starts at pupil (0, 0), unpolarized, zero azimuth, ellipticity and analyzer
angle, waist radius 50 µm and distance one Rayleigh length.

## Optical conventions and checks

The [sequential trace](studio-geometry.md) supplies real indices, directions
and normals. Each stack contains up to 64 isotropic, lossless layers with
constant index 1–10 and thickness 0.01–100000 nm. Use exp(ikz − iωt) and
vacuum wavelength λ. At local incident angle θ, each medium has
q = √(n² − n₀² sin²θ), taking the forward or decaying root. For thickness d
write δ = 2πdq/λ. Continuity of tangential electric and magnetic fields
gives the matrix from back to front of each layer

```
Yₛ = q,  Yₚ = n²/q
M  = [ cos δ       −i sin δ / Y ]
     [ −i Y sin δ   cos δ       ]
```

Apply the matrices from substrate to incident side. The implementation
uses sin(δ)/δ at the critical limit and rescales evanescent layers to avoid
overflow. The complex transmitted amplitude includes the factor
√(Re(q_out)/q_in) for power. A closed exit has zero transmitted power.
Each polarization must satisfy |r|² + |t|² = 1 to 10⁻⁹ or the evaluation
fails. This guard detects numerical breakdown. It is separate from the
tighter analytic checks below.

The Jones matrix rotates between local bases at every encounter. The first
axis s is parallel to direction × incident-side normal. The second is
direction × s. Normal incidence retains the preceding transverse X.
A perfect conductor reflects with coefficients (−1, +1) in these bases.
The launch and detector use their X axes projected transverse to the ray.
Common geometric phase cancels in the displayed powers. Relative film
phase remains in the Jones matrix. A pure state with complex components
(x, y) gives I = |x|² + |y|², Q = |x|² − |y|² and U + iV = 2 conj(x)y.
Positive circular input has V = 1. Mixed input adds the powers of the
polarized component and equal incoherent X and Y components.

* For a single quarter-wave film the normal input admittance is n²/n_out.
  At n = √1.5 the reflection vanishes. The calculated residual power was
  1.6 × 10⁻³⁴. Tests also compare a two-layer stack to its transformed
  admittance, an oblique slab to a multiple-reflection series, and an
  evanescent gap to the tunneling formula. Absolute amplitude or power
  tolerance is 4 × 10⁻¹³, allowing for accumulated double-precision error.
* For a bare 2 mm plate of index 1.5 in air at the Brewster field
  atan(1.5) = 56.309932° the direct s power is (1 − (5/13)²)² =
  0.72602499912468. The p power is 1. At half polarized fraction along Y
  the computed detector power is 0.93150624978117. An analyzer at 90°
  passes 0.75. Tests use 2 × 10⁻¹² absolute for Stokes and powers allowing
  for geometry, basis changes and two transfers. Further tests rotate the
  incidence plane by 90° and reverse circular helicity at a fold.

Only films within one surface interfere. The calculation follows one direct
path through the lens. It excludes ghost paths, absorption, birefringence
and polarization weighting of imaging metrics.

## Propagate a scalar beam

Choose an air exit and 550 nm. Expand **Gaussian propagation in the exit
medium**. The beam starts at a separate flat waist in this homogeneous
medium. It shares the selected wavelength and exit index with the traced
ray. No lens pupil or coating is applied. The input amplitude exp(−r²/w₀²)
has a 1/e² intensity radius w₀. With λₘ = λ/n and zR = πw₀²/λₘ, the
paraxial prediction is w₀ √(1 + (z/zR)²).

The forward angular spectrum applies exp(i 2πz √(1/λₘ² − fₓ² − fᵧ²))
to every spatial Fourier component, including the carrier. Evanescent
components decay. The inverse FFT divides by the sample count. The
Rust API `film::Plane::propagate` accepts complex periodic square grids
at constant pitch. The panel uses 128 × 128 samples spanning eight
predicted output radii, with second-moment radius √(2〈r²〉). Squared norm
compares integrated squared amplitudes. Tight waists need particular
care with periodic wrap, evanescent content and vector effects.

At w₀ = 50 µm and z = zR = 14.27997 mm in air the computed radius was
70.710895 µm against 70.710678 µm paraxial, a 3.07 ppm increase. The
largest relative deviation at 0, 1, 2 and 4 zR was 5.77 ppm, consistent
with the leading correction of order (λₘ/(πw₀))²/2. Tests allow 8 ppm
in radius and 8 × 10⁻⁶ absolute in peak intensity relative to the waist
peak. Squared norm changed by less than 3 × 10⁻¹⁴. Individual propagating,
grazing and evanescent harmonics match analytic complex fields within
2 × 10⁻¹⁴ absolute.

```sh
cargo test --release --locked -p meridian-core --lib transform_tests
cargo test --release --locked -p meridian-project --lib studio::film
```
