# U137 · Focus the lens I am editing

## Designer decisions

The [product owner completed U111](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-8166846323)
on 28 December 2026. The three decisions below guide implementation.
The screens show the Mac build used for review. The checks describe
what to verify when each change lands.

1. **Focus and analysis · U02, U04 and later I04.** Place Quick Focus
   beside the detector controls. Keep the [prescription](screenshots/mac-m2-edited.png)
   visible while inspecting the current lens. The [ray fan](screenshots/mac-m2-ray-fan.png)
   currently replaces the editor. Verify that analysis windows can dock,
   resize and detach, and that editing a radius updates the live fan.
2. **Cancelled trace · U04.** Dim previous results and label them
   prominently as outdated. In the [cancelled insert](screenshots/mac-m2-cancelled.png),
   39.263 µm belongs to revision 3 while the lens is at revision 4.
   Check both the plot and the status bar. Retry should restore normal
   contrast and remove the warning only when the current result arrives.
3. **Recovered paste · U02 and U03.** Show original and proposed values
   side by side before applying. In the [recovered draft](screenshots/mac-m2-recovered.png),
   compare −50 mm with −8.125 mm and 48.625408 mm with the incomplete
   entry `42.8e+ µm`. Preserve the draft text and both original values
   until the pair is valid and applied. Verify that Save As leaves the
   original file unchanged.

## One task, four workflows

Start with [the singlet](../examples/singlet.json), a 10 mm collimated
beam on axis at 587.5618 nm. Change the rear radius from −50 to −51 mm.
Move only the detector to minimize geometric RMS spot radius about the
centroid. Compare spots on one scale, inspect a transverse ray fan, sweep
focus and return to the rear radius. Then consider what would change with
multiple fields, a finite source or a telecentric requirement.

Four reviewers independently followed this task in vendor documentation.
The sources illustrate different lenses. Only Meridian's calculation was
run. Gaps below identify what the cited material could establish.

### OSLO

[Surface Data and AutoDraw][landscape] link a row to the drawing. Edit
the radius there, set [field coordinates][fields] and [wavelengths][lines],
then compare spots as curvature changes. [Autofocus][oslo-focus] makes
a local correction from the starting position. The vendor distinguishes
spot size and optical path difference and warns about sampling control.
[Standard Analysis][oslo-plots] covers plot scale, zoom, refresh and
through-focus MTF. The [optimization tutorial][oslo-lock] locks ray
intercept reports against updates, yet their scales differ by **2.5×**
(pp. 7, 13–14). Keep the surface sheet available while comparing them.
I could not establish the default field weights for autofocus.

### CODE V

The [Lens Data Manager][codev] shows object distance, surface radius
and thickness alongside System Data for the pupil, fields and weighted
wavelengths. Figure 1 shows the editor, layout, analysis windows and
navigation list together. The [thermal design example][thermal] compares
tangential and sagittal fans by field on the same ±0.02 mm axes (Fig. 9).
It reports a composite focus shift for a thermal study. The sources leave
the single-lens focus command and weights, through-focus controls, wheel
zoom and update behavior unverified.

### Zemax OpticStudio

Set [fields][z-fields] and [wavelengths][z-lines], then edit the
[rear surface row][z-lens]. [Quick Focus][z-focus] changes the last
thickness. Its criterion, centroid or chief-ray reference and weighted
field and wavelength set determine the answer. A [paraxial thickness
solve][z-solve] is a separate operation. [Rays and Spots][z-spots]
groups spot diagrams and ray fans. [RMS vs. Focus][z-range] exposes both
focus limits and sampling. [Zoom][z-zoom] changes the view. [Locking
a window][z-lock] preserves its data while editing continues.
[Update mode][z-update] controls when results refresh.

### Quadoa Optical CAD

[System Setup][q-setup] separates sequence settings from plane-wave
and finite point sources with weighted fields and wavelengths.
[Select a surface in 3D][q-editor] to edit its radius or jump to its
row. Take care with the word *Focus*. The Lens 3D command changes
the first and last radii. [RMS spot optimization][q-opt] can vary image
position too. Neither establishes a detector-only shortcut.
[Analysis][q-plots] docks spots and transverse fans beside the editor
with per-plot choices. Hidden plots retain settings. Open plots normally
follow edits, but [global refresh][q-update] skips individually paused
plots. The [feature list][q-features] includes through-focus MTF.
Sweep limits and a common zoom lock were unverified.

## Proposed walkthrough

1. **Edit.** Keep the selected row, drafts and Undo history when switching
   views. Show the source, field and wavelength beside the lens name.
   Offer **Quick Focus → Minimum RMS radius** and **Paraxial**. Preview
   the gap change, then apply only that gap as one undoable edit. Disable
   an unavailable solution with a reason. The current editor uses one
   on-axis field and one line. A future weighted solve should list the
   contributing fields and lines even when the plot shows just one.
2. **Compare.** Pin the current result and keep its physical scale for the
   new spot. Label **Pin result** and **Lock scale** separately. Offer
   wheel and keyboard zoom in the layout and spot, a visible scale,
   counts outside the view and **Fit both**. Zooming a locked comparison
   moves both scales together. It must leave the numerical result alone.
