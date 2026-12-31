# Field diffraction · M9 / P03

Open **Cooke triplet** in the native design studio and choose **Diffraction**.
Select a field and line. Start at 128², then compare 256² before using a
small change to judge a design. Read the signed wavefront or PSF under the
pointer and move along the MTF graph for both directions at one frequency.
The default marker is a quarter of the displayed bandwidth. In a centered
system the field lies in the y meridian. X is sagittal and y is tangential.
For tilted or decentered prescriptions the curves use the local detector axes.

**Weighted spectrum** combines the project's line energies at this field.
The wavefront and its statistics always refer to the selected line alone.
**Detector trial** shifts the last gap in µm for this view. Its offset, grid,
zoom and spectrum toggle are temporary. To keep a detector position, change
the final gap in the prescription and save a studio copy. Work runs off the
UI thread. Cancel stops the request, Retry starts it again, and a changed
request invalidates all previous maps and readouts.

## Reproduction at the supplied 79 mm detector gap

The following are calculated with 128 samples across the pupil and a 512²
PSF. Frequencies are in cycles/mm. F, d and C are 486.1327, 587.5618 and
656.2725 nm, respectively. The weighted row uses 1:2:1 with the d chief
as its origin. The MTF values in different rows have different frequencies.

| Field | Line | Chief y (mm) | RMS (waves) | Strehl | Frequency | Sagittal | Tangential |
|---:|:---|---:|---:|---:|---:|---:|---:|
| 0° | d | 0 | 0.3411 | 0.03041 | 42.20 | 0.0491 | 0.0491 |
| 4° | d | 7.02802 | 0.3606 | 0.04279 | 42.10 | 0.0358 | 0.0738 |
| 8° | F | 14.10933 | 0.4198 | 0.04326 | 50.56 | 0.0122 | 0.0265 |
| 8° | d | 14.10812 | 0.3731 | 0.03812 | 41.82 | 0.0244 | 0.0587 |
| 8° | C | 14.11097 | 0.2847 | 0.07761 | 37.45 | 0.0287 | 0.0802 |
| 8° | weighted | 14.10812 | 0.3731 | 0.03566 | 50.56 | 0.0094 | 0.0140 |

Refining the weighted case to 256² gives 0.37296 waves, Strehl 0.03580,
sagittal 0.00943 and tangential 0.01393 at 50.56 cycles/mm. The low contrast
at the original gap is an imaging result. The **Apply focus** control in the
studio uses geometric RMS and will change the gap and all these numbers.

## Model and sampling

The [sequential trace](studio-geometry.md) launches a uniform collimated
disk. A ray carries optical path including the incident plane-wave phase.
In final detector coordinates let *d* be the perpendicular distance from the last optical vertex to the sensor, *r* the intercept,
*s* the transverse slope, *t* the selected chief intercept and *n* the
last index. Use mm throughout, with vacuum wavelength λ in mm. Continue
the final ray in the image medium back to a plane parallel to the sensor
through that vertex. Use the last reflection or index change at each
wavelength, falling back to the first vertex for a clear aperture alone.
Transparent trailing faces still clip rays and set the detector frame.
Using the nominal final gap to scale the synthetic FFT grid cancels in
the sensor pitch.

```text
p = r − d s
R = sqrt(d² + |p − t|²)
W = (OPL − OPL_chief_of_this_line + n [R − d sqrt(1 + |s|²)]) / λ
q = n (p − t) / (λ R)
```

W is the unwrapped optical path difference in waves. The detector-space
phase at displacement u from t is locally 2π(W − q·u), from the first
derivative of the spherical propagation distance. Each launch triangle is
mapped to angular frequency q in cycles/mm. Interpolate W linearly, with
field amplitude proportional to the square root of the launch-to-q area
ratio. This transports geometric flux under a single-valued angular map.
The plotted pupil removes the flux-weighted piston only. It retains tilt,
defocus and higher aberrations. RMS uses the same weights. PV covers the
illuminated grid samples.

