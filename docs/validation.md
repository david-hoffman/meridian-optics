# M1 independent numerical checks

Run `python3 -m unittest discover -s tools -p test_reference.py -v` from the
repository root. [The test](../tools/test_reference.py) uses Python's standard
library and runs the locked Rust CLI once per prescription. It checks the
round-tripped input, all 2,880 CSV launches across seven designs, each recorded
hit, the first failure and status counts, exit states, detector intercepts
and both spot reports. A refocused copy must give the independently fitted
gap in the source length unit whenever a forward minimum exists.
The calculations below use no output from the Rust tracer as reference input.

## Signed angles in one meridian

Use millimetres and radians. For a ray at signed height `y`, axial position
`z` and angle `u` from +z toward +y, the signed perpendicular distance of
the sphere center from the ray is constant along that ray. At a sphere of
vertex `v` and signed radius `R`, define

```text
b = y cos(u) + (v + R − z) sin(u)
i = asin(b/R)
a = u − i
y_hit = −R sin(a)
z_hit = v + 2 R sin²(a/2)
```

Here `a` is the angle of the forward normal and `i` the incidence angle
relative to it. Substituting the hit into the formula for `b` gives
`b = R sin(u − a)`. The principal arcsine gives the incidence from the
object side for these fixtures. On a plane, take `a = 0`, `z_hit = v` and
`y_hit = y + (v − z) tan(u)`. After aperture testing, the transmitted angle
is `a + asin((n_in/n_out) sin(u − a))`. A sine magnitude above one signals
total internal reflection. This reference assumes the specified caps have
forward intersections. It covers centered, on-axis collimated input only.

Rotate the signed meridional result by each sample azimuth to compare x and
y separately, including the sign after crossing the axis. Equally spaced
azimuths cancel the centroid on every surviving annulus. At detector position
`Z`, compute the mean `M(Z)` of the squared heights
`[y_exit + (Z − z_exit) tan(u_exit)]²` for the surviving annuli. Equal areas
give equal weights. For `s = 5 mm`, fit a parabola through three projections
`L = M(Z − s)`, `C = M(Z)`, `H = M(Z + s)`. Its minimum occurs at

```text
Z_best = Z + s (L − H) / [2 (L + H − 2 C)]
```

Project the rays again at this position to obtain the minimum RMS radius.
A parallel bundle has constant variance and no unique best focus. A
diverging bundle has a virtual minimum behind the exits. Neither has a best
forward gap. If all rays fail, both spot metrics must be absent.

## Fixture expectations

All lenses use a uniform 10 mm diameter incident beam in air, a glass gap
of thickness `t` and index `n`, then air. The table uses mm. Each row after
the first is a temporary variation of [the example](../examples/singlet.json)
expressed in µm with different surface IDs, testing unit conversion and ID
preservation through the same CLI.

| Lens | Front and rear radii | t | n | Detector gap | Annuli × azimuths | Distinguishing check |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| Singlet | +50, −50 | 5 | 1.5 | 2900/59 | 128 × 16 | Known meridional intercepts and focus |
| Meniscus | +25, +60 | 5 | 1.6 | 65 | 32 × 7 | Different signed surface powers, both principal offsets negative |
| Diverging | −50, +50 | 5 | 1.5 | 20 | 16 × 5 | Clear radii 6 mm, negative focal lengths, no forward minimum |
| Thick meniscus | +20, +12 | 38 | 2 | 12 | 16 × 4 | Best extrapolated gap intersects the rear rim |
| Plate | Plane, plane | 5 | 1.5 | 12 | 8 × 4 | Afocal, RMS radius 5/√2 mm |
| Steep rear | Plane, −6 | 4 | 1.5 | 12 | 50 × 8 | 32 annuli transmit, 10 reflect internally, 8 clip |
| Blocked plate | Plane, plane | 5 | 1.5 | 12 | 8 × 4 | Front clear radius 0.1 mm, zero valid flux |

The steep lens has clear radii of 4.6 and 5 mm. Rear incidence has sine
`y/6` in glass. The critical height is therefore 4 mm. The front clips
before the rear test. At the sampled radii `5 √((i + ½)/50)` the resulting
counts are exact. Clipped and internally reflected rays must retain their
last hit with no outgoing direction and no detector coordinates.

The thick meniscus focuses the sampled rays about 0.955 mm past the rear
vertex. At the 10 mm clear radius, the rear edge extends
`12 − √(12² − 10²) ≈ 5.367 mm` past that vertex. Suppress the fitted focus
and refocused copy because a physical detector here would intersect glass.

For paraxial checks use the two basis rays in height and reduced angle.
With metres for lengths, powers `p = (n − 1)/R_front` and
`q = (1 − n)/R_rear` (zero for a plane), and reduced gap `d = t/n`,
the output columns are `(1 − dp, −p − q(1 − dp))` and `(d, 1 − dq)`.
The test fixes the resulting rational matrix entries. For example, the
meniscus gives `A = 37/40`, `B = 1/320 m`, `C = −59/4 m⁻¹`, `D = 33/32`.
In air this puts the front principal plane at `(D − 1)/C = −1/472 m`
relative to the front vertex and the rear plane at `(1 − A)/C = −3/590 m`
relative to the rear vertex.

## Error budgets

Compare the same discrete samples with absolute tolerance 1e−12 in the
reported units (metres for lengths, inverse metres for C, dimensionless
for directions, weights, focal ratio, A and D). Check wavelength conversion
to 1e−21 m, including two lines of unequal weight in the meniscus file.
Constant indices give identical paths for these lines. IDs, ordering, statuses,
counts and missing values must match exactly.

The separate quadrature check repeats the singlet calculation with finer
equal-area annuli. Values below are independent Python reference estimates.

| Annuli | RMS at paraxial gap (µm) | Best gap (mm) | Minimum RMS (µm) |
| ---: | ---: | ---: | ---: |
| 128 | 39.262813488 | 48.625407767 | 13.108175889 |
| 8,192 | 39.263430901 | 48.625399620 | 13.108394424 |
| 16,384 | 39.263431014 | 48.625399618 | 13.108394464 |

The two dense calculations must agree within 1e−8 mm for all three
quantities. At 128 annuli the [singlet budget](optics.md) allows 0.002 µm
in radius and 0.000020 mm in gap against the denser calculation. These
bounds apply only to the specified singlet. Near a clipping or critical
boundary a different annulus count can change the survival fraction.
See the [M3 reference traces](trace-evidence.md) for off-axis, dispersive and multi-element comparisons.
