# U12 · Keep the latest detector result

Suppose the designer requests a dense spot, moves the detector twice, then
undoes the second move. Only the request for the restored gap may update
the display. A document revision can repeat during undo, a preview or
opening another document. Ordering comes from the requests themselves.

[SpotWorker](../crates/meridian-project/src/worker.rs) accepts a compiled
[on-axis prescription](prescriptions.md) and selected layout ray IDs. It
runs the same double-precision CPU analysis as the CLI. Multi-field
comparisons use a separate job and currently return an error in this worker.

## Using it from an event loop

Keep one worker per document. Supply a short, thread-safe wake callback
such as a request for repaint. The callback runs on the analysis thread
outside the queue lock. It must return promptly, including during shutdown.
A wake means the event loop can poll. It carries no data and may arrive
after cancellation.

1. Call `let ticket = worker.submit(design, &[0, 15]);` with a valid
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

## What a frame contains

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
through a long train. The separate imaging comparison job has its own
cancellation behavior.

Each worker caches one complete frame. The caller controls how many previous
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
