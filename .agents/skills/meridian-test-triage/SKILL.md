---
name: meridian-test-triage
description: Reproduce a failing Meridian Optics test, distinguish process, file-lock and rendering failures from numerical regressions, and verify the fix on the affected hosts.
---

# Reproduce a Meridian failure

1. Read AGENTS.md and the current checkpoint. Record the commit, job, OS,
   backend, profile and first failure. Keep a synthetic reproducer. Use
   `rg -n` with the failing test or error name and inspect the nearby
   implementation before reading large generated files or full logs.
2. Match the original command, including features, working directory and
   concurrency. Start with the narrowest reproducer. For example, exercise
   the file interruption cases from the repository root with
   `cargo test --locked -p meridian-project --lib abrupt_`.
3. Choose the investigation from the observed failure.
   * For a file lock or child exit, compare the original shared process
     with `cargo test --locked -p meridian-project --lib -- --test-threads=1`
     and optional process isolation as described in docs/development.md.
     A passing isolated run can hide contention. Recheck the full original
     suite in parallel before claiming a fix.
   * For a numerical mismatch, isolate the first differing surface,
     units, ray ID and revision. Compare a separate precision reference
     and the CPU path before inspecting accelerated paths. Preserve
     unresolved cases and get an independent derivation.
   * For a window failure, check the step, revision, viewport, scale and
     screenshot timing beside the optical assertions. Use the relevant
     native probe in prototypes/workbench. A second green run alone
     leaves the cause open.
4. Show that the failing control detects the defect, then rerun the full
   checks in AGENTS.md. Record host limitations and outstanding work in the
   tracker and development state. Publish only synthetic evidence. Exclude
   local paths, user projects, recovery files and private builds.
