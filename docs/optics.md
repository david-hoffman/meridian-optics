# Optical conventions and validation

The first design problem is a centered imaging lens. These are reference cases and release criteria. Each new analysis needs a test that can fail even when the rendered layout looks plausible.

## Coordinate and measurement rules

- Use right-handed coordinates. Light initially travels along +z, with +y up on a meridional layout. The first vertex is at z = 0. Positive radius places the center of curvature toward +z in local coordinates. Use an explicit plane or zero curvature for a flat surface.
- Evaluate distances and wavelengths in metres, angles in radians and unit directions in CPU `f64`. Label all conversions at file, plot and API boundaries. The worked example below uses **mm** throughout unless labelled otherwise.
- Specify vertex spacing and medium **after** each surface. A clear semi-diameter is a radius. Keep physical clear apertures separate from the illuminated pupil. A stop limits the bundle, and its image through preceding optics defines the entrance pupil.
- Intersect the specified surface branch nearest its vertex. On a sphere, use the cap containing the vertex. A ray approaching a negative-radius surface can encounter the unused hemisphere first. Test the aperture at the actual hit.
- For a homogeneous segment of length `s`, add `n s` to the optical path length (OPL). Record endpoints. For wavefront error, also specify a reference sphere, pupil, wavelength, and removed terms. The [planar pupil reference](wavefront-reference.md) checks signed phase and disk-mode projections on a uniform aperture.
- Normalize a point spread function by total energy. State the vacuum wavelength and the index of the image medium. Use the [clear circular pupil](diffraction-reference.md) to check the incoherent cutoff, units and energy lost to a finite crop.
- Keep the launch ID and record where each ray first fails. Distinguish clipping, no forward intersection, total internal reflection (TIR) and invalid numerics. Exclude failed rays from spot statistics, report losses, and return an undefined metric if none survive.

## First benchmark · a symmetric singlet

Launch a parallel on-axis beam of diameter 10 at z = −1 through this synthetic prescription. Take the index of air as exactly 1. The glass is nondispersive. The image plane is at the paraxial focus.

| Surface | Vertex z | Radius | Clear semi-diameter | Following index |
| --- | ---: | ---: | ---: | ---: |
| Front | 0 | +50 | 10 | 1.5 |
| Rear | 5 | −50 | 10 | 1 |
| Detector | 5 + 2900/59 | Plane | Unbounded | — |

### First order

For height and reduced angle `(y, nθ)`, a surface subtracts `P y` from the reduced angle, with `P = (n_out − n_in) / R`. A gap adds `(t/n) nθ` to height. Both powers are 0.01/mm. With `d = 5/1.5`, the total power is `P₁ + P₂ − d P₁ P₂ = 59/3000` per mm.

- Effective focal length (EFL) in air is **3000/59 = 50.847457627119 mm**.
- Back focal length (BFL) from the rear vertex is **(1 − d P₁) EFL = 2900/59 = 49.152542372881 mm**.

### Finite rays

At launch set x = 0, y = h. A ray at h = 0 remains on axis. A ray at h = 5 hits the rear at (y, z) = (4.84895488849550, 4.76432091859926), with outgoing (dy, dz) = (−0.0992864291450121, 0.9950588952356702). Its OPL from z = −1 to the detector is 57.65842275505318.

| h | Axis crossing from rear vertex | Signed detector y |
| ---: | ---: | ---: |
| 1 | 49.121294448143 | −0.000614895209878 |
| 2.5 | 48.956688751999 | −0.009664194391115 |
| 5 | 48.361049957437 | −0.078974677781458 |

Use absolute errors ≤ 1e−12 m in length and ≤ 1e−12 in direction components for these well-conditioned CPU fixtures. Reverse the sign of h to reverse y while preserving the crossing. Rotate about z to exercise both transverse axes. With decreasing h the crossing should approach the paraxial BFL.

### Uniform pupil and focus

Assume uniform irradiance across the input disk, unit transmission and no diffraction. Symmetry fixes the centroid on axis. For detector height `p` and exit slope `q`, shifting the detector by Δ gives height `p + q Δ`. Minimize the mean square over pupil **area** at `Δ = −⟨p q⟩ / ⟨q²⟩`. Equally spaced rays along one diameter give a different weighting.

| Detector gap from rear vertex | Geometric RMS radius |
| ---: | ---: |
| Paraxial, 49.15254237 mm | 39.263431 µm |
| Minimum RMS, 48.62539962 mm | 13.108394 µm |

