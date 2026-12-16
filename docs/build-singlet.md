# Build a singlet from a new project

This walkthrough uses the [native workbench](../prototypes/workbench/README.md).
You will build the [reference singlet](../examples/singlet.json), compare
two detector positions and reopen your own saved design.

## Start with one plane

Choose **File → New** or press Command/Control + N. If you have work to
keep, choose **Keep editing**, save it, then start the new project.
The [starting prescription](../examples/blank.json) has one plane in air,
a 10 mm diameter parallel beam and a detector 5 mm behind the plane.
The plane also serves as the stop. The rays stay parallel, so the
**Afocal** readout and a disabled **Best RMS** button are expected.

![A single plane in air. The parallel rays produce the same spot size at every gap.](screenshots/blank-plane.png)

## Make the lens

Click **+ Insert** with the first row selected. The new plane inherits
the medium and clear radius. Insert it while the medium is still air.
For each entry below, click the cell and press Enter. Replace the selected
text and press Enter again.

| Row | Column | Enter | Effect |
| --- | --- | ---: | --- |
| 1 | Radius | `50` | Places the first center of curvature to the right |
| 1 | Medium | `1.5` | Fills the 5 mm space after the front surface with glass |
| 2 | Radius | `-50` | Places the rear center of curvature to the left |
| 2 | Gap | `49.152542372881356` | Sets the detector at the example's paraxial focus |

Keep both clear semi-diameters at 10 mm and the second medium as air.
Use the full gap given above. The BFL label displays a rounded value.
With row 2 selected, the line below the grid shows the exact entry.
**From open** compares the gap with the starting 5 mm. Adding a surface
also changes the vertex from which the gap is measured.

![The constructed singlet transmits 2,048 rays and shows 39.263 µm geometric RMS radius.](screenshots/built-singlet.png)

To make all four edits in one transaction, start with the two planes
in air. Select the first **Radius** cell and paste the following
tab-separated rows. Inspect the preview and click **Apply**.
Undo returns to two planes. Redo reapplies the lens.

```text
50	5	1.5	10
-50	49.152542372881356	Air	10
```

## Compare and reopen

1. Check **2,048 / 2,048 rays** and **39.263 µm** RMS radius. Save to a new
   JSON file with **File → Save as**. Pin the result and lock the plot scale.
2. Click **Best RMS**. The detector moves toward the lens to 48.625408 mm.
   The RMS radius falls to **13.108 µm**. The ray count stays the same.
3. Undo. Start another new project and open the saved file. Check the
   original gap and **39.263 µm** again. The new surface IDs remain
   `s1` and `s2`. The built-in example uses `front` and `rear`.

## Check the numbers

For the starting plane, the mean squared radius of a uniformly filled
disk is R²/2. The equal-area midpoint rule integrates this quantity
exactly in real arithmetic. With R = 5 mm the RMS radius is
3,535.533906 µm. For the singlet, the [air-to-air matrix](first-order.md)
has A = D = 29/30, B = 1/300 m and C = −59/3 m⁻¹. The effective focal
length is 3000/59 mm. The back focal length is 2900/59 mm. The
[independent meridional calculation](validation.md) uses the same
128 equal-area rings at the 587.5618 nm reference line.

On Debian 13, a saved construction yielded a byte-identical ray table
to the example. All 4,096 surface interactions matched after mapping
the two IDs. The focal lengths, current and minimum RMS radii and
best gap agreed with the signed-angle calculation within 10⁻¹² m.

Run the Linux workflow from `prototypes/workbench` after a release build.

```sh
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --blank-only --binary target/release/meridian-workbench
```

The test checks individual edits, clipboard precision, the saved model,
focus, undo and reopening. The [macOS probe](../prototypes/workbench/macos/README.md)
uses an in-app paste and checks the same prescription. The [hosted
macOS run](https://github.com/david-hoffman/meridian-optics/actions/runs/49737563453)
confirmed 39.262813488 µm at construction and after reopening. Neither exercise
establishes physical Mac keyboard or screen-reader support.
