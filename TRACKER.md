# Work tracker

One row per independently verifiable outcome. Status is **Done**, **Active**, **Open**, **Blocked** or **Parked**. An open task is ready when all prerequisites are done. IDs are permanent. Prerequisites are comma-separated or a dash. The last column holds a check, evidence or blocking reason. Run `make preview` after changes. The [roadmap](ROADMAP.md) defines release gates.

| ID | Track | State | Requires | Deliverable | Acceptance or evidence |
| --- | --- | --- | --- | --- | --- |
| F01 | M0 | Done | - | Local project foundation | Main branch, MIT license, Rust workspace, checked task graph and two-OS CI definition. |
| F02 | M0 | Done | F01 | CPU reference trace | meridian-core tests cover the singlet, a plane and failed rays. See docs/optics.md for conventions. |
| F03 | M0 | Done | F02 | Interactive focus experiment | CLI and Meridian.html project the same sampled rays. Compare paraxial and minimum RMS results. |
| D01 | M1 | Open | F03 | Prescription v1 | Load and round-trip a JSON singlet with explicit units, stable IDs, stop, object and sensor. Reject unknown major versions and invalid geometry with row and field. |
| D02 | M1 | Open | D01 | Compile a design | Convert to immutable SI tables. Track surface IDs and revision, and trace the file to the same intercepts as the built-in fixture. |
| D03 | M1 | Open | D02 | Batch diagnostics | Define the batch backend contract and CPU parity fixtures. Handle arbitrary launch positions and directions. Export ordered paths, status counts, unit labels and sampling metadata to CSV plus JSON. |
| D04 | M1 | Open | D03 | First-order analysis | Compute EFL, principal planes, BFL and focal ratio for centered systems. Flag afocal cases and compare to independent matrices. |
| D05 | M1 | Open | D03 | General spot and refocus | Sample 2D pupils with weights. Report centroid, valid flux, RMS and best gap. Match singlet and handle zero surviving rays. |
| D06 | M1 | Open | D04,D05 | Reproduction command | A single CLI invocation loads a file, traces and exports. Pass clean Linux and macOS runs including invalid input and round-trip cases. |
| U01 | M2 | Open | D01 | Desktop toolkit proof | Test egui on Linux and macOS with a 200-row prescription. Verify keyboard, IME, scaling, clipboard and accessibility. Record go or switch. |
| U02 | M2 | Open | U01,D02 | Prescription editor | Insert, paste, edit and reorder with units, inline errors and transactional undo and redo. Preserve invalid draft input. |
| U03 | M2 | Open | U02 | Safe project storage | Open, Save As, atomic saves and crash recovery pass interrupted-write and migration tests. |
| U04 | M2 | Open | U02,D06 | Linked layout and spot | Recompute in a worker. Select a failed ray, highlight its surface, scrub focus, cancel and reject stale results under rapid edits. |
| U05 | M2 | Open | U03,U04 | Installable alpha | Test a Linux bundle and macOS app on clean desktops using the workbench demo, including keyboard-only operation. |
| I01 | M3 | Open | D02 | Glass and environment | Select licensed, versioned Sellmeier records. Check N-BK7 at F, d, C and reject out-of-range wavelengths. Declare air and temperature assumptions. |
| I02 | M3 | Open | D03,D04 | Field and pupil model | Aim chief and marginal rays for finite and infinite objects at a specified stop. Check pupils, clipping and vignetting off axis. |
| I03 | M3 | Open | I01,I02,D05 | Polychromatic comparison | Weight fields and wavelengths. Check singlet versus achromat axial color, ray fans, distortion, field curvature and encircled energy. |
| I04 | M3 | Open | I03,U05 | Imaging workspace | Link comparison plots, wavelength controls and report export. Restore settings when reopening both sample designs. |
| I05 | M3 | Open | I04 | Independent validation | Publish versioned reference traces, differences and tolerances against a second implementation including off-axis rays. |
| W01 | M4 | Open | I05 | Aspheric surfaces | Trace conics and even polynomial sag. Verify sphere limit, normals, domain and non-convergence diagnostics. |
| W02 | M4 | Open | I05 | Optical path and phase | Define reference sphere and pupil. Check piston, tilt, defocus and Zernike convention against known inputs. |
| W03 | M4 | Open | W02 | Diffraction analysis | Show monochromatic and weighted PSF and MTF with units, padding and alias warnings. Validate Airy scale, cutoff, energy and convergence. |
| O01 | M5 | Open | W01,W03 | Design variables | Express solves, pickups, bounds and weighted operands. Detect cycles, bad scales and impossible constraints. |
| O02 | M5 | Open | O01 | Local optimization | Run a damped least-squares baseline. Check derivatives, recover a known optimum, cancel, compare and revert. |
| O03 | M5 | Open | O02 | Tolerancing | For centered radius, thickness and index errors, compare linear sensitivities and seeded Monte Carlo with compensators, yield intervals and explicit failed trials. |
| R01 | M6 | Open | I05 | Automation | Share the CLI batch path with optional Python wheels. Test both OSes and array order, units and failure parity. |
| R02 | M6 | Open | O03,R01 | Stable project format | Migrate older examples with backups, test corrupted inputs and publish supported limits and compatibility policy. |
| R03 | M6 | Open | R02 | Release candidate | Rebuild packages, audit dependencies and data rights, verify checksums, signing and notarization, and test install, upgrade and rollback. |
| G01 | GPU | Open | I03 | CPU workload baseline | Record throughput, memory and p95 for scalar, multicore and vectorized paths with identical outputs. |
| G02 | GPU | Open | G01 | Device experiment | Run optional wgpu batches on real Vulkan and Metal. Check packing, chunking, accuracy and fallback on boundary cases. |
| G03 | GPU | Open | G02 | Routing decision | Publish parity and end-to-end timings. Enable only qualified workloads, showing precision and CPU retry reasons. |
| L01 | Lab | Parked | I05 | Folded and compound systems | Verify tilted and decentered coordinate frames, mirrors, prisms and multi-configuration zoom against reference layouts. |
| L02 | Lab | Parked | L01 | Non-sequential transport | Prototype a separate scene solver for sources, detectors, scattering, ghosts and stray light with energy accounting. |
| L03 | Lab | Parked | W03 | Physical optics | Compare Gaussian propagation, polarization and thin-film coating models against analytic cases before coupling them to ray traces. |
| L04 | Lab | Parked | U05 | Wider exchange and platforms | Evaluate documented import formats, 3D CAD exchange, Windows packaging and compatibility reports with real user files. |