The M0 CLI uses 128 equal-area annuli plus a separate marginal diagnostic ray. It gives 39.262813 µm at the paraxial plane and 13.108176 µm at 48.625408 mm. Allow 0.002 µm RMS error and 0.000020 mm gap error against the dense reference for this quadrature. Individual ray tests use the tighter tolerances above.

This independent Python 3 check uses signed Snell angles and iterates the second sag for this specific lens. The 10,000 equal-area annuli reproduce the continuum results within 0.00001 µm in RMS and 0.000001 mm in gap. Double the samples to check convergence.

```python
from math import asin, sin, sqrt, tan

bfl = 2900 / 59

def through(h):
    def sag(y):
        return 50 - sqrt(2500 - y*y)
    a = -asin(h / 50)                       # forward normal
    t = a + asin(sin(-a) / 1.5)
    y = h
    for _ in range(12):
        y = h + (5 - sag(y) - sag(h)) * tan(t)
    a = asin(y / 50)
    u = a + asin(1.5 * sin(t - a))
    return y + (bfl + sag(y)) * tan(u), tan(u)

for h in (1, 2.5, 5):
    p, q = through(h)
    print(h, bfl - p/q, p)

N = 10_000
A = B = C = 0.0
for i in range(N):
    p, q = through(5 * sqrt((i + 0.5) / N))
    A += p*p
    B += p*q
    C += q*q
print(bfl - B/C, 1000*sqrt(A/N), 1000*sqrt((A - B*B/C)/N))
```

## Validation as capabilities grow

| Capability | Independent check |
| --- | --- |
| Interfaces | Air to 1.5 at 30° from the normal transmits at arcsin(1/3). A parallel plate restores direction. Reverse a transmitted path to recover the incident ray. At 1.5 to air, test 41° transmission and 42° TIR. |
| Geometry and stops | Test the rim and both sides of it, rays diverging from the surface, tangency and a blocked field. A chief ray aimed through powered optics must pass through the stop center. |
| Dispersion | Evaluate a documented Sellmeier model in its stated wavelength units and domain. For [N-BK7](https://raw.githubusercontent.com/polyanskiy/refractiveindex.info-database/main/database/data/specs/schott/optical/N-BK7.yml), expect n = 1.5168000345 at 0.5875618 µm. Pin coefficients, source revision, license, reference medium and temperature before shipping material records. Flag extrapolation. |
| Off-axis performance | Compare signed transverse ray fans and centroid shifts under mirrored fields. Match a second implementation on an independently authored multi-element lens with the same stop, field coordinates, wavelength and image plane. |
| Aspheres and folded systems | Verify [local sag and normals](conics.md#w08--local-cpu-profile) at the vertex and on both sides of the rim. Use the [independent conic fixtures](conics.md) to test signed curvature, branch, clearance and first-hit ordering. Recover spheres when conic and polynomial coefficients vanish. Check a paraboloid focusing axial parallel rays at half its vertex radius in magnitude. Preserve path length under rigid frame changes. |
| Wave optics | A uniform circular pupil at low numerical aperture gives a first dark ring at approximately 1.22 λ times image-space f-number in air. Verify unit integrated point spread, normalized MTF at zero frequency, the incoherent cutoff and sampling convergence. |
| Optimization and tolerancing | Recover the singlet focus above without moving the lens or losing rays. Check gradients by step refinement. Compare small independent perturbations with linearized variance and save random seeds. |
| Non-sequential tracing | Account for source power across collected, absorbed, escaped and truncated paths. For a bare lossless air-to-1.5 boundary at normal incidence expect 4% reflection and 96% transmission. |

## Technical references

- [PBRT, Specular Reflection and Transmission](https://www.pbr-book.org/4ed/Reflection_Models/Specular_Reflection_and_Transmission) derives vector refraction, TIR and Fresnel weights. Check the incident direction convention when comparing equations.
- [PBRT, Realistic Cameras](https://pbr-book.org/3ed-2018/Camera_Models/Realistic_Cameras) discusses spherical branch selection and pupil sampling, including tracing from the film.
- [RayOptics, Optical Calculations and Analysis](https://ray-optics.readthedocs.io/en/latest/optical/index.html) describes sequential interfaces and gaps. See [design references](references.md) for cross-checks against other optical software.
