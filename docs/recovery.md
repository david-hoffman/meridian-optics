# U25 · Recover an interrupted edit

A designer changes a lens, pastes an invalid radius and loses the process
before saving. The most recent **completed checkpoint** holds the valid
prescription plus the exact paste and its starting cell. Recovery opens a
separate untitled copy. The original project stays untouched, even if
another editor has since saved it.

## In the desktop workbench

1. Start with **Open a copy** after a crash. To defer the choice, close
   the prompt and use **File → Recover a session** later. The newest
   checkpoint appears first. Hover over a filename for its path.
2. Review the last valid prescription and plot. A pending [beam edit](beam.md)
   reopens in its own field. In the grid the pending cell or paste
   stays selected. Correct it and press Enter, or press Escape to keep
   the last valid values. The program rechecks the draft, including its
   row and column. Valid drafts also wait for your decision.
3. Use **Save as** and choose a new name. Reopening an interrupted session
   preserves its original checkpoint. After checking your new file, use
   **Discard…** in the recovery chooser, then **Permanently delete this
   copy**. That removes only the selected checkpoint.

![Restored two-cell paste with the second gap rejected while the last valid 13.108 µm result remains visible](screenshots/recovered-draft.png)

The workbench schedules a checkpoint about 650 ms after the first
unsaved change, coalescing subsequent edits until the worker can write.
A separate worker serializes storage and discovery. Live detector previews
are temporary. A crash can lose edits since the last completed write.
If an update fails, a persistent warning appears. Automatic retries use
the latest state, starting after two seconds and backing off to at most
30 seconds. If recovery storage cannot start, save manually. A successful
save, reverting to the saved state or deliberately discarding changes
retires this session's checkpoint. A restored document starts its own
session. The singlet workbench cannot open multi-field checkpoints.

## U90 · Inspect plots with an unfinished edit

In a narrow window, **Plots** can show the last calculated lens while
**Lens** holds an invalid edit. Check the labels on both the plot and
the footer. **Draft · previous plots** means the pending values have
not been traced, even when the two revision numbers match.

For example, start with a saved singlet and apply **Best RMS**. In the
second radius cell paste two tab-separated values, `−8.125 mm` and
`42.8e+ µm`. The incomplete exponent is in the gap. The spot still
shows 13.108 µm RMS for the valid lens. Return to **Lens** and use
Select All and Copy without clicking a cell. Both fields of the paste
should still be there, together with the error on the second value.
Escape cancels the paste and keeps the earlier focus edit.

![The rear radius holds the paste and the rear gap is marked invalid in the compact window](screenshots/compact-draft.png)

## U96 · Recover in another Linux build

Before replacing the workbench, test whether the new build can
recover a draft from the old one. Then check whether the old build
can read a checkpoint written by the new one after a rollback.
Both must support the same journal and the singlet workflow.

Use Python 3.11 or newer and the [X11 and AT-SPI prerequisites](../prototypes/workbench/README.md).
Use two trusted Linux executables with different contents. The following
example builds the older workbench from the reviewed U84 revision in
a temporary directory. Run from the repository root with the locked
dependencies cached. No installation is needed.

```sh
set -eu
older=$(mktemp -d)
git archive 8ef1ade | tar -x -C "$older"
(
    cd "$older/prototypes/workbench"
    CARGO_TARGET_DIR="$PWD/target" cargo build --release --locked --offline
)
cd prototypes/workbench
CARGO_TARGET_DIR="$PWD/target" cargo build --release --locked --offline
AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --recovery-only \
    --binary target/release/meridian-workbench \
    --recovery-peer "$older/prototypes/workbench/target/release/meridian-workbench"
```

In the wide window the old build writes the checkpoint and the new
one recovers the copy. For the second pass the new build stops in
**Plots** at 770 × 600 and the old one restores the draft. Each
writer opens its own checkpoint again for the final confirmed discard.
All six launches run on the private display. The test checks each
running executable through Linux `/proc` and prints its SHA-256.

The saved copies must match byte for byte. The singlet recovered with
the 48.62540776710226 mm focus edit and the exact rejected paste in
both directions. Cancelling the paste kept that gap. Both original
files retained their contents, identity and modification time.
These builds use the v1 journal and the 1.0 project schema.
Another schema or a new installer needs its own migration check.

## Using the journal

Run [journal operations](../crates/meridian-project/src/recovery.rs) on
a separate recovery worker. All disk calls are synchronous.

1. Open `Store::local()`. Call `store.journal()` once per document session,
   including untitled documents and examples. Two windows editing the same
   project get independent journals.
2. Checkpoint dirty edits in order with
   `journal.checkpoint(editor.design(), source, draft.as_ref())`. Supply the
   absolute [project path](storage.md) or `None`. Build the optional edit
   with `let draft = editor.draft().map(DraftText::from);`. For a pending
   incident beam diameter, use
   `journal.checkpoint_beam(editor.design(), source, text)` instead.
   Keep the last valid design and the exact active field together.
   Debounce repeated edits and retain the most recent pending snapshot.
   A checkpoint leaves the document dirty.
3. Call `journal.clear()` after a successful save of the current state or
   an explicit discard. Serialize this with outstanding writes and preserve
   newer edits. Dropping a journal releases the session lock and leaves any
   published checkpoint discoverable.
4. Offer `store.scan()?.entries` for explicit selection, newest first.
   Each entry includes a project title preview, Unix time in milliseconds,
   source path, source status and a flag for pending text. Report problems
   in `invalid` independently. A busy file counts toward `active` and stays
   out of the chooser. A later scan can discover it once released.
