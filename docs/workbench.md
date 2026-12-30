# Desktop workbench

The [desktop alpha](../prototypes/workbench/README.md) can open the example or [build the singlet](build-singlet.md) from a new project. This document describes the target desktop experience for Linux and macOS, including work still to do. The first milestone should let a new user answer a question in one sitting. **Where should I put the detector to get the smallest spot, and how do I know the answer is credible?**

## First session

Open the **Examples** gallery and choose **Focus a singlet**. The example opens as an untitled copy. The lens, incident beam, detector and spot are already visible. A short prompt invites the user to move the detector. A single **Reset example** command restores the starting prescription after offering to save changes.

| Region | Purpose | Interaction |
| --- | --- | --- |
| Document bar | Project name, unsaved edits, undo, redo, calculation state | Open, save a copy, export current results or cancel a calculation |
| Prescription, left | Ordered interfaces and the spaces after them | Select a row to highlight the physical interface and vice versa |
| Layout, upper right | Meridional section in mm with equal axial and transverse scale | Pan, zoom, fit all, inspect a ray or move the detector |
| Spot, lower right | Detector intercepts, centroid, scale in µm and RMS radius | Lock scale, inspect a point, open a table of coordinates or compare to a pinned result |
| Status line | Model validity, display units, active numerical backend and accepted ray count | Open diagnostics grouped by surface and cause |

Start with resizable panes and a **Reset layout** action. At narrow widths switch between Prescription, Layout and Spot with persistent selection and an always-visible result summary. Preserve pane sizes in local preferences. Store optical inputs and analysis settings with the project.

## Editing a prescription

The starting example displays lengths in mm. Light travels to the right along +z. Positive radius places the centre of curvature to the right of the vertex. **Gap** measures the axial distance to the next vertex or detector, and **Medium** fills that gap.

| # | Surface | Radius (mm) | Gap (mm) | Medium | Clear semi-diameter (mm) |
| --- | --- | ---: | ---: | --- | ---: |
| 1 | Sphere | +50 | 5 | Constant index 1.5 | 10 |
| 2 | Sphere | −50 | 49.153 | Air, index 1 | 10 |
| 3 | Detector | Plane | — | — | Unbounded |

The object is at infinity on axis in air. The incident beam is 10 mm in **diameter**. The [Beam control](beam.md) changes the launch diameter independently of each clear semi-diameter. Initialize the detector at the full-precision paraxial back focal distance. Display rounding must never overwrite the stored value.

- Arrow keys navigate cells. Enter edits or commits, Tab commits and advances, Escape discards the draft. Entering `0.005 m` in the first gap displays `5 mm`. Provide an explicit Plane choice. Reject zero radius with a link to that choice.
- A pasted rectangle either validates and applies in one undo step or stays in a preview with row-specific errors. Undo within an active text editor edits the draft first.
- The detector handle, focus slider and final gap field control the same parameter. Label its reference vertex. Show absolute gap and signed change from the pinned baseline. One drag produces one undo entry. An editable number and step buttons offer precise alternatives.
- Save to a temporary sibling, validate the write and replace the project atomically where supported. For an interrupted session offer a separate recovery copy with timestamp. A failed save leaves the unsaved indicator visible and the previous file intact.

## Reading a result

