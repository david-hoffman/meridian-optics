# P02 · Sequential aspheres and mirrors

Use the native Design Studio with a Studio document. The classic 1.x
formats remain centered planes and spheres. Studio measures lengths in
mm, tilts and fields in degrees, and wavelengths in nm. Each row is one
surface encounter. The clear aperture is a disk in that row's own frame.

## Try a fold

The **Folded asphere** example uses an 8 mm beam, a 4 mm N-BK7 singlet
with radii +50 and −50 mm, a 12 mm air gap and a plane mirror. The front
face uses K = −0.8 and A4 = 0.000001 mm⁻³. The mirror's +45° X tilt
turns the nominal +Z direction into +Y. The 35 mm detector gap places
the sensor center at (0, 35, 16) mm. Unfold this system by removing the
mirror and changing the rear glass-to-sensor gap to 47 mm. The spot
has the same radius. Its local Y coordinate changes sign.

## Coordinates and limits

* The entrance disk is centered on the original z = 0 plane. A field θ
  launches along (0, sin θ, cos θ) in air. The first face can lie on
  either side of this plane. Its incident phase length is the dot product
  of launch direction and world hit position. Later segments add index
  times geometric distance. The detector reports coordinates in its own
  basis and slopes with respect to the final gap.
* Each row shifts its vertex along the preceding X and Y axes, then
  rotates the axes by right-handed rotations about X and the new Y.
  Set both shift and tilt to zero to inherit the preceding frame.
  A plane in the same medium can serve as a pure coordinate break.
  Its aperture still applies. After refraction advance the gap along
  local +Z. After ideal reflection keep the incident medium and reflect
  the previous axes about the vertex tangent plane. Negate reflected
  Y for a right-handed frame. The gap stays positive, even on a return
  path. The actual ray uses the normal at its hit.
* For u = x² + y², add u²(A4 + A6 u + A8 u²) to the
  [conic vertex sag](conics.md). Coefficient units are mm⁻³, mm⁻⁵,
  mm⁻⁷. Zero radius denotes a plane base. The rim must stay strictly
  inside the real domain. The analytic conic solution selects the
  incident root on the vertex sheet. For polynomial sag the solver
  bounds the disk and sag, then uses safeguarded Newton iteration.
  A bound on the largest possible radial slope times the ray's
  transverse slope must be below one. This proves a unique crossing
  if a root exists. An inconclusive bound gives a numerical error.
* The [clearance check](conics.md) tests coaxial runs. Across a break,
  adjacent surface bounds must separate along the intervening gap.
  This can reject close tilted layouts. It does not certify mechanical
  clearance between distant rows on folded paths. Each interaction
  requires forward incidence in the current frame. No alternate paths,
  ghost search or automatic stop aiming are implied.

## Independent controls

From the repository root run
`cargo test --locked --release -p meridian-project --lib studio::geometry::`.
The [fixtures](../crates/meridian-project/src/studio/geometry/tests.rs)
compare the folded and straight layouts over both fields and all three
lines. A parabolic mirror with R = −50 mm and K = −1 takes 41 axial
launches to (0, 0, −25) mm at a common phase length of 25 mm.
A pair of folds in glass restores parity. Three skew rays compare
against the separate interval-based W01 kernel after converting SI
units and the incoming phase.

For the polynomial surface use R = 40 mm, K = −0.5, an incident field
of 30°, a (2, 3) mm pupil point, glass index 1.5 and an 18 mm gap.
This independent Python check bisects the ray in z, differentiates
sag by a centered difference and solves for the jump in normal optical
momentum. Its two detector coordinates are 1.640320433802256 and
8.780179411139768 mm. The phase length is 29.77048581308836 mm.

```python
from decimal import Decimal as D, getcontext

getcontext().prec = 80

def sag(u):
    return (u / (40 + (1600 - u/2).sqrt())
            + u*u*(D("1.25e-5") + u*(D("-1.5e-7") + u*D("2e-9"))))

x = D(2)
lo, hi = D(0), D(2)
for _ in range(240):
    z = (lo + hi)/2
    y = 3 + z/D(3).sqrt()
    u = x*x + y*y
    if z < sag(u):
        lo = z
    else:
        hi = z
h = D("1e-22")
g = (sag(u+h) - sag(u-h))/(2*h)
m = [2*x*g, 2*y*g, D(-1)]
norm = sum(i*i for i in m).sqrt()
n = [i/norm for i in m]
d = [D(0), D("0.5"), D(3).sqrt()/2]
v = sum(i*j for i, j in zip(n, d))
k = -v - (v*v + D("1.5")**2 - 1).sqrt()
e = [(i+k*j)/D("1.5") for i, j in zip(d, n)]
t = (18-z)/e[2]
print(x+t*e[0], y+t*e[1], d[1]*y + d[2]*z + D("1.5")*t)
```

For these well-conditioned mm-scale cases use 10⁻¹² mm absolute
error on position and phase length and 10⁻¹³ on unit-vector components.
These budgets allow accumulated binary64 roundoff in rotations,
trigonometry, intersections and propagation, far below visible
wavelengths. The separate W01 comparison allows 10⁻¹¹ mm for two
interfaces, different root solvers and SI conversion. These are
numerical controls. The suite also
checks aperture loss, wrong-side incidence, total internal reflection,
a domain violation and interior overlap hidden by apparently clear rims.
