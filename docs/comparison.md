# Compare color correction at a fixed detector

Download [Comparison.html](../Comparison.html) and open the saved file in a
browser with JavaScript enabled. The page contains both CPU ray bundles and
runs offline. All controls change the view of the saved measurements. The
detector stays at z = 103.39 mm for both 100 mm designs.

For a fresh CPU trace in the desktop application, open the
[imaging study](imaging-study.md). The native study fits each design
separately. This offline comparison can lock both views to one scale.

## Try three comparisons

Use Tab to move between controls and the arrow keys to change a selection.
Enter opens **Inspect the plotted samples**, where **Previous** and **Next**
page through numerical coordinates for the two designs side by side.

1. Start at **0°**, **All**, **Spot**. The [crown singlet](../examples/crown.json)
   gives a geometric RMS radius of 20.86 µm. The [cemented achromat](../examples/achromat.json)
   gives 1.03 µm. Set **Shared scale** to **±3 µm** to inspect its center.
   The count of singlet rays outside the window changes, while all rays still
   contribute to the displayed statistics.
2. Return to **Fit both**. Compare **−3°** and **+3°**, then select **+6°**.
   The RMS radii at +6° are much closer, 61.42 and 58.09 µm respectively.
   The doublet needs a smaller radius to enclose 80% of the geometric flux
   and a larger one to enclose 50%. These thresholds depend on pupil sampling.
3. Switch to **Ray fan** and isolate **F**, **d** and **C** in turn. Each
   curve joins 21 samples at stop x = 0, with stop y from −5 to +5 mm. Its
   height is the signed detector y departure from that wavelength's chief
   ray. Spot statistics always use the separate area samples.

## Read the diagrams

Spot axes use equal micrometre scales. The origin is each lens's three-line
centroid at the selected field. Keeping this origin when isolating one color
preserves its lateral displacement. The dashed circle is centered on the
selected spectrum's centroid and has its RMS radius. **Fit both** covers
all lines of both designs for the chosen field and diagram. A manually
selected range persists across fields. Fan plots share a vertical range
in micrometres and a horizontal stop coordinate in millimetres.

The F circles, d diamonds and C triangles represent 486.1327, 587.5618
and 656.2725 nm, with respective weights 1, 2 and 1. All 12,288 weighted
rays reach the sensor across both designs, four fields and three lines,
using 32 equal-area annuli and 16 azimuths per line. The field RMS is the
square root of the mean squared three-line radii with field weights 1, 2,
1 and 1 in angle order. [Imaging metrics](imaging.md) defines the radii,
centroid distortion and tangential and sagittal best gaps.

The F minus C paraxial back focal length difference nearly vanishes in
the nominal doublet. The small remaining value reflects prescription
rounding. The d focus still differs. Geometric samples omit diffraction,
reflection and absorption. For scale, the first Airy minimum for a circular
f/10 pupil at d is near 7.17 µm. See the [independent calculation](achromat.md)
for the geometry, convergence and limits of this comparison.

## Rebuild and verify

From the repository root, use Python 3 and the Rust workspace to generate
fresh temporary CLI exports. The first command writes the page. The
second compares it against a fresh generation in memory.

```sh
python3 tools/comparison.py
python3 tools/comparison.py --check
```

To reuse two complete `analyze` exports, pass their directories in
singlet then doublet order. Each must contain `prescription.json`,
`summary.json` and `rays.csv` from the matching example.

```sh
python3 tools/comparison.py out/crown out/achromat
python3 tools/comparison.py --check out/crown out/achromat
```

The builder checks the prescriptions, expected sampling and transmission,
ray IDs and weights, single-line RMS radii and agreement of signed fans
between exports. It embeds spot offsets rounded to 0.000001 µm and takes
metrics directly from the Rust reports. The sample table shows five decimal
places in µm. Keep the CLI exports for full precision. The check requires
the same template and allows numerical differences of 0.00000101 µm
or 10⁻⁹ percentage points for distortion.

For a browser regression check, disable networking and repeat the three
comparisons at desktop and phone widths. Check all four fields, four
spectral settings and two diagrams against the matching summary values.
Verify that the spot charts remain square with a common scale, each fan
starts at the reported first departure, and zoom preserves sample paging
access to points outside the view.