Show effective focal length and paraxial back focal length separately from the adjustable detector gap. Label the geometric spot metric **RMS radius about centroid**. Keep x and y scales equal, mark the origin and provide a scale bar. A focus sweep locks the scale across frames. [Wheel zoom](linked-views.md#u140--zoom-a-locked-comparison) centres on the pointer in the layout and on the origin in the spot. It magnifies both spot layers together. [Keyboard zoom](screen-reader.md#u141--read-the-spot-scale-while-zooming) exposes the physical range and off-screen counts. Indicate any points outside the viewport and offer **Fit both** for a pinned comparison.

Under the [compute proposal](compute.md), label accelerated previews **GPU preview**, give a visible reason for any fallback and offer **Recompute on CPU**. Require a completed CPU reference run for scientific exports.

Give each analysis a details panel with the field, wavelength, sampling rule, ray weights, rejected counts by reason, precision and model revision. Distinguish a sparse layout ray selection from the full analysis sample. A missed ray ends at its last valid point. A clipped ray ends at the aperture. With zero surviving rays, show **No rays reached the detector**, suppress the metric and link to the first failure.

| Event | Visible response | Result handling |
| --- | --- | --- |
| Invalid draft | Highlight the cell and explain the repair | Preserve the last valid model and label its plots. Block export of the draft |
| Continuous edit | Mark provisional plots **Preview** | Coalesce changes and cancel superseded work. Run the requested full sample on commit |
| Background solve | Show progress where measurable, elapsed time and Cancel | Bind each job to an immutable model revision, analysis settings and request ID. Discard late responses |
| Failure or cancellation | Keep editing available and offer Retry | Label the last completed result as previous. Disable current-result export until a matching run finishes |
| Completed run | Update plots, summary and diagnostics together | Export coordinates, units, analysis settings and model identity together |

## Acceptance walkthroughs

These scenarios are planned tests. Use the same numerical fixtures in the desktop and headless paths.

1. **Focus the singlet.** Pin the starting result. With uniform area weighting across the circular pupil, expect approximately 39 µm RMS at the paraxial gap of 49.153 mm. Move the detector to 48.625 mm. Expect approximately 13 µm with unchanged throughput. These are rounded visual checks for a sufficiently dense sample. Check the full-precision outputs against [optical reference values](optics.md) using the tolerance for the chosen sampling rule. Undo, redo, save and reopen. Verify that the value and units survive each operation.
2. **Recover from an error.** Enter a front radius of +8 mm with a 10 mm clear semi-diameter and try to commit. Verify that the original lens remains visible, the bad cell is identified and Escape restores the value. Reduce the first semi-diameter to 4 mm. Confirm a clipping warning and approximately 64% geometric transmission for the uniform beam. Undo restores the full count.
3. **Interrupt a calculation.** Start a dense trace, change the detector twice, then deliver the oldest job last in a test double. Only the latest requested result may become current. Cancel a subsequent run and confirm that the document remains editable.
4. **Compare an achromat** once dispersion and multiple fields are supported. Load an original two-glass example. Inspect the red, reference and blue focus offsets from one shared detector plane. Plot all three spots on the same scale with distinct symbols and labels. Switch fields, inspect the glass sources and export a reproducible table. Require an explicit action to refocus each wavelength independently.
5. **Evaluate an optimization.** Run the [design study](design-tools.md) with locked glasses and bounded radii and thicknesses. Interrupt the command during calculation and check the original. Run it to completion and inspect the field tradeoffs, ray counts, active bounds and rejected steps in the offline report. **Apply candidate** changes the download selection. **Undo candidate** restores the original selection. Open either saved 1.1 copy in the workbench. The optimizer runs outside the native editor.

## Desktop platform checks

The owner approved Rust with egui/eframe for the workbench at
[M2 acceptance](../ROADMAP.md#desktop-alpha-acceptance). Retain these
checks for changes to the grid, plots and worker. Physical Linux
testing is a [deferred hardware check](https://github.com/david-hoffman/meridian-optics/issues/414).

- Use [platform command modifiers](https://docs.rs/egui/latest/egui/struct.Modifiers.html) for save, undo and redo. Verify copy and paste, keyboard-only operation, visible focus after scrolling, native file dialogs and input methods.
- Use [worker-triggered repaint](https://docs.rs/egui/latest/egui/struct.Context.html#method.request_repaint) as results arrive. Measure interaction latency during a large trace and check idle CPU usage with an unchanged document.
- Test light and dark themes, high display scaling and mixed-density monitors. Use tabular digits and check minus signs, ±, µm and degree glyphs. Give each chart an equivalent data table. Check row and column labels, focus order and errors. [VoiceOver and Orca listening](screen-reader.md) is deferred under U23.
- For a public workflow reference, the [Ray Optics triplet example](https://ray-optics.readthedocs.io/en/latest/examples/SasianTriplet/SasianTriplet.html) illustrates explicit pupil and field definitions, wavelength weights and shared plot scales. Use independently authored fixtures and interface assets.
