# U20 · Through focus

The curve shows how the geometric RMS radius about the moving centroid
changes as the detector moves. For the [singlet](../examples/singlet.json),
the blue marker starts at a gap of about 49.153 mm and an RMS radius of
39.26 µm. The ring marks the sampled minimum near 48.625 mm and 13.11 µm.
Hover to read a value. Click inside the inline plot to propose a detector
gap. The horizontal position determines the gap, regardless of the height
of the pointer. The worker calculates the committed result on CPU.

## I43 · Recover from an unresolved ray

1. Open the [grazing example](../data/validation/grazing-lens.json).
   The status names the rear surface. The gap to the detector stays
   at 15 mm. Four rays may be grazing. The application withholds
   the spot and the focus actions.
2. In row 1 change **Gap** to **24.156 mm**. Press Enter.
   Eight rays now transmit and the RMS radius reads 2035.208 µm.
3. Undo. The last good plots remain visible. Check **Lens revision 3**
   and **Plot revision 2**. The previous spot cannot drive Best RMS,
   Paraxial focus or the sweep.
4. Redo and choose **Best RMS**. Check 11.625002 mm and 988.434 µm.
   Save a copy. The original lens retains the ambiguous spacing.

| After Undo | After Redo and Best RMS |
| --- | --- |
| ![Previous spot and disabled focus actions](screenshots/grazing-undo.png) | ![Current focus at the corrected spacing](screenshots/grazing-resolved.png) |

This [six-ring example](batch.md#i43--why-one-uncertain-ring-can-change-best-focus)
demonstrates a change in ray status. Use finer sampling to study
actual transmission. On Linux, `smoke-x11.py --sweep-only` also
checks the keyboard commands, button and saved prescription.

## U144 · Explore a range without changing the lens

Open the [singlet](../examples/singlet.json). In the Detector panel
choose **Sweep…** or press **Ctrl + Shift + T** (Command on macOS).
This also works when the window is too short for the inline curve.
The sweep uses the current committed trace, so finish any edit and
wait for the worker to finish first.

1. Enter **48.5** in **Near gap (mm)**. Press Tab and enter **48.8**
   in **Far gap (mm)**. The endpoint RMS radii are **15.791 µm** and
   **17.947 µm**. The best radius lies between them at a rear gap of
   48.625408 mm. The blue dot is absent because the detector remains
   at 49.152542 mm, above this range.
2. Change the bounds to **49.1** and **49.2**. The blue dot is now
   visible. **Best** is below the chosen interval. Its 13.108 µm value
   still refers to the minimum over all admissible positions.
3. Move the pointer along the curve to inspect intermediate values.
   Clicking this diagram leaves the gap alone. **Automatic range**
   restores the initial limits. **Done** and Escape return to editing.
   No sweep setting enters the file or its Undo history. Use **Best RMS**
   in the editor if you want to move the detector to the minimum.

| Minimum inside the interval | Current detector inside the interval |
| --- | --- |
| ![48.5 to 48.8 mm in the minimum window](screenshots/sweep-narrow.png) | ![49.1 to 49.2 mm in dark mode](screenshots/sweep-dark.png) |

The values update as you type. A missing or invalid number removes
the old curve and its predictions. Enter positive finite numbers in mm,
with the far gap greater than the near gap. Both planes must clear
every surface and transmitted exit. If the sweep is too narrow to
label the 128 steps reliably, widen it. The axis and hover readings
use the same precision, including across a decimal rounding boundary.

### Check the sweep numerically

A signed-angle calculation traces the two spheres at
`5 sqrt((i + 0.5) / 128)` mm for rings 0 through 127. Revolve the signed
height through 16 azimuths. At each gap, project every surviving ray,
recompute the two-dimensional centroid and average the squared distances
from it. Take the square root and convert mm to µm. The results below
are RMS **radii**. Reducing the front clear semi-diameter to 4 mm leaves
82 complete rings. Reducing it to 0.3 mm blocks the first ring at
0.3125 mm and every subsequent ring. There is then no curve.

| Front clear semi-diameter | Hits | 48.5 mm | 48.8 mm | 49.1 mm | 49.2 mm |
| --- | ---: | ---: | ---: | ---: | ---: |
| 10 mm | 2,048 | 15.790817089 | 17.946734319 | 35.806668093 | 42.418218856 |
| 4 mm | 1,312 | 18.928979259 | 6.725528837 | 17.221979253 | 22.490332037 |

[Curve tests](../prototypes/workbench/src/focus_curve.rs) compare each
endpoint with these targets, direct projection of the worker exits
and the CPU spot calculation within 10⁻⁸ µm. The separate moving-centroid
test below avoids relying on symmetry. Reproduce the interaction on
Linux with `python3 -B smoke-x11.py --sweep-only` from the built workbench.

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
