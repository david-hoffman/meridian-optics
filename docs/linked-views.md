# U13 · Linked optical views

A point on the spot diagram and a row in the failure table both identify
a launch sample. Use the sample ID to follow that ray through the layout.
For example, set the front clear semi-diameter of the supplied
[singlet](../examples/singlet.json) to 4 mm. The 128 × 16 equal-area sample
has 1,312 transmitted and 736 clipped rays. Sample 1,312 is the first loss.
Its path ends on the front sphere just outside the clear radius. At that
azimuth the ray is displaced in x alone, so its projected height is zero.

## Reading the geometry

The [view model](../prototypes/workbench/src/optics.rs) uses double
precision through projection into screen coordinates.

- In the layout, +z points right and +y points up, both in millimetres.
  Each face includes its vertex and both rims. Spherical outlines use the
  signed sag from the CPU model. Adjacent samples span at most π/256
  radians at the centre of curvature. A segment spanning θ approximates
  the arc with a maximum deviation of |R| (1 − cos(θ/2)).
- Each ray shows the y and z coordinates of its actual 3D interactions.
  A skew ray may appear inside the meridional outline because x is hidden.
  Clipping and total internal reflection keep the computed surface hit.
  A miss ends at the preceding hit or at launch. Only transmitted paths
  extend to the detector, whose z is the last vertex plus the final gap.
- The spot diagram uses absolute detector x and y in micrometres, with the
  optical axis at the origin. Its centroid comes from the weighted
  [spot calculation](spot.md). A fully blocked beam has no centroid. A
  zero-extent spot gets a default ±1 µm plotting range.
- Both axes use the smaller of viewport width divided by horizontal span
  and viewport height divided by vertical span. To pick a point or segment,
  use `Transform::unproject` and divide the screen tolerance by
  `px_per_unit`. The closest item wins, with ties in original order.

## Updating a view

For an on-axis job, request `layout_ids(&design)` when submitting to the
[worker](worker.md). This retains up to seven pairs of real pupil samples
near ±y. Keep the design and frame from the same accepted completion
together. Revision equality alone cannot distinguish two previews.
The worker callback runs `Views::prepare(&design, frame.as_ref(), check)`
before publishing the display. It uses the detector intercepts to build
ordered lists of surviving and failed samples and the [dense plot
overview](dense-plots.md). Conversion takes time and memory linear in
sample count. The synchronous `&Run` adapter projects through the same
detector routine.

Use `ray_path(&done.design, &frame, id)` for either list. If the job
omitted that path, the view traces just that sample and checks its terminal
outcome against the stored result before showing it.

The numerical checks exercise both signs of curvature, clips, misses,
total internal reflection, a blocked beam, nonconsecutive IDs, stale input,
wide and tall viewports and a focus edit using cached exits. From the
repository root run

```sh
cargo test --locked --manifest-path prototypes/workbench/Cargo.toml optics::
```
