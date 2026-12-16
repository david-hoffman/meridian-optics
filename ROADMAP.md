# Meridian roadmap

**First product goal** — Open a lens, change its prescription, understand the effect on the image and save a reproducible design on Linux or macOS. A collimated beam and a single spherical lens give us a result we can check by hand. The next design is a two-glass achromat that tests color correction and off-axis performance.

**Current checkpoint** — M0 established the reference. M1 passed its [file workflow](docs/prescriptions.md) on Ubuntu and macOS CI. The [weighted spot solver](docs/spot.md) retains faint rays at high contrast and reports unresolved covariance at tiny scales. M2 can [build a singlet from one plane](docs/build-singlet.md) in the [native workbench](prototypes/workbench/README.md) with [paraxial placement](docs/first-order.md), transactional editing, [incident beam control](docs/beam.md), [linked views](docs/linked-views.md#follow-a-rejected-ray) with keyboard access to rejected rays, [version-safe saves](docs/project-versions.md) and [interrupted-session recovery](docs/recovery.md). A [million-ray trial](docs/foreground.md) exercised cancellation and retry. The [worker](docs/worker.md) prepares dense results in the background. The [clipped spot check](docs/dense-plots.md) preserved launch IDs across resizes. Dense plots can still exceed one frame. The [Linux input test](docs/ime.md) passed with Noto installed. [Typed file paths](docs/path-entry.md) keep input-method candidates and undo history local to each dialog. The Linux [screen-reader deadlock](docs/accessibility-lock.md) has a tested fix. [Orca playback](docs/screen-reader.md#u47--orca-speech-through-a-private-virtual-output) passed on a private virtual output. The [compact editor](docs/long-prescription.md#compact-windows) shows both singlet rows at 770 × 600 and keeps selection in a 200-surface project. An isolated [Debian install](docs/debian-pilot.md) preserved projects through rollback and removal. A private [Apple Silicon bundle](docs/macos-local-install.md) launched on hosted macOS. The [desktop notice check](docs/workbench-licenses.md) verifies the Wayland sources. A [private Linux build](docs/kde-blur.md#u49--reproduce-the-private-linux-build) omits the KDE blur client and matches the standard build on seven Sway screens. Redistribution review, human listening tests, physical Mac input and clean-machine installers remain open. The [M3 optical comparison](docs/comparison.md) runs offline. The [imaging worker](docs/worker.md#imaging-comparisons) can interrupt large fits and suppress superseded results. The [native study](docs/imaging-study.md) compares two spectral projects on shared axes and reports signed color shifts. The project library [compares sampling inputs](docs/imaging.md#matching-two-projects) before linking studies. Report export, saved view settings and independent release validation are still open. G01 measured [CPU latency and parity](docs/benchmarks.md). G02 passed [software Vulkan checks](prototypes/gpu/README.md) and awaits physical hardware. See [current evidence](DEVELOPMENT_STATE.md). M2 is the first desktop alpha, M3 the first imaging beta. M4–M6 build toward a supported 1.0. Only measured device evidence can qualify GPU previews. CPU-only operation remains supported. Research beyond 1.0 has no delivery commitment.

## Milestones and exit tests

| Stage | Demonstration | Release condition |
| --- | --- | --- |
| M0 · Feasibility | Move the image plane on a fixed singlet. | CLI, interactive study and independent calculations agree to the stated precision on Linux. |
| M1 · Headless design | Edit a text prescription, trace, refocus and export a bundle of results. | A clean Linux and macOS checkout reproduces the reference file and reports a deliberately invalid design precisely. |
| M2 · Desktop alpha | Build that singlet without writing code. | Install, edit, undo, compare spots, save and reopen on both platforms without a development toolchain. |
| M3 · Imaging beta | Compare a singlet and an achromat at three wavelengths and several fields. | A second tracer corroborates the agreed cases. Anyone can reproduce the comparison from the saved projects. |
| M4 · Image quality | Check whether a sharper geometric spot also improves image contrast. | Wavefront, PSF and MTF pass analytic and sampling-convergence tests with conventions visible. |
| M5 · Design tools | Optimize the achromat, then estimate yield under fabrication errors. | A seeded run reproduces its evidence and the original remains recoverable. |
| M6 · Distribution | A new user installs, follows the tutorial, exports results and upgrades safely. | Both platform smoke tests, compatibility fixtures and numerical release report pass. |
| GPU · Parallel track | Accelerate large geometric previews on qualified devices. | Meet the accuracy, failure and speed gates in [compute](docs/compute.md) or leave acceleration disabled. |
| Lab · Longer term | Explore additional optical regimes. | Require a use case, public reference problem, cost estimate and separate decision before expanding scope. |

## Working rules

[TRACKER.md](TRACKER.md) owns status and dependencies. The [offline board](Meridian.html) is generated from it.
Pick a ready task, update its row, attach tests and commit the result. Split tasks before work if they cannot be verified in one change. Record a reason and a path to unblock stalled work. The [agent guide](AGENTS.md) defines the handoff.

Each milestone needs one saved example or demonstrable workflow, automated checks, a short user-facing explanation of limits and a recorded platform result. A local source build cannot certify installation on another OS. Dates and throughput estimates wait for measured development and hardware data.

## Scope decisions

- Start with sequential imaging through centered optics. Add explicit coordinate breaks, reflections and more surface families after the base sign convention survives independent comparisons.
- Use open prescriptions, published equations and independently built UX. Native commercial file compatibility needs a rights and fidelity review. No proprietary catalog or application is required.
- Keep local projects usable offline. No server, account, cloud compute or external telemetry is required. Python automation and GPU hardware stay optional.
- The largest schedule risks are silent optical convention errors, editing large prescriptions smoothly, redistributing material data and validating on real Mac hardware. Address these with fixtures, an early grid test, source records and a dual-platform release gate.
