# U12 and I09 · Keep the latest analysis result

Suppose the designer requests a dense spot, moves the detector twice, then
undoes the second move. Only the request for the restored gap may update
the display. A document revision can repeat during undo, a preview or
opening another document. Ordering comes from the requests themselves.

The [two workers](../crates/meridian-project/src/worker.rs) run the same
double-precision CPU analyses as the CLI. Use `SpotWorker` for an
[on-axis prescription](prescriptions.md) and selected layout rays. Use
[`ComparisonWorker`](#imaging-comparisons) for a version 1.1 imaging
project. A mismatched document produces an error through `poll`.

## Using it from an event loop

Keep one worker per document. Supply a short, thread-safe wake callback
such as a request for repaint. The callback runs on the analysis thread
outside the queue lock. It must return promptly, including during shutdown.
A wake means the event loop can poll. It carries no data and may arrive
after cancellation.

1. For a spot, call `let ticket = worker.submit(design, &[0, 15]);` with a valid
   `&Design`. This snapshots the document, including its analysis settings.
   The ticket holds a worker-local request ID, document revision, sampling
   rule and counts, detector gap in metres and requested path IDs. Keep it
   with the visible calculation state. Give a provisional edit a preview
   label.
2. Call `worker.poll()` during the UI update. It returns immediately with
   `None` or one `Completion`. A completion owns the matching ticket, an
   immutable design and a result. Install the frame, diagnostics and model
   together. If the UI defers applying a result after polling, compare its
   ticket to the latest ticket for that worker again before installation.
3. On another valid edit, submit a replacement. On an invalid or discarded
   preview, call `worker.cancel()` and clear the active ticket. Submit the
   committed design again when restoring it. A failed calculation also
   permits immediate resubmission. Label any retained plot as previous and
   disable current-result export until the committed design has a matching
   completed result.
4. Drop the worker on close. The owner cancels the request, wakes the
   sleeping thread and joins it. No background trace survives the join.

`is_busy()` tracks an outstanding ticket through collection or cancellation.
It can be false while a cancelled computation finishes its current step.
Polling consumes a result once. Neither cancellation nor a superseded job
sends an error to the UI.

`SpotWorker::new` delivers an `Arc<Frame>`. For a custom presentation,
`SpotWorker::with_output` accepts a second callback. It receives the
matching design, completed frame and a cancellation check. The worker
calls it outside the queue lock before attempting publication. Its
output replaces the frame payload in the completion. The callback must
check for cancellation during long passes and avoid waiting for the UI.
Only the current request can publish either its output or an error.

The [workbench](dense-plots.md) prepares detector rows, the dense overview
and the through-focus fit on that same thread. These passes check at
most 4,096 samples apart. The UI installs the design, frame, views and
curve together and keeps the previous display while a job is pending.

## Imaging comparisons

`ComparisonWorker::new` delivers an `Arc<Comparison>`. Each request runs
`Design::compare` for every configured field and wavelength at the common
detector. The result includes the line and combined metrics, area samples,
chief rays and fans. Imaging has no exit cache. Its ticket has empty
`layout_ids`. The full settings remain in the matching immutable design.

For a background view, pass a repaint callback and a preparation function
to `with_output`. For example, a field table can retain just the radii
enclosing 80% of the transmitted weight, in metres. Missing values remain
`None`.

```rust
use meridian_project::worker::ComparisonWorker;

let mut worker = ComparisonWorker::with_output(request_repaint, |_, report, check| {
    let mut radii = Vec::with_capacity(report.fields.len());
    for field in &report.fields {
        check()?;
        radii.push(field.combined.and_then(|metrics| metrics.ee80_m));
    }
    Ok(radii)
})?;
let active = worker.submit_shared(snapshot);
```

Keep the worker alive across updates. `submit_shared` accepts an
`Arc<Design>` and avoids copying compiled spectral systems. For a borrowed
design, `submit(&design)` makes a snapshot on the calling thread.
Use `worker.poll()` on repaint. Install the returned design and radii
or error together if the ticket still matches `active`. Cancel outstanding
work when switching workers. IDs are local to each worker and can coincide.

For [study export](study-export.md), use `with_snapshot`. This
preparation callback receives an `ImagingSnapshot` and the same
cancellation check. The two accessors return references to the shared
design and its report. The constructor computes the report from that
design. A file path or matching revision cannot substitute a different
report. Keep the snapshot for the view lifetime and write it from
a separate worker.

### Native imaging study

The [desktop study](imaging-study.md) constructs one loader and a separate
comparison worker on first use. For [Study this lens](imaging-study.md#study-this-lens)
the editor supplies an immutable version 1.0 design. The worker runs
both pupil traces and prepares the plot from the verified 1.1 copy
and its own report. The job identifies the original design. The
snapshot identifies the derived prescription used by the exporter.
An identical retry has a fresh reply channel and cancellation flag.

The loader also accepts an example, a glass trial or a file path.
It opens version 1.1 through the bounded storage reader
off the UI thread, then drops that private file handle. Only the loader
owns this comparison queue. It keeps one pending command. A new request
replaces the old reply channel, even if both designs have revision 1.
Each sender can publish one comparing event and one final outcome. The UI
collects them without waiting. A superseded file read cannot publish an old
error or chart. A blocked filesystem call may delay the next load.

The CPU worker prepares plot limits and area sample indices with the
comparison. A viewport change or spectrum selection uses these prepared
layers. Charts share the full report by reference. Leaving the study
drops the published result and signals cancellation. Shutdown joins
the CPU worker on the loader thread. It never waits for a blocked reader
on the UI thread. The on-axis worker continues independently.

## What a spot frame contains

`frame.exits.pupil` supplies launch coordinates and incident area weights.
`frame.exits.results` supplies a terminal status for every ray and interaction
paths for the selected rays. IDs are zero-based, in the same order as
`frame.intercepts_m`. Failed rays have `None` at the detector. The CPU report
includes first-order data, [centroid-referenced RMS radius](spot.md),
best focus, flux and failure counts by surface. A fully blocked beam has
no current spot.

If only the detector gap or revision changes, the worker shares the last
complete exit bundle and projects the rays at the requested gap. A true
`frame.reprojected` identifies this path. It recomputes the weighted spot,
filters the fitted plane against the full glass clearance and updates the
report revision. This costs a linear pass over the rays for each reduction
and projection, independent of the surface count. The detector must remain
in the homogeneous final medium. All other prescription fields and the
ordered selection of layout paths must match for reuse.

## Concurrency and limits

The worker keeps one running computation, at most one pending request and
one slot for an uncollected completion. Replacement clears any older
completion and signals cancellation to the previous request. Publication and
replacement share a lock. Publication accepts only the same immutable request
allocation that occupies the current slot. Even a retry with identical
revision, geometry and settings has a distinct identity. The same check
guards successes and failures.

CPU tracing checks cancellation between rays. U15 checks at most 4,096
samples apart while generating the pupil and weights, fitting the spot
and projecting detector intercepts. The limit holds even for one large
ring or a fully blocked pupil. Both fresh traces and focus-only updates
check during weight validation, the focus fit and each RMS pass. The
checks preserve input order and the state of the compensated sums.
Cancellation discards the partial result. A cancelled focus edit keeps
the previous complete exits available for a retry.

This bounds sample counts between checks. Elapsed time still depends
on scheduling, allocation, releasing old frames and the cost of one ray
through a long train. The comparison worker passes the same request flag
to the [I08 imaging checks](imaging.md#cancelling-a-comparison). These
include checks during spectral weights, disk sampling, aiming, fitting
and energy thresholds. One aiming solve or a sort run of up to 4,096
radii can finish before the next check. Custom preparation must call
`check()` during its own long passes so shutdown can join promptly.

Each spot worker caches one complete frame. The caller controls how many previous
frames it pins. The project limits area sampling to 1,048,576 rays. Select
at most 64 layout IDs per request to bound retained paths through long lens
trains. Out-of-range IDs or too many selections return a calculation error.
Full diagnostic exports use the CLI's streaming path writer.

## Reproduce the checks

Run the following commands at the repository root.

```sh
cargo test --locked -p meridian-core --lib interrupt
cargo test --release --locked -p meridian-core --lib interrupt
cargo test --locked -p meridian-project --lib worker::
cargo test --release --locked -p meridian-project --lib worker::
```

The tests gate an actual 16,384-ray CPU job after its first 4,096 rays.
They replace 100 requests, discard the preview and restore the earlier
committed revision. The old trace must return cancellation before delivering
a second chunk. Separate tests deliver an obsolete success and an obsolete
failure after the latest result is ready, cancel after a wake, scrub through
128 gaps at one revision, and close a busy worker. A clipped singlet checks
the refocused report and every intercept against a fresh trace. A curved
rear face checks that refocusing cannot expose a best plane inside the glass.

U15 interrupts a cached fit after the first 4,096 of 16,384 samples in
the weight pass, verifies cancellation and retries with the same exit
allocation. The core tests interrupt each checkpoint for 8,229 samples
arranged as a single ring and as 2,743 rings. The fit fixture uses exact
binary inputs, clipped rays and unequal weights. Successful completion
must reproduce the pre-U15 scalar bits for the current and fitted planes,
both centroid components and both RMS radii. The tests also interrupt
each pass of a fully blocked sample.

I09 compares the saved [crown and achromat](achromat.md) against the
synchronous calculation used for CLI export. It checks both models at
the same revision, including every area, chief and fan ray. Other tests
hold preparation across 100 replacements, reject late success and error
results, cancel after a wake, retry after an incompatible document and
join during preparation.
