# Save a reproducible imaging comparison

An export contains the prescriptions, the selected field and spectrum,
a rectangular table of metrics and the full set of ray coordinates. It
can hold a single project or a [compatible pair](imaging.md#matching-two-projects).
The detector stays at its prescribed position. A chart can draw a sample
of a dense spot. The files include **every** configured launch.

Choose [Export… in the native study](imaging-study.md#export-a-comparison)
to write the files in the background. The visible selection is saved
alongside results for every field and wavelength. The selection alone
does not filter the export.

## Inspect the files

* **study.json** is written last. It contains the current prescription,
  the reference prescription when present and the view selection.
  Indices start at zero, so field 3
  and line 0 mean +6° and F for the examples. A null line means all
  wavelengths. A null reference means there is only one design.
* **metrics.csv** includes all fields. The combined row precedes the
  individual line rows at each field. A pair lists the reference first.
  The examples have 4 fields × 4 spectra × 2 roles = **32 rows**.
* **current/** and optional **reference/** each contain
  `prescription.json`, `rays.csv` and `summary.json` in the same
  [format as the CLI](prescriptions.md). The 6,408 launches for each
  example include 6,144 area rays, 12 chiefs and 252 fan probes.
  To reproduce a role, use a new destination and run the following
  command from the repository root.

```sh
cargo run --locked -p meridian-cli -- analyze study/current/prescription.json --out replay
```

Use the same software and glass revision when reproducing a measurement.
A fresh CLI load starts at revision 1. A snapshot of an edited design
can have a different revision in the summary. Saved inputs include
project names, source descriptions and surface identifiers. Treat these
files as private if the inputs are private.

## Restore the view

**Spot** exports keep the original `meridian-study-1` format. These
records always reopen as spots, even if a fan was on screen. **Ray fan**
exports use `meridian-study-2`, which requires a string `diagram`
(`ray_fan` or `spot`). Older readers reject version 2. To share with
them, switch to Spot and export again. Both formats keep the same
1.1 prescriptions, metrics and ray files. Neither saves window layout.

Use **File → Crown and achromat examples**, then [open study.json](imaging-study.md#reopen-a-study).
The file is self-contained. The workbench reads one bounded regular
file and checks its contents, regardless of its name. A final symlink
or a named pipe is rejected. An ordinary project named study.json still
opens as a project. The record contains the selected field and line
indices, with a nullable reference and a nullable line. Embedded
prescriptions must each be valid version 1.1 projects with matching
sampling when paired. An edited record need not describe the data
in the original report files.

Both roles go through the same CPU worker in sequence, reference first.
A cancellation or replacement discards the whole pending pair. No
intermediate result reaches the plots. A previous pin can stay in
memory until the new reports are ready. For very dense studies,
clearing an unneeded pin first can reduce peak memory use.

## Read the table

Group by `role`, `field`, `spectrum` and `line`. The `all` spectrum has
no individual wavelength, line weight, line index or line displacement.
Physical distances are in metres. The angle is in degrees and distortion
is a percentage. Blank quantities are undefined or unavailable. Never
fill them with zeros to compute statistics.

* `area_count`, `transmitted_count` and `unresolved_count` are integer
  counts, excluding zero-weight chief and fan probes. Unresolved means
  aiming failed or a numerical or invalid-input event prevented a physical
  outcome. Other losses include clipping and total internal reflection.
  Affected measurements are withheld. Without unresolved samples, a row
  with no transmitted area rays is `blocked`, otherwise it is `resolved`.
* The line `valid_flux` and `unresolved_flux` are fractions of its area
  samples. For a combined row each fraction is the line-weighted mean,
  Σ wᵢ fᵢ / Σ wᵢ. The field weight is recorded separately. These fractions
  can differ from ratios of the combined integer counts.
* `detector_z_m` is measured from the first vertex. Directional best
  gaps are measured from the rear vertex. RMS and enclosed-energy radii
  use the transmitted centroid at the prescribed detector.
  `delta_y_m` is the selected line's centroid y minus the combined
  centroid y of that field and role. The example F-line offsets at
  +6° are about −2.453 µm and +0.273 µm for the crown and doublet.
* `distortion_percent` in **metrics.csv** uses the transmitted centroid.
  The top-level distortion within a **summary.json field** uses the
  reference chief. The two measure different departures from ideal image
  height. See [the equations and sign conventions](imaging.md).

## Library interface

Use [`ImagingSnapshot`](../crates/meridian-project/src/worker.rs)
when retaining the design and computed report. Revision numbers are local
to one document. They cannot bind a report to the right lens.

```rust
use meridian_project::{Design, job::JobError, worker::ImagingSnapshot};
use std::{path::Path, sync::{Arc, atomic::AtomicBool}};

fn save(crown: Design, doublet: Design) -> Result<(), JobError> {
    let cancel = AtomicBool::new(false);
    let reference = ImagingSnapshot::compute(Arc::new(crown), &cancel)?;
    let current = ImagingSnapshot::compute(Arc::new(doublet), &cancel)?;
    current.export_study(Path::new("study"), Some(&reference), 3, Some(0), &cancel)
}
```

To select the initial plot explicitly, pass a `saved_study::StudyView`
with `field`, `line` and `diagram` to `export_study_view` in place
of the two indices. `export_study` keeps the original Spot behavior.

For interactive callers, `ComparisonWorker::with_snapshot` delivers the
same immutable result to the background preparation callback. A clone
shares the two allocations. Export never rereads an original file.
`SavedStudy::parse` validates the record and returns the embedded version
1.1 designs at revision 1. It checks sampling and selection before any
new tracing. Its inputs are authoritative. It never follows a link
to a project, CSV or summary. Editing the embedded prescription can
change the recomputed result. The record has no authenticity signature.

The record is compact UTF-8 JSON, bounded at two 8 MiB prescriptions
plus 4 KiB for the envelope. The parser requires both nullable fields
and their explicit roles. The `inputs` object holds the prescriptions.
The top-level `current`, `reference` and `metrics` keys identify the
corresponding report files by fixed relative names.

## Failure and reproduction checks

Choose a **new** directory under an existing trusted parent. Keep the
parent stable during export. An existing destination, even an empty
directory, is rejected. The exporter creates private directories on
Linux and macOS. A cancellation or error attempts to remove the newly
created files, checking their identities first. It never recursively
deletes an unknown directory. Cancellation after completion can still
report success. A crash or interruption may leave a partial folder.
A missing or invalid study.json indicates an incomplete export. Its
presence cannot certify later integrity, concurrent changes or durable
storage after a power failure.

```sh
cargo test --locked -p meridian-project --test study_export
cargo test --locked -p meridian-project --lib -- imaging_export saved_study imaging_snapshot
```

The checked-in cases cover equal revisions, recomputation, malformed
and incompatible records, collisions, missing values and cleanup.
Additional Linux trials replayed 96 moved records after deleting all
sibling files. All 672 regenerated files agreed byte for byte. The
numerical review independently reduced 80 table rows from 32,040 ray
records. Centroids and energy radii agreed within 2 × 10⁻¹⁷ m, directional
gaps within 7 × 10⁻¹⁷ m and distortion within 2 × 10⁻¹³ percentage
points. These are observed differences for those fixtures. The
[reference comparison](achromat.md) and its sampling checks address
the underlying optical model.

## I23 · Confirm the exported folder

Wait for **Study exported** before using the files. On Linux and
macOS the exporter syncs the reports and metrics first, then their
role folders and the export folder. It writes and syncs study.json,
syncs the export folder again and finally syncs its parent. This
requires a readable parent and a filesystem that supports directory
sync. A relative name such as `Study` uses the working directory
as its parent.

If the dialog reports **Folder sync failed**, inspect the destination.
The app tries to remove only the files and folders it created. If
the destination is absent, press **Enter** to retry. If it remains,
keep it for inspection and choose a fresh name. A late failure can
occur after the completion record first appears. Cleanup may also
fail on a damaged filesystem. Keep the parent stable throughout
the operation. These checks cannot guarantee survival after power loss.

The Rust tests above inject errors at all four directory syncs for a
single and all five for a pair. They check cleanup, preservation of
an unrelated file, a same-path retry and a replaced completion record.
For the Linux desktop trial, use the [X11 prerequisites](../prototypes/workbench/README.md)
plus strace with path filtering and `--syscall-limit` (tested with
6.13). From `prototypes/workbench`, run

```sh
cargo build --release --locked --offline
export AT_SPI_PYTHON=/usr/bin/python3
python3 -B smoke-x11.py --binary target/release/meridian-workbench --study-sync-failure role
python3 -B smoke-x11.py --binary target/release/meridian-workbench --study-sync-failure record
```

Each trial traces only its disposable workbench process tree in a
private X session. The first fails the sync of `current/`. The second
fails the second sync of the export folder, after writing study.json.
The tracer detaches at that call. Look for one injected I/O error
in `sync.trace` beside the captured frames. The test checks that
the error dialog retains focus and the destination text, then
resubmits the same path and completes the comparison walkthrough.
Both Debian 13 trials restored the edited lens and checked the
original and regenerated exports against the [independent tracer](trace-evidence.md#i22--check-projected-focus-and-distortion).
