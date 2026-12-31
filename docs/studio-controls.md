# P04 · Design controls in the native studio

Start with the Cooke triplet. Select the d line and the 8° field.
Choose **Design tools**. The
controls use the same [numerical jobs](design-tools.md) as the command
line. They accept Studio prescriptions representable as uncoated,
centered 1.1 systems with a front stop. Off-axis fields need a planar
stop. Unrepresentable systems show a message and retain all their data.

## Fit the lens

Choose **Optimize**. Vary the radius of s2 within its default ±20%
bounds. Leave the other rows fixed, solve the final gap for RMS focus
and minimize the weighted all-field RMS radius. Click **Run optimization**.
Read the original, solved and proposed values before choosing **Apply
candidate** or **Discard**. Apply changes just the working prescription,
supports Undo and leaves the source file intact. Save a Studio copy
to keep the fitted lens.

With eight attempts and the default RMS operand, the all-field radius
falls from 20.051039 to 2.418458 µm. The s2 radius becomes 22.471720 mm
and the detector gap becomes 79.285786 mm. The automated replay compares
the restored Studio spot calculation with the 1.1 optimizer to within
10⁻⁸ µm. That absolute allowance covers two binary64 implementations
on the same 4,608 rays, well below the displayed precision.

Each variable's solver scale is one quarter of its allowed span. The
merit is the sum of weight × ((value − target) / scale)². The optional
field operand uses the selected field. Paraxial focus and effective focal
length use the selected wavelength. Axial color subtracts long-wavelength
paraxial back focus from short-wavelength back focus. A manual detector
can be fixed or selected as a gap variable. Each evaluation uses a
32 × 16 equal-area grid per field and line. Ray loss invalidates the
evaluation. A clipped trial cannot win by hiding poor rays.

## Estimate yield

On the applied lens choose **Tolerance** and **Run trials**. Compare
the same fabrication draws at the design gap and with bounded detector
refocus. Initially the model varies the first curved radius by ±0.05 mm,
glass thicknesses by ±0.02 mm and each glass index by ±0.0002 at all
lines. Adjust each half-width or disable that error. The final gap is
reserved for compensation. Slopes use centered differences at two step
sizes. A dash marks an unavailable estimate. The pass fraction includes
invalid trials in the denominator. The Wilson interval reflects sampling
uncertainty under the chosen uniform error model.

For the fitted triplet, 32 trials with seed 20261229 and a 5 µm limit
give 4 passes with the detector fixed and 11 with ±0.15 mm travel.
All 32 evaluations were valid. This small sample demonstrates the effect
of compensation. Increase the sample count for tighter yield intervals.

Run again with identical inputs to reproduce all offsets, readings and
yields. **Cancel** drops the result and signals the worker. Editing a plan
discards its old result. Lens, field or wavelength changes reset the
session. The Studio file stores the resulting prescription and selection.
Record custom settings separately or use the [CLI plans](design-tools.md)
for a persistent study with pickups and machine-readable reports.

From `prototypes/workbench` run
`cargo test --locked studio::controls:: -- --nocapture`.
