# Geometric spots and refocus

For [the singlet](../examples/singlet.json), moving the detector toward the
lens by about 0.527 mm brings the RMS radius from 39.26 µm to 13.11 µm.
This is a geometric prediction in a homogeneous image space. It omits
diffraction, surface reflectance and absorption. The reported minimum
keeps the same transmitted rays and follows their moving centroid.

## Sampling the illuminated disk

Let the incident disk have radius `R`, with `N ≥ 1` rings and `M ≥ 3`
azimuths. Use at most 1,048,576 samples in one generated pupil. For
zero-based ring `i` and azimuth `j`, the input sample is

```text
id = i M + j             weight = 1 / (N M)
ρ  = R √((i + ½) / N)    φ = 2π j / M
position = (ρ cos φ, ρ sin φ, z_launch)
direction = (0, 0, 1)
```

Equal intervals in squared radius give equal annulus areas. The midpoint
rule excludes the exact center and outer rim. Uniform azimuths integrate
the transverse first and second moments of a complete ring exactly in real
arithmetic. An obscured or vignetted pupil needs a convergence check in
both dimensions. A sharp aperture boundary can change the accepted count
by an entire ring.

At a coincident entrance aperture, rounding trigonometric products can put
a single azimuth just outside the inclusive rim. The sampler tries the
computed Cartesian components and up to two neighboring floating-point
steps in either direction. This accounts for rounding of sine, cosine
and the product. An accepted pair must reproduce `ρ` exactly under the
same radius calculation as the aperture and axial intersection tests.
Failure to find a pair reports `UnresolvedRing`. The aperture remains strict.
After refraction, accumulated intersection error can affect individual
decisions at internal rims. Record the affected rays and vary the sampling
before interpreting tiny asymmetric residuals.

### Reproducible radius calculation

The last bit of the platform `hypot` result can vary. Even the apparently
equivalent `sqrt(x*x + y*y)` can skip a required radius entirely because
it rounds three operations before taking the square root. D09 uses the
same compensated Euclidean norm in the sampler and the tracer.

First sort the magnitudes so `a ≥ b` and scale both by the same power of two
if necessary to keep the dominant square and its rounding residual in range.
For rounded squares `A` and `B`, put `S = A+B`. FastTwoSum recovers the
addition error as `(A−S)+B`. Fused multiply-add recovers each product error.
Starting from `h = √S`, apply one Newton correction, then undo the scaling.

```text
e = ((A−S)+B) + (fma(a,a,−A) + fma(b,b,−B))
r = h + (fma(−h,h,S) + e) / (2h)
```

Either zero component gives the other magnitude directly. To reproduce
two independent nearest-radius checks in Python, convert the input floats
exactly to decimals and round the high-precision result to binary64 only
at the end.

```python
from decimal import Decimal, localcontext

with localcontext() as ctx:
    ctx.prec = 150
    for x, y in [(-0.0021018576628560257, -0.0008706179501327818),
                 (0.002217641669591221, 0.0009185772560283979)]:
        print(float((Decimal(x)**2 + Decimal(y)**2).sqrt()))
```

The expected radii are 0.002275034340400162 and 0.00240035804620894 m.
The tests also check both pairs after exact scaling by 2⁹⁰⁰ and 2⁻⁹⁰⁰.
These fixtures exercise rounding in both directions. They do not establish
correct rounding for all binary64 pairs.

## Spot definition

Distances are in metres. Let `z₀` be the last vertex and `g` a detector gap
in the +z direction. For each transmitted exit `(x, y, z)` with direction
`d` and positive `d_z`, define transverse vectors

```text
q = (d_x, d_y) / d_z
p = (x, y) − (z − z₀) q
r(g) = (x, y) + (g − (z − z₀)) q = p + g q .
```

Total flux sums all finite nonnegative input weights. Valid flux sums
transmitted weights only. Valid flux divided by total flux gives the fraction of incident
weight reaching an unbounded detector when total flux is positive.
Zero-weight diagnostics count as rays and constrain detector clearance.
They do not contribute to any moments. A failed ray has no detector point.
Zero valid flux leaves both current and best spot undefined.

Write `⟨·⟩` for a transmitted-weight average. The centroid is `⟨r(g)⟩`.
For `P = p − ⟨p⟩` and `Q = q − ⟨q⟩`, the squared RMS **radius** and
its stationary gap follow by expanding the square and differentiating.

```text
RMS²(g) = ⟨P·P⟩ + 2g ⟨P·Q⟩ + g² ⟨Q·Q⟩
g_best = −⟨P·Q⟩ / ⟨Q·Q⟩ .
```

A single ray or identical slopes give no unique minimum. The current
detector must lie strictly beyond the rear vertex and every transmitted
exit. A stationary point outside that domain yields no best spot. This
fit uses only sampled exits. Check the complete clear-aperture geometry
before applying a gap to a physical design. Very small slope variance can
make the estimated gap highly sensitive to ray errors.

## Computation and checks

The CPU accumulates centered products in input order with compensated
sums. Weight units cancel after dividing by the largest transmitted
weight. Adding a ray of weight `w` to weight `W` moves each mean through
`w/(W+w)` of its residual from the old mean. The increment of each
centered product sum is the product of the two residuals times
`Ww/(W+w)`. This follows by expanding around the updated mean. A second
projection directly from the exit points measures each requested spot,
avoiding cancellation in the quadratic at a sharp focus. Non-finite
results, unresolved relative weights and nonzero weighted squared
increments below the normal floating-point range produce errors.

Run `cargo test --locked -p meridian-core spot` and repeat with `--release`.

- **Convergence.** The [independent signed-angle calculation](optics.md)
  predicts 39.263431 µm at paraxial focus and 13.108394 µm at 48.62539962 mm.
  With 12 azimuths and 8, 16, 32, 64 and 128 rings, each doubling must
  reduce each error to less than 30% of its previous value. At 128 rings
  the RMS tolerance is 0.002 µm and the gap tolerance is 0.000020 mm.
- **Moving centroid.** Two rays `(2+g, 3)` and `(8−g, 1−g)` with relative
  weights 1 and 3 have squared separation `5(g−2)² + 20`. Their variance
  is 3/16 of that value. The minimum at 2 m and both squared RMS values
  at 1 and 2 m must agree within 10⁻¹² in their respective SI units.
- **Aperture losses.** A 4 mm clear radius in a 5 mm uniform beam radius
  passes 64% of the area. For 100 rings the accepted disk has RMS radius
  `4/√2` mm. Require absolute errors below 10⁻¹⁴ in flux and 10⁻¹² m in
  RMS. With 128 rings and 16 azimuths an aperture at 0.9375 mm passes 80
  rays. One representable step smaller passes 64. The centroid must stay
  within 10⁻¹² m of the axis.
