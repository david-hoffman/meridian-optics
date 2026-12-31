# Architecture decisions

## Current implementation

* **meridian-core** owns validated immutable SI geometry, [CPU batches](batch.md), [first-order analysis](first-order.md), [spot fitting](spot.md), [stop aiming](field.md), [imaging metrics](imaging.md), [asphere batches](conics.md#w01--trace-an-aspheric-lens) and [scalar diffraction](sampled-diffraction.md). It has no file, UI or graphics dependencies. The original `trace` wrapper retains its fixed launch plane. New requests supply launch coordinates, positive-z directions, IDs and optional path selection.
* **meridian-project** owns the [versioned prescription](prescriptions.md), typed drafts, compilation, revision identity, CPU jobs, validation errors and diagnostic bundles. The [Unix storage layer](storage.md) publishes validated local projects, backups and recovery copies. A compiled design retains its source, a validated canonical serialization and immutable SI tables. Version 1.1 adds spectral jobs with [pinned glass records](glass.md) and fixed-detector fields. The on-axis exporter streams paths in batches of at most 65,536 interactions and keeps the terminal bundle in launch order for deterministic reduction. Each analysis uses one CPU backend. The command line and native desktop jobs share these interfaces.
* **meridian-project::studio** owns the [Studio 1 working copy](studio.md#files-and-calculations), local coordinate frames, folded paths, field diffraction and films. Its public units are mm, degrees and nm. A checked conversion to an immutable 1.1 design reuses the CPU optimizer and tolerance jobs for centered prescriptions. Studio never writes a lossy conversion over a classic project. Native panels use revision checks or immutable request keys to discard late results.
* **meridian-cli** runs file validation, analysis and export. The [image quality report](image-quality.md) pairs two immutable project calculations at the saved and trial detector. Each contains its own pupil, image axes and full prescription. The original demo still uses its compact radial quadrature to drive the offline viewer. Its first-order calculation uses the same library as the file workflow.
* **tools/board.py** validates the tracker and embeds the rounded radial snapshot. Interactive focus projection is independent of file-based job execution. The separate [comparison](comparison.md) embeds two actual CLI exports, with ray IDs and metrics checked before rendering.

## Planned dependency direction

```text
desktop       CLI ← optional Python client
    └──────────┤
        application jobs   ← project files and material records
               │
     analyses and sampling
               │
    immutable model + trace request
          ┌────┴────┐
     CPU reference  optional device backend
```

These are responsibilities. Create a separate crate where it actually isolates a dependency or establishes a tested interface.

### D01–D02 · Data and ownership

The source is a human-readable JSON prescription with a schema major and minor, explicit length and wavelength units, a named coordinate convention, source, ordered surfaces with stable IDs, gap and material after each interface, stop reference, detector and analysis settings. Use a tagged plane or sphere instead of sentinel radii. A positive final gap measures rear vertex to detector. Reject non-finite numbers, duplicate IDs, dangling stops and unknown physics. Preserve the original file on migration failure. Round-trip examples must retain statistical weights and full numerical precision.

Serde and serde_json with float round-trip support retain binary64 values. Quantities in the file are distinct from display preferences. Resolve unit conversions and geometry once into validated immutable tables. Cache by model revision plus field, wavelength and sample specification. For later catalogs, retain hashes and provenance and report unavailable records explicitly. Store derived caches outside the portable source document.

### D03–D06 · Analysis and jobs

Compile each prescription once per relevant change. A request contains immutable tables, inputs with stable sample IDs, a requested output mode and a cancellation token. Return ordered status, position and direction arrays, optional selected paths and per-job metadata. Choose an implementation once per batch. Keep file parsing, logging and dynamic dispatch out of the surface loop. See [compute](compute.md) for memory layout and GPU gates.

For focus-only edits reuse the exit bundle. For a curvature edit invalidate the affected geometry and analyses. Model changes can race with computation. Apply a result only when its model revision, analysis settings and request ID match the latest valid request. Bound job queues and memory. Never substitute zeros for invalid rays. Every reported spot metric must include the sampling rule, weighting, centering convention and rejection counts.

### U01–U05 · Desktop

**Decision · 29 December 2026.** The owner approved Rust with
[egui/eframe](https://github.com/emilk/egui) for continued development.
The [source alpha](../ROADMAP.md#desktop-alpha-acceptance) demonstrated
keyboard editing in a virtualized grid, linked plots and file recovery
on a physical Mac and automated Linux desktops. A single Rust model
serves both the editor and solver. Keep the platform checks in
[the workbench plan](workbench.md#desktop-platform-checks), including
input methods, scaling and accessibility.

Dedicated workers handle file access and optical calculations. The
[optical worker](worker.md) prepares detector hits, the dense overview,
layout paths and [through-focus fit](focus-curve.md) before delivering
the completed revision. Viewport projection, interaction and painting
run on the UI thread.

The UI holds input focus and selections. The [project editor](editing.md) owns drafts and reversible commands. The [optical workers](worker.md) use separate instances of the same queue. Each worker accepts only its latest immutable request. Only the on-axis worker reuses exit states. The imaging worker recalculates all configured fields, wavelengths and weighted statistics. The read-only [study](imaging-study.md) keeps its own file loader, active request and prepared spot layers. It leaves the editor’s file, draft, recovery and undo state with the editable design. A renderer can use hardware graphics while simulation remains on CPU. Target x86-64 Linux and Apple silicon macOS for initial installers. Validate Linux Wayland and X11, macOS Retina scaling and real file dialogs. Set minimum OS versions from dependency and installer tests. Intel Mac and ARM Linux coverage will depend on available test hardware.

### G01–G03 · Compute

Use the CPU reference to establish correctness first. Profile CPU chunks and SIMD before writing a shader. Candidate device stack is wgpu with WGSL on Vulkan and Metal. Portable shader double precision is unavailable. Keep scientific results on CPU and qualify reduced-precision geometric previews per workload. No device handles, upload structs or vendor-specific APIs belong in project files.

### Extension boundaries

An optimizer evaluates the same analyses as the user sees. It creates candidate revisions and a history without mutating the source design. Tolerancing runs the same evaluator with recorded seeds. Give parallelism a shared thread and memory budget to avoid nested oversubscription. The optional [Python client](python.md) submits one explicit SI batch per CLI process. This keeps the wheel independent of the Python ABI and uses the locked CPU tracer without introducing a second optical implementation. Later non-sequential transport needs scene traversal and an energy budget distinct from a fixed interface list. Share units, materials and geometry where validated.
