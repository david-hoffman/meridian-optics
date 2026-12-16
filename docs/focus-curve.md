# U20 · Through focus

The curve shows how the geometric RMS radius about the moving centroid
changes as the detector moves. For the [singlet](../examples/singlet.json),
the blue marker starts at a gap of about 49.153 mm and an RMS radius of
39.26 µm. The ring marks the sampled minimum near 48.625 mm and 13.11 µm.
Hover to read a value. Click inside the plotting area to propose a detector
gap. The horizontal position determines the gap, regardless of the height
of the pointer. The worker calculates the committed result on CPU.

## Geometry and calibration

The horizontal axis is the final gap in mm from the last surface vertex
toward +z. The vertical axis starts at zero and shows RMS **radius** in
µm. Both axes are linear. The plot samples 129 uniformly spaced gaps and
adds the exact current and best positions so the line passes through both
markers. Hover uses the quadratic directly between samples.

The default window extends 3% either side of the valid best gap. It
expands to include at least 0.5% either side of the current gap. Without
a valid minimum the window extends 10% either side of the current gap.
If the lower endpoint would intersect the optics, move it halfway from
the clearance boundary to the nearer valid marker. At the limit of
floating-point resolution use the marker itself. The detector must stay
strictly beyond every vertex, clear edge and transmitted exit. The
[implementation](../prototypes/workbench/src/focus_curve.rs) rechecks
clearance after converting a click to mm.

A flat curve has no unique best focus. A diverging beam or a calculated
minimum inside the optics may have no reachable minimum. A fully blocked
beam has no curve. Invalid ranges and non-finite calculations suppress
interaction. These are geometric predictions for a fixed on-axis bundle
in a homogeneous image medium, with no diffraction or additional clipping.

## Evaluating the curve

Use the [worker](worker.md) design and frame from the same accepted
completion. Distances below are in metres. Choose reference gap `a` at the
CPU minimum if admissible, otherwise at the axial clearance boundary.
The boundary is a mathematical origin only. For each transmitted exit,
let `z₀` be the last vertex, `(x,y,z)` the hit, and `d` its outgoing
direction. With averages weighted by transmitted pupil flux, compute

```text
q = (dₓ, dᵧ) / d_z
p = (x,y) + (a − (z − z₀)) q
P = p − ⟨p⟩                    Q = q − ⟨q⟩
RMS²(g) = ⟨P·P⟩ + 2(g−a)⟨P·Q⟩ + (g−a)²⟨Q·Q⟩
```

These are the [spot equations](spot.md) with a shifted origin to reduce
cancellation near focus. The view uses weighted online updates with
compensated sums for the centered products. Failed rays contribute
nothing. Zero-weight transmitted rays constrain clearance only. The
radius is the norm of an affine function, so the larger endpoint value
bounds the whole interval. The graph allows 10% vertical headroom,
using a 1 µm scale if both endpoints are exactly zero.

The worker makes one cancellable pass over the exits when a new bundle
appears. The cache holds a weak reference to the immutable exit allocation.
A detector-only edit can reuse the same allocation and moments. Repaints
and pointer motion then cost constant work independent of ray count.
A new bundle at the same revision is measured afresh.

## Checks

```sh
cargo test --locked --manifest-path prototypes/workbench/Cargo.toml focus_curve::
```

At 33 gaps each for the clear singlet and a 4 mm front aperture radius,
the view must agree within 10⁻⁸ µm with both CPU analysis and an independent
two-pass sum of squared distances from the directly projected centroid.
The unequal-weight moving-centroid fixture checks an analytic radius to
10⁻¹² m. Additional cases exercise detector clearance on a diverging
system, parallel exits, total loss, repeated revisions and cached refocus.
A simulated pointer click on the painted minimum returns one gap within
10⁻⁵ mm of the expected value. These test tolerances concern arithmetic
and coordinate conversion. Optical accuracy also depends on the model and
pupil sampling.
