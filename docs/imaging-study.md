# Inspect color correction in the workbench

Open **File → Imaging study** in the [native workbench](../prototypes/workbench/README.md)
or press **Ctrl + Shift + I**. On macOS use Command in place of Ctrl and
Option in place of Alt. Finish any active cell edit first. A committed but
unsaved lens can stay open while you inspect another design.

## Compare the two examples

1. Start with **Crown**, **0°**, **All**. The detector receives 1,536
   area rays. The geometric RMS radius for this field is **20.856 µm**.
   The larger 35.1026 µm value on the left combines all four fields.
2. Click **Achromat**. With the same field and spectrum, the RMS radius
   falls to **1.026 µm**. The scale changes from ±80 to ±3 µm. Both
   detectors are at z = 103.39 mm. The shorter detector gap reflects
   the different rear vertex of the doublet.
3. Press **Ctrl + Right** twice for **+6°**. Read the geometric RMS radius
   of **58.092 µm**. Switch to Crown at the same field. Its spot radius
   is about **61.42 µm**. Compare both energy radii. The doublet fits
   80% of the geometric flux in a smaller circle but needs a larger
   circle to enclose the first 50%.
4. Select **Achromat** and press **Ctrl + Down** for the F line.
   The 512 F samples have a radius of **56.981 µm**. Cycle the spectrum
   with **Ctrl + Up/Down**. Use **Ctrl + Left/Right** to move through
   fields. In a small window scroll down to see the whole diagram.
5. Press **Escape** or use **Back to lens**. The original project,
   save destination and undo history are still active.

![The crown singlet at zero field with all three wavelengths](screenshots/study-crown.png)

![The achromat on axis with a tighter scale in a compact window](screenshots/study-compact.png)

## Read the plot

Each field uses equal horizontal and vertical scales. With a resolved
combined image, switching wavelengths keeps the field's combined
centroid at the origin and holds the scale fixed. The dashed circle
follows the selected spectrum's own centroid and RMS radius. If only
an individual line can be resolved, the caption identifies its local
origin. Read the limits again after changing designs or fields.
Use the [offline comparison](comparison.md) to see both designs on the
same scale and inspect ray fans and numerical coordinates.

* **F, d and C** are the 486.1327, 587.5618 and 656.2725 nm reference
  lines, with weights 1, 2 and 1 in the examples. Colors and shapes are
  categorical. The plotted mark size carries no flux information.
  Other wavelengths and ambiguous names get one-based line numbers.
  Hover for the underlying SI value. Field indices follow file order.
* **Sampling** uses 32 equal-area rings and 16 azimuths at the stop in
  these projects. Chief rays and fan probes are separate. The workbench
  shows up to 4,096 area hits. A deterministic sample spans the launch
  order within each line. Combined plots reserve a hit for each nonempty
  line and distribute remaining marks by hit count, rounding down.
  All hits and RMS circles determine the range. All samples enter the
  calculation, including the weights of lost rays in the flux budget.
* **EE50 and EE80** are weighted radii about the selected centroid.
  The overall RMS combines each field's squared radius using field
  weights and the fraction transmitted at that field. It excludes
  displacement between the field centroids.
* **Detector, tangential and sagittal gaps** are measured from the rear
  vertex. The latter two are directional minima. Inspecting a line
  leaves the detector fixed. **Axial color** subtracts the longest
  wavelength's paraxial back focal length from the shortest one's.
  **Centroid distortion** uses the rectilinear reference height. On axis
  the percentage is undefined. A dash means unavailable.
* **Unresolved samples** suppress the affected measurement. A resolved
  field with no transmitted area rays has a distinct message. Inspect
  the status counts and other lines before interpreting either condition.
  The model omits diffraction, reflections and absorption. See the
  [metric definitions](imaging.md) and [independent checks](achromat.md).

## Inspect another project

Choose **Open** or **By path** within the study. The shortcuts are
**Ctrl + O** and **Ctrl + Alt + O**. Try [crown.json](../examples/crown.json)
or [achromat.json](../examples/achromat.json). An external
[version 1.1](project-versions.md) project starts at its first field
with all lines selected. Only the two bundled examples carry a shared
selection. Closing and reopening the study returns to the on-axis
crown example.

The study is read-only. It never takes over the editable lens's file
handle, checkpoint or Save command. A failed load clears the old
diagram. Use **Retry** after repairing a file or choose another project.
**Cancel** invalidates pending work. An operating-system file read
already in progress can delay the next load. Closing the window still
checks the original lens for unsaved changes. Use the [CLI](prescriptions.md)
for reproducible exports. Editing spectral projects, restoring view
settings and native paired reports remain open.
