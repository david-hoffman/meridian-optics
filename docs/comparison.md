# Compare color correction at four detector positions

Download [Comparison.html](../Comparison.html) and open the saved file in a
browser with JavaScript enabled. The page contains eight CPU traces and
runs offline. **Saved gap** starts both 100 mm designs at z = 103.39 mm.
The other choices apply the same focus criterion to each lens separately.
Selecting a field or wavelength leaves the detector in place.

![Both three-color spots at 0° after fitting for all fields](screenshots/comparison-focus.png)

For a fresh CPU trace in the desktop application, open the
[imaging study](imaging-study.md). The native study fits each design
separately. This offline comparison can lock both views to one scale.

## Try four comparisons

Use Tab to move between controls and the arrow keys to change a selection.
Enter opens **Inspect the plotted samples**, where **Previous** and **Next**
page through numerical coordinates for the two designs side by side.

1. Start at **0°**, **All lines**, **Spot**. The [crown singlet](../examples/crown.json)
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
4. Choose **Spot**, **All lines** and **±65 µm**. At **+6°** switch
   **Detector position** from **Saved gap** to **All-field RMS**. The
   radii fall to 45.30 and 43.55 µm. Return to **0°**. The achromat now
   gives 16.17 µm, well above its original 1.03 µm. Compare **On-axis RMS**
   for the smallest three-color radius at the center, then **Paraxial d
   line** for the first-order green focus. [One detector for the whole
   image](common-focus.md) gives each gap, weight and minimization rule.

**Weighted RMS** above each plot always covers all four fields and three
lines. The larger number beside each spot describes just the selected
field and spectrum. **Rear gap** starts at that design's last vertex.

## Read the diagrams

Spot axes use equal micrometre scales. The origin is each lens's three-line
centroid at the selected field. Keeping this origin when isolating one color
preserves its lateral displacement. The dashed circle is centered on the
selected spectrum's centroid and has its RMS radius. **Fit both** covers
all lines of both designs for the chosen field and diagram. A manually
selected range persists across fields and detector choices. Fan plots share a vertical range
in micrometres and a horizontal stop coordinate in millimetres.

The F circles, d diamonds and C triangles represent 486.1327, 587.5618
and 656.2725 nm, with respective weights 1, 2 and 1. At each setting all
12,288 weighted rays reach the sensor across both designs and four fields,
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
fresh temporary exports. The first command writes the page. The
second compares it against a fresh generation in memory.

```sh
python3 tools/comparison.py
python3 tools/comparison.py --check
```

To reuse two saved-plane `analyze` exports, pass their directories in
singlet then doublet order. Each must contain `prescription.json`,
`summary.json` and `rays.csv` from the matching example.

```sh
python3 tools/comparison.py out/crown out/achromat
python3 tools/comparison.py --check out/crown out/achromat
```

Those commands still run the Rust example for the other six bundles.
To check the page later with just Python, generate the six bundles once
in an empty directory and keep them alongside the saved pair.

```sh
mkdir out/planes
cargo run --locked -p meridian-project --example common_focus -- --export-planes out/planes
python3 tools/comparison.py --check --planes-from out/planes out/crown out/achromat
```

The builder checks detector gaps against an independent focus estimate,
matches prescriptions, sampling, ray IDs, weights and transmission,
reconstructs single-line and combined spot radii and centroids, and
checks signed fan departures against chief rays. It embeds spot offsets rounded to 0.000001 µm and takes
metrics directly from the Rust reports. The sample table shows five decimal
places in µm. Keep the CLI exports for full precision. The check requires
the same template and allows numerical differences of 0.00000101 µm
or 10⁻⁹ percentage points for distortion.

The [independent test](../tools/test_comparison_planes.py) compares all
49,152 spot positions and 2,016 fan departures against a signed-angle
trace. It checks the rounded page and rejects mixed bundles. Run it with
`python3 -m unittest discover -s tools -p test_comparison_planes.py`.

For a browser regression check, disable networking and repeat the four
comparisons at desktop and phone widths. Check all four fields, four
spectral settings and two diagrams against the matching summary values.
Verify that the spot charts remain square with a common scale, each fan
starts at the reported first departure, and zoom preserves sample paging
access to points outside the view.