3. **Analyze.** Open **Spot**, **Ray fan** or **Through focus** beside
   the same prescription. Show signed transverse error against normalized
   pupil coordinate. Give the [focus curve](focus-curve.md) editable near
   and far gaps in mm, with current and predicted positions marked.
   Label **Current**, **Computing**, **Cancelled** or **Previous** beside
   the value and identify its lens revision. A cancelled trace can leave
   the same rounded 39.263 µm as a reset lens.
4. **Return.** On a small screen, **Back to prescription** should restore
   the selected cell. Label the separate [sample study](imaging-study.md)
   **Compare crown and achromat**. Keep its field, wavelength, reference
   and detector independent of the edited lens.

For system setup, distinguish an object's distance from chief-ray
constraints. [OSLO][tele] and [OpticStudio][z-tele] describe object-space
telecentricity using an entrance pupil at infinity. Merely selecting
a collimated source does not impose it. Keep finite point sources,
telecentricity and editable field weights visible in the design review
as future editor work. Track row dragging, plane-radius shorthand and
working units separately from the plot layout.

The [native ray fan](imaging-study.md#i27--inspect-the-ray-fan-of-an-edited-lens)
now uses physical stop y in mm so each chart point can be checked against
the exported target. To compare with the normalized coordinate above,
divide by half the beam diameter. The present study opens a checked
copy and leaves the proposed editor layout open for review.

The [File menu](imaging-study.md#u143--choose-a-lens-and-return-to-its-prescription)
now distinguishes **Study this lens** from **Crown and achromat examples**.
The example opens the crown alone so you can choose whether to pin it.
**Back to editor** and Escape both restore the selected prescription cell.
The [detector sweep](focus-curve.md#u144--explore-a-range-without-changing-the-lens)
now supports editable near and far limits for a read-only inspection.
The original inline curve still moves the detector on click.

## Reference values for the review

Meridian's [file workflow](prescriptions.md) gives these results with
2,048 transmitted, equally weighted rays. Use a copy of the singlet,
change only the rear radius for row two and analyze its refocused copy
for row three. The last two spots are close. A changing plot scale
could easily hide the improvement.

| Rear radius (mm) | Detector gap (mm) | RMS radius (µm) |
| ---: | ---: | ---: |
| −50 | 49.152542 | 39.263 |
| −51 | 49.152542 | 13.004 |
| −51 | 49.114016 | 12.725 |

For the next comparison, check a cancelled edit and a reset separately.
Use the [recovery walkthrough](recovery.md) for the incomplete two-value
paste. Keep revised screens in [#254](https://github.com/david-hoffman/meridian-optics/issues/254).

[landscape]: https://lambdares.com/hubfs/Support/support/oslo/oslo_tutorials/OSLO_Tutorial_Landscape_Lens.pdf
[fields]: https://lambdares.com/support-posts/02-oslo-field-and-pupil-coordinates
[lines]: https://lambdares.com/support-posts/how-to-add-or-subtract-wavelengths-in-an-optical-system
[oslo-focus]: https://lambdares.com/support-posts/autofocus-not-consistent
[oslo-plots]: https://lambdares.com/support-posts/oslo-standard-analysis
[oslo-lock]: https://lambdares.com/hubfs/Support/support/oslo/oslo_tutorials/OSLO_Tutorial_Optimization_OSLO_Standard_or_Premium.pdf
[tele]: https://lambdares.com/support-posts/controlling-a-lens-system-to-be-telecentric
[codev]: https://www.keysight.com/content/dam/keysight/en/doc/ungate/brochures/CODE-V-Optical-Design-Software.pdf#page=2
[thermal]: https://www.keysight.com/us/en/assets/3126-1070/white-papers/Environmental-Modeling-and-Athermalization-in-CODE-V.pdf#page=9
[z-fields]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/Fields.html
[z-lines]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/Wavelengths.html
[z-lens]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/Lens_Data_Editor.html
[z-focus]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/Quick_Focus.html
[z-solve]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/Thickness_Solves.html
[z-spots]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/Rays_and_Spots.html
[z-range]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/RMS_vs_Focus.html
[z-zoom]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/Using_Pan_and_Zoom.html
[z-lock]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/Toolbar_Button_Functions.html
[z-update]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/Auto_Update_Mode.html
[z-tele]: https://ansyshelp.ansys.com/public/Views/Secured/Zemax/v251/en/OpticStudio_User_Guide/OpticStudio_Help/topics/Telecentric_Object_Space.html
[q-setup]: https://www.quadoa.com/infobase/ray_tracing_sequence_settings
[q-editor]: https://www.quadoa.com/infobase/3d_view_editor
[q-opt]: https://www.quadoa.com/infobase/spot_radius_optimization
[q-plots]: https://www.quadoa.com/infobase/analysis_plot_settings
[q-update]: https://www.quadoa.com/infobase/computing_gui_performance
[q-features]: https://www.quadoa.com/features#fl-analysis-plots-and-reports