The scalar FFT uses a fourfold zero pad. For grid increment Δq and padded
side m, sensor pitch is 1/(m Δq) mm and OTF spacing is Δq cycles/mm. Each
line's angular grid may drop a constant carrier, which affects field phase
only. All lines use a common detector origin, axes and pitch. Normalize
each PSF to unit integral. Weight it and its **complex** OTF by line
energy times the surviving launch fraction. This preserves lateral color.
The MTF is the absolute value after summation. Strehl divides the highest
sampled PSF value by the peak from the same weighted pupils at zero phase.
A peak between samples can reduce this estimate. The PSF display uses
10 log₁₀ of intensity relative to the peak, clipped below −40 dB.

## Independent numerical checks

Run from the repository root.

```sh
cargo test --release --locked -p meridian-project --lib field_quality -- --nocapture
cargo test --locked --manifest-path prototypes/workbench/Cargo.toml studio::quality
```

[The reference tests](../crates/meridian-project/src/studio/field_quality/tests.rs)
use a 10 mm beam and a paraboloid with radius −200 mm, conic −1,
100 mm detector gap and d light. On axis this reflector has equal optical
paths. Check RMS and PV below 10⁻⁹ waves, Strehl and image normalization
within 10⁻¹¹, and the cutoff from the marginal ray direction. The circular
pupil overlap formula 2(acos v − v√(1−v²))/π at six fractions v of cutoff
agrees within 0.00067 absolute MTF on both axes. This continuum check allows
0.003 for the rasterized boundary and weak angular apodization.

At 2° the reference independently solves the tilted incident line against
the parabola by the quadratic formula, reflects from the analytic gradient
and includes the reversal of detector y. Four signed ray comparisons include
skew and meridional samples. The path bound of 5×10⁻⁹ waves accommodates
subtraction of approximately 170,000 waves in double precision. The reference
inverts this angular map on a grid at half the production spacing, estimates
the Jacobian by central differences and directly sums phasors and sheared
pupil correlations. It uses neither the production ray tracer nor its mesh
or FFT to obtain these reference values.

| 2° check | 128² production | Direct reference |
|:---|---:|---:|
| RMS (waves) | 0.092052 | 0.092073 |
| PSF at origin / ideal peak | 0.738181 | 0.738120 |
| PSF at y = −4 pixels / ideal peak | 0.200405 | 0.200104 |
| Sagittal MTF at bin 32 | 0.676671 | 0.676263 |
| Tangential MTF at bin 32 | 0.555458 | 0.555366 |

The largest absolute differences are 0.00035 over five PSF samples and
0.00080 over six MTF samples. The tests allow 0.002 waves RMS and 0.004 in
normalized intensity and contrast. These bounds are below one grid interval
(1/128) and allow for different samplings of the hard edge. They distinguish
the observed directional and signed PSF differences at this field. They are
specific to these fixtures. Additional tests verify absolute registration
when switching between F and C, complex OTF against direct PSF integration,
clipping, undersampling, invalid requests and cancellation.

## Limits

Use near focus at moderate aperture. This is a local scalar angular
spectrum model with an ideal optical path through each interface. It omits
vector diffraction, coatings, polarization, absorption, detector response
and propagation beyond the local image patch. The spectral weights specify
relative incident energies. It does not model interference between lines.
The last medium is extended back to the phase reference described above.
The panel warns if there is no resolved exit cone or the true transverse
ray direction differs from −qλ/n by more than 10% of the largest transverse
direction difference from the chief. This conservative near-focus screen
catches large angular errors such as a cover window near a caustic.
Treat flagged results as qualitative only. This check does not bound
the error in contrast. Splitting an air gap with a transparent plane
should change no physical result. The regression checks RMS waves and
Strehl to 10⁻⁹, allowing optical path subtraction roundoff. Across 16
independent triplet variants the largest changes were 3.65 × 10⁻¹² waves
and 1.24 × 10⁻¹² in Strehl.

A missing chief ray, non-clipping trace failure, unresolved map or detected
fold prevents calculation. Triangles with any clipped corner are omitted,
so partial apertures can underestimate transmission. A half-wave jump along
a mesh edge or between adjacent illuminated grid samples triggers a warning.
Disregard quantitative values in that case. No finite sampling check can
exclude every narrow obstruction, caustic, unresolved phase change or
periodic wrap. Confirm convergence by refinement, especially near clipping.
