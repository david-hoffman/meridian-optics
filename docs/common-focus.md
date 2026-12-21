# I24 · One detector for the whole image

The [saved achromat](../examples/achromat.json) gives a different answer
to “Where should I put the detector?” depending on which fields matter.
Moving the detector 0.451140 mm toward the lens reduces the weighted
RMS radius from 27.672 to 22.545 µm. The centre of the image gets
substantially worse. Its RMS radius goes from 1.026 to 16.172 µm.

| Design | Detector choice | Rear gap (mm) | On-axis RMS (µm) | Weighted RMS (µm) |
|---|---|---:|---:|---:|
| Achromat | Saved | 95.390000 | 1.026 | 27.672 |
| Achromat | Paraxial d line | 95.368450 | 1.375 | 27.235 |
| Achromat | On-axis RMS | 95.394743 | 1.012 | 27.770 |
| Achromat | All-field RMS | 94.938860 | 16.172 | 22.545 |
| Crown | Saved | 98.390000 | 20.856 | 35.103 |
| Crown | Paraxial d line | 98.672625 | 25.121 | 41.542 |
| Crown | On-axis RMS | 98.255954 | 20.306 | 32.696 |
| Crown | All-field RMS | 97.844009 | 25.022 | 29.214 |

The two designs use the [same stop, fields and spectrum](achromat.md).
Each column reports a **radius about the centroid**. The d line
provides the paraxial gap only. All RMS values include the F, d and C
lines with weights 1, 2 and 1. The fields −3°, 0°, +3° and +6° have
weights 1, 2, 1 and 1. Each field and line uses 32 equal-area rings
and 16 azimuths. The comparison is geometric. It omits diffraction,
Fresnel losses and absorption.

A focus preview should name the contributing fields, spectrum and
criterion. These results inform the [workflow review](workflow-review.md).
The example leaves both prescriptions and the desktop controls unchanged.

## What the solve minimizes

Let g be the physical gap from the last vertex in metres, positive
along +z. In the homogeneous image medium the hit of transmitted ray i
is pᵢ + g qᵢ, where pᵢ is the extrapolated transverse position at the
last vertex plane and qᵢ = (dx/dz, dy/dz). Subtract the field's weighted
mean position and slope to get Pᵢ and Qᵢ. Centre all colors together
within that field. This retains lateral color while removing the
separation between different image locations.

For field f, E_f is the weighted mean over its surviving area samples,
including their source spectrum weights. Let w_f be its requested field
weight times its transmitted fraction. The squared objective is

```text
R²(g) = Σ_f w_f E_f[ |Pᵢ + g Qᵢ|² ] / Σ_f w_f
g*    = −Σ_f w_f E_f[ Pᵢ · Qᵢ ] / Σ_f w_f E_f[ Qᵢ · Qᵢ ].
```

The [spot fit](../crates/meridian-core/src/spot.rs) already accumulates
these centred products. Each field divides by its own scaled sum of
transmitted weights. The [comparison](../crates/meridian-project/src/comparison.rs)
applies w_f once. Even a field with a minimum behind the lens contributes
its products. With zero curvature there is no unique minimum. A dark
field carries zero weight. With no light or an unresolved positive-weight
launch the comparison offers no focus. A candidate must clear the rear
vertex, all sampled exits and the entire optical train including
unsampled rims. A rejected minimum is never moved to the nearest edge.

`Design::compare_with_focus` returns the original report and an optional
candidate gap in metres. A fresh trace at that gap gives the corresponding
radii. The existing comparison API, stored design and CSV formats stay
unchanged. The candidate is specific to a fixed set of exit rays and
weights. Changing the stop, fields, glass or sampling requires a new fit.

## Checks that distinguish the criteria

* Pooling all fields under one centroid places the achromat detector at
  25.681436 mm. Averaging the individual best gaps puts it at 94.945144 mm.
  The two operations respectively include image height in the blur and
  ignore differences in curvature of the field variances.
* Reducing the crown's rear semi-diameter from 8 to 4.925 mm leaves
  499 of 512 rays at each of ±3° per color, all rays on axis and
  487, 485 and 485 at +6° for F, d and C. The sampled weighted transmission
  is 0.9794921875. The best gap is 97.856504 mm, giving 28.895 µm.
  Ignoring field throughput gives 97.847060 mm. Restoring the original
  color proportions after clipping gives 97.856688 mm. These results
  describe the sampled pupil. [I25](https://github.com/david-hoffman/meridian-optics/issues/351)
  checks how well that grid resolves the curved boundary.
* A signed cancellation test uses three equal-weight fields with two
  rays at x = ±1 m and slopes kx. For q = 2⁻⁶⁰, choose k = −q, −q²
  and +q in inverse metres. The minimum is 1/(2 + q²) m. Ordinary
  compensated summation lost the middle term and sometimes reported
  no forward minimum. Retaining the low parts of products and sums
  in a floating-point expansion gives 0.5 m in all six orders. This
  check covers aggregation of the fitted binary64 coefficients. It
  does not bound every ill-conditioned ray fit.

## Reproduce the comparison

```sh
cargo run --release --locked -p meridian-project --example common_focus
python3 -B tools/common_focus_reference.py --convergence
python3 -B tools/common_focus_reference.py --clipped
python3 -B -m unittest discover -s tools -p test_common_focus.py
cargo test --locked --release -p meridian-core -p meridian-project --lib common_plane
```

The [independent reference](../tools/common_focus_reference.py)
reconstructs the lenses from their design equations, traces skew rays
by signed angles and projects onto the saved detector and planes 1 mm
to each side. A parabola through the three squared radii determines
the minimum. Fresh projections 0.1 mm to each side check both the sign
of the curvature and symmetry to 10⁻¹⁴ mm². The Rust example recompiles
and traces at each of the four candidate planes and verifies that the
common gap is independent of the starting plane.

At matching grids the absolute limits are 10⁻⁷ mm in gap, 10⁻⁵ µm in
RMS radius and 10⁻¹³ in transmitted fraction. The 28 rows on Debian 13
agreed within 5 × 10⁻¹³ mm and 2 × 10⁻¹² µm at printed precision.
Doubling rings and azimuths from 16 × 8 to 32 × 16 to 64 × 32 made
the final changes in gap and both radii less than 30% of the first
changes for both clear designs. The last change in gap was 0.0000490 mm for the crown
and 0.00000072 mm for the achromat. These differences measure sampling
sensitivity. Agreement across implementations at a fixed grid cannot
establish a continuum error bound.
