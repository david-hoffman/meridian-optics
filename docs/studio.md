# Design Studio · M7–M12

Open **File → Design studio** from the workbench, or use Control + Shift + D
(Command + Shift + D on macOS). Studio takes a working copy of a compatible
lens and leaves the original editor open. If the lens cannot be converted,
Studio explains why and opens a blank. To launch directly from source use

```sh
cargo run --release --locked --manifest-path prototypes/workbench/Cargo.toml -- --studio
```

## Build a Cooke triplet

Choose **Cooke triplet** for the completed design, or reproduce
[the saved example](../examples/studio/triplet.json) from **New**.
This original three-element example uses a 10 mm collimated beam, a plane
entrance stop, two positive crowns and one negative flint. The final gap
starts deliberately long. No commercial prescription is required.

1. Name the blank project **Cooke triplet**. Leave the beam at 10 mm.
   Expand **Paste a table of spherical surfaces**, paste the seven rows
   below and click **Replace rows**. The four columns are signed radius,
   gap and clear semi-diameter in mm, followed by the material after the
   surface. Radius zero denotes a plane. The last gap ends at the detector.

   ```text
   0 1 5 AIR
   22.394 4 8 N-BK7
   -217.812 10.463 8 AIR
   -31.175 2 8 N-F2
   20.858 15 8 AIR
   87.881 4 11 N-BK7
   -30.832 79 11 AIR
   ```

2. To edit one surface, click its row number. Drag a value, or click it
   and type a number. Choose a material in **Medium after** or search
   **Glass catalog**. Compare the d index, Abbe number and valid interval
   for the [101 glasses](glass.md). Select **N-BK7** for row 2.
3. In **Fields & lines** choose **0°, 4°, 8°** and **F / d / C**.
   The fields have equal weight. The incident line weights are 1, 2, 1.
   The lines are 486.1327, 587.5618 and 656.2725 nm. Use **Save as**
   and a new JSON path. Control/Command + S opens the typed path dialog.
4. In **Spots** choose 8° and the d line. Switch between single and
   multiple wavelengths. The plot keeps the all-line centroid as its
   origin so transverse color is visible. The white circle shows the
   all-line RMS radius. The selected line reports its own centroid-based
   RMS and hit count. **Apply focus** changes one shared detector gap.
   Compare the same field before and after. **Undo** restores the old gap.
5. Save the focused lens to a second path. Choose **New**, then open that
   file with Control/Command + O. Verify the 8° selection, d line,
   78.435893 mm gap and 2.615 µm weighted RMS. The application recomputes
   the result from the saved prescription.

## Compare design choices

RMS radii in µm use 32 equal-area annuli and 16 azimuths per line.
All 4,608 launches reach the detector. The three choices below let the
designer trade overall RMS against edge performance and axial color.

| Design | Final gap (mm) | 0° | 4° | 8° | Weighted | Axial color (µm) |
|---|---:|---:|---:|---:|---:|---:|
| Original | 79.000000 | 19.2494 | 19.8887 | 20.9769 | 20.0510 | 33.02 |
| Apply focus | 78.435893 | 2.1847 | 2.9139 | 2.6930 | 2.6151 | 33.02 |
| Fit row 2 and focus | 79.285786 | 1.9547 | 2.4950 | 2.7388 | 2.4185 | 46.50 |

* Inspect the [diffraction maps](field-quality.md) near focus. At 8° and
  the refocused gap, the d-line sampled Strehl is about 0.90 on a 128²
  pupil. Select **Weighted spectrum** to include transverse color.
* Run [Design tools](studio-controls.md) on the original. Compare all
  three columns before applying the fit. At a 5 µm limit the standard
  fabrication trial gives 4/32 passes with the detector fixed and 11/32
  with compensation. The sample is illustrative. Save the fitted
  prescription to keep it. Custom solver and trial plans are session
  settings. Use the CLI for persistent 1.1 studies.