5. On selection, `entry.restore(revision)` revalidates the checkpoint with
   a fresh revision. Start a **dirty untitled document** with
   `Editor::new(recovered.design)`. Restore `recovered.draft` with
   `editor.stage(d.row, d.column, &d.text)`. If `recovered.beam_draft`
   is present, populate the beam field verbatim, including an empty string.
   The two draft types are mutually exclusive. Recompute diagnostics through
   the [editor](editing.md) and leave commit or cancellation to the user.
   Require Save As. Never bind the recovered editor to the recorded source.
6. Restore leaves the checkpoint available. Use `entry.discard()` only
   after explicit selection for deletion. Stale selections fail if the
   journal has changed, disappeared or become busy. Rescan on conflict.

The source path is a label and a way to check for possible conflicts.
`Untitled` has no path. `Unchanged` and `Changed` compare the regular
file's identity, size and modification and change times to those observed
at checkpoint time. A file that newly appears counts as changed.
`Missing` indicates a missing path. `Unavailable` covers links, access
errors and other nonregular sources. This check uses filesystem metadata.
It cannot prove equal content or detect an external edit that predates
the checkpoint. No source status permits automatic overwrite or deletion.

## Private files and failure handling

On Linux the store lives under `$XDG_DATA_HOME/meridian-optics/recovery-v1`,
using `$HOME/.local/share` when the data directory is absent or relative.
On macOS it lives under
`~/Library/Application Support/meridian-optics/recovery-v1`.
Use `Store::at(path)` for a dedicated test directory. A new directory
requests mode 0700. Existing directories must already be private.
Files request mode 0600. Contents include design data, paths and possibly
sensitive pasted text in plaintext. Keep the directory local and private.

Each session replaces a single `meridian-*.draft` file. It contains a
format marker, one JSON header up to 64 KiB, canonical project JSON up
to 8 MiB, optional verbatim UTF-8 text and a little-endian
64-bit FNV-1a checksum for accidental damage. Header lengths count bytes.
A named source has an absolute Unix path of up to 8192 bytes. Grid text may
use up to 8 MiB. The single beam field allows up to 4 KiB. Unconfirmed
input-method predictions stay outside the draft until committed.

Journal versions are separate from project schema versions. Existing
records with a grid or no pending edit keep the version 1 format. A grid
draft specifies its zero-based row and column. Only a pending incident
beam field uses version 2, with an explicit `beam_len`, no grid position
and a version 1.0 project. A reader that supports only version 1 reports
the incompatible checkpoint and leaves it intact. Reopen with a compatible
workbench to recover the beam text.

Undo history, diagnostics, view state and analysis results stay out of the
checkpoint. Readers reject unknown versions, bad checksums, invalid models
and inconsistent sizes. Discovery skips unrelated files and never deletes
damaged entries.

Publication locks a new private sibling, syncs its bytes, reads it back
and validates the model before publication. An exclusive hard link creates
the first name. Later checkpoints atomically rename over the session's
previous file. Both locks overlap during replacement. The containing
directory is synced after publication and removal. An error before
publication leaves the last checkpoint intact. A directory sync error
can mean that the new state is visible with uncertain durability. Report
the error and keep unsaved edits intact.

A crash can leave an unpublished `.pending-*` sibling. Discovery ignores
these files. To inspect or remove abandoned staging files manually,
close every editor first. There is no automatic expiry of unclaimed
journals. The protocol assumes cooperative local writers, trusted
directories, advisory locks and atomic same-directory operations. It
cannot protect against hostile directory races or guarantee durability
after physical power loss.

## Verification

Run `cargo test --locked -p meridian-project recovery:: --lib`. The tests
exercise named and untitled documents, invalid paste recovery, concurrent
sessions and scans, stale sources and selections, private modes, malformed
entries and a child process exiting between staging and rename.


Run `python3 smoke-x11.py --recovery-only` from the built workbench.
The Debian 13 X11 test used a disposable profile. It saved the original
example, applied Best RMS, pasted a Unicode two-cell edit with a broken
exponent into row two, waited for the complete checkpoint and killed that
child process. A fresh launch restored the exact paste via keyboard copy.
The invalid input stayed pending. Escape kept the prior focus at
48.62540776710226 mm. Save As produced the expected JSON while the source
bytes, file identity and modification time remained unchanged. The original
checkpoint survived until explicit confirmed deletion.

With the [Linux accessibility dependencies](../prototypes/workbench/README.md),
repeat the wide trial and a second interruption while **Plots** is
visible. From `prototypes/workbench`, run

```sh
AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --recovery-only
cargo test --locked --offline compact_tabs
```

The 770 × 600 trial checks the focused entry and gap error on return,
compares the checkpoint bytes on both visits to **Plots**, then
interrupts its disposable child. Recovery opens the edit in a copy.
The original named project and the interrupted record must survive
Save As. The separate frame test rejects a zero radius, switches
views, repairs the radius to 51 mm and undoes it once. Undo history
is checked in the running application and is not stored on disk.

Separate Linux checks interrupted an 8 MiB replacement and exercised eight
sessions writing 288 updates linked to a single source. File mode changes,
stale selections and terminal symlinks were rejected. The worker tests cover
a restore queued behind a write, backoff after failed writes and clears,
same-revision replacement, closure and double-click protection. Pending
writes can complete behind typed paths, discard prompts and long detector
drags. Enter, Escape and paste sent while loading cannot alter the restored
draft on its first visible frame. Requesting focus before the restored
field entered the accessibility tree crashed an earlier native test. The
regression checks that every focused node is present during loading and
first display. The editor rejects a paste exceeding the
8 MiB limit before replacing the pending draft. The Linux
process test does not cover power failure or native macOS input.