* In **3D layout**, drag to rotate the prescription. Select **Side**
  or **Top** to inspect the path. The orthographic wireframe shows the
  surface apertures and the successful rays among 17 probes of the
  selected field and line. The detector outline is scaled for viewing.
  Open **Folded asphere** to inspect the [90° mirror fold](studio-geometry.md).
* In **Exchange** export a [ZMX file](zmx.md) and use **Import by path**
  to open it. Export **report .txt** for vertex positions, local radii,
  coating order, glass identities and nominal edge thickness at the
  common clear aperture. On the triplet, the rear crown measures
  4.000000 mm on axis and 1.279841 mm at 22 mm diameter. The sheet
  omits edge thickness across a coordinate break. Check mechanical
  clearances, tolerances, glass availability and tooling separately.
* On the fitted lens, try [Films & polarization](films.md) on surface 2.
  At 8°, with the d line and an unpolarized central ray, **+ Layer**
  adds a 1.38-index quarter-wave film. Direct detector power rises
  from 74.98% to 77.27%. The film analysis follows the selected ray.
  Geometric RMS and scalar field diffraction retain their own weighting.
  Expand **Gaussian propagation** to test a beam in the exit medium.

## Files and calculations

Studio 1 JSON stores mm, degrees and nm, the complete prescription, glass
source hashes, field and line weights, and the selected field and line.
It supports 1–64 surfaces, up to 16 fields and 16 lines. It does not store
cached results, view angles, temporary detector trials, optimizer settings
or polarization source settings. Use a fresh destination for each save.
The app validates and reads back a private staged file and refuses to
overwrite an existing path. Save explicitly before quitting. The classic
editor's crash journal covers its own lens only.

Importing 1.x makes a copy of physical values. It requires a front stop,
planar for off-axis fields. Sampling uses Studio's fixed rule. Source
IDs, sampling settings and prior analyses stay with the original. Export
1.1 for a supported centered, uncoated spherical or plane system.
Unsupported conversions fail explicitly. Use the Studio format to keep
aspheres, coordinate changes, mirrors and films together.

Spots use geometric energy. The field centroid includes all surviving
line weights. With centered detector coordinates x and centered slopes u,
moving the gap by h gives sum w |x + hu|². Each field has its own
centroid. Sum over rays, lines and fields using incident weight w,
then divide by total surviving weight for the combined mean square.
The minimum is at h = −Σw(x·u)/Σw|u|² for a resolved, forward solution.
Clipping retains the original weights of the surviving rays. A fully
lost field or unresolved numerical crossing stops the calculation.
A new prescription invalidates pending results. Cancel and Retry work
on the current revision.

## Verification

Run from the repository root with the [build prerequisites](../README.md#build-from-source).

```sh
cargo test --release --locked -p meridian-project --lib studio:: -- --nocapture
cargo test --locked --manifest-path prototypes/workbench/Cargo.toml studio::
cd prototypes/workbench
cargo build --locked
AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --studio-only
```

The last check needs the [Linux X11 test tools](../prototypes/workbench/README.md).
It starts from a blank, compares the saved file to the fixture, verifies
focus and diffraction, reopens both formats and checks a saved layer.
The application tests also exercise cancellation, stale results,
keyboard shortcuts, pointer controls, narrow windows and history.

The [M7–M12 review](https://github.com/david-hoffman/meridian-optics/issues/426)
records independent checks. The 1.1 tracer and Studio agree to within
3.3 × 10⁻¹⁷ m in the triplet detector coordinates. A 10⁻¹² m comparison
limit allows for different binary64 intersection formulas and unit
conversions while remaining one millionth of a micrometre. A second
control narrows the last face to 10 mm semi-diameter, causing exactly
seven losses. Independent quadratic and numerical intersection checks
across 19,968 launches, including a tilted asphere and a fold, agree
within 4.3 × 10⁻¹⁴ mm at the detector. Catalog dispersion, sampling
and fabrication uncertainty matter far more than these residuals.
