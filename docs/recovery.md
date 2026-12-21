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
session. If [folder sync fails after replacement](storage.md#u123--when-a-save-needs-confirmation),
Undo to the previously saved lens still needs a checkpoint. The file
on disk may now contain your later edit. The singlet workbench cannot
open multi-field checkpoints.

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

## U115 · Correct a rejected paste in a recovered copy

**No cells changed** applies to the whole paste. The invalid gap
prevents the radius from changing too. The grid and plots still
describe the last valid lens. The field keeps both entries so that
you can correct the paste or cancel it.

![The compact window identifies the invalid gap and says no cells changed beside Cancel and Apply](screenshots/recovered-paste-small.png)

In the U90 example, press Escape to retain the −50 mm radius and
48.625408 mm detector gap. In a separate copy, select the two pending
entries and replace them with this tab-separated pair.

```text
-51 mm	48 mm
```

Press Enter to apply them together. The new radius of curvature is
−51 mm, the rear gap is 48 mm and all 2,048 rays reach the detector.
The RMS spot radius is **78.481 µm**. The predicted 12.725 µm minimum
would require moving the detector to 49.114016 mm. Use **Save as** to
write a new file. Keep the original and the interrupted session until
you have verified your copy.

![Corrected lens saved under a new name, with both changed cells and the new RMS](screenshots/recovered-paste-corrected.png)

To repeat both paths, run `python3 -B smoke-x11.py --recovery-only`
in the workbench directory with [AT-SPI enabled](../prototypes/workbench/README.md).
The test checks the saved prescription and the original project and
checkpoint bytes before explicitly discarding the test checkpoint.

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

## U125 · Recover after an installed upgrade or rollback

A saved lens, a valid but unsaved detector change and a rejected paste
are three different states. Check all three before discarding an
interrupted session. In the recovery prompt choose **Open a copy**.
The invalid text should retain keyboard focus on the rear radius. The
message identifies the second pasted value as the bad gap. Escape
should cancel the paste and reveal the valid change. Use **Save as**
with a new name and compare that file with the original.

The [private Debian trial](debian-pilot.md#u125--recover-an-interrupted-edit)
uses a different edit for each direction. The writer starts from the
saved best-focus singlet and commits the new gap in the grid. Starting
on row two, paste `−8.125 mm`, a tab and `42.8e+ µm`, then press Enter.
Neither value should commit. After the journal contains the exact paste,
the test interrupts only the verified application child.

| Writer → reader | Original gap (mm) | Recovered gap (mm) | Rear radius (mm) |
| --- | ---: | ---: | ---: |
| Previous → upgraded | 48.62540776710226 | 48.93712567890123 | −50 |
| Upgraded → rolled back | 48.62540776710226 | 47.68712567890123 | −50 |

The [installed recovery check](../prototypes/workbench/installed_recovery.py)
compares the full saved model, original file identity and contents,
source association, raw text, cell and private journal permissions.
It checks the untitled copy has its own checkpoint before cancelling
the invalid text. Saving retires only the new checkpoint. The original
entry still has to match byte for byte.

## U126 · Read a row 200 draft with the other Mac probe

The [Mac pilot](../prototypes/workbench/macos/README.md#u126--read-a-checkpoint-from-the-other-build)
pairs the standard test executable and the private Foundation variant.
The first writes a valid 48.93712567890123 mm detector edit and a
rejected 0 mm draft. Interrupt that process after publication. Start
the other build in the same private home, restore the copy and cancel
the invalid edit. Save and reopen the valid lens. Reverse the roles
with a fresh source file and journal. The saved files must be identical
to the [canonical row 200 copy](../tools/long_prescription.py). Check
that neither executable changed and that each original checkpoint and
source file survived.

On Linux, two different native probes under Xvfb recovered the same
copy in both directions. Its SHA-256 was
`82d6ddc191971ee1a1d218543fae84af823c3543f23dc4321fa1f858942d3c08`.
Both [Mac probes](https://github.com/david-hoffman/meridian-optics/actions/runs/50699803019/job/156445802156)
produced that same copy in both directions on `a0e1f47`. Their executable
hashes differed. The regular bundles have no test commands and need
separate installation and recovery checks.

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

## U129 · When recovery cleanup fails after Save

You can see **Project saved** and a recovery warning together. The
workbench has saved the named project, but it could not confirm removal
of the old recovery copy. If you see that copy at the next launch,
compare it with the saved project before discarding it.

The journal distinguishes an empty session, a locked checkpoint and
a removed checkpoint awaiting directory sync. After unlinking the
file, a failed sync keeps the last state. The worker retries after
2 seconds, then 4 seconds, doubling up to 30 seconds. It checks the
identity and privacy of the directory and refuses a reused pathname,
including a dangling symbolic link. It never repeats the unlink on
that name. A new edit can publish a fresh checkpoint exclusively.
An orderly exit tries pending cleanup once more and reports any error
on standard error. Dropping the journal alone does no cleanup.

From the repository root, run the portable journal tests. On Linux,
add `strace` to the [X11 prerequisites](../prototypes/workbench/README.md)
and use the separate fault test.

```sh
cargo test --locked --offline -p meridian-project --lib recovery::tests
cd prototypes/workbench
cargo build --locked --offline
AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --recovery-sync-failure
```

The test traces only the disposable child's recovery directory. Expect
a successful sync on publication, two injected I/O errors during
cleanup and a successful retry. The warning must stay visible through
both failures. The project must match the model in the checkpoint
byte for byte, including the 48.62540776710226 mm detector gap. The
pre-fix build cleared the warning after one error with no second call.
The final successful system call cannot establish that a damaged device
has persisted previously failed writes.

## U130 · Which copy needs attention?

Read the project status and the recovery warning separately. The
project file and the background copy can have different outcomes.

| Warning | What to do |
| --- | --- |
| An older recovery copy may remain. Retrying cleanup. | If the project says **Project saved**, the save succeeded. Compare any older copy offered at startup before discarding it. |
| Recovery update unconfirmed. Retrying automatically. | Keep editing or save the project directly. The recovery copy might lack your latest changes. |
| Automatic recovery unavailable. Save changes manually. | Use Save or Save As. Automatic recovery cannot protect new edits in this session. |

Hover over a warning for its local error. Only the short summary
enters the separate live status. The worker identifies the operation
that actually failed, even if a newer edit has arrived. A successful
retry or a fresh checkpoint clears the warning.

On Debian 13 the [U129 test](#u129--when-recovery-cleanup-fails-after-save)
previously displayed “Save your work” beside “Project saved”. The
updated build showed the cleanup message at 1,280 × 820 and 510 × 570.
A separate fault on the first two checkpoint syncs left **Unsaved**
visible after the third sync succeeded. The named file stayed unchanged
until Save. A nonprivate directory produced the manual-save warning.

To check spoken output, follow the [private audio setup](screen-reader.md#u47--orca-speech-through-a-private-virtual-output)
with `strace` in the disposable Linux container. In `prototypes/workbench` run

```sh
bash smoke-orca.sh cleanup target/release/meridian-workbench
python3 -B check-orca.py cleanup "$capture"
```

Use the printed evidence directory for `capture`. With immediate
announcements Orca 48.1 ignored the second event as a duplicate.
A 200 ms delay also failed while the key events were being processed.
The visible warning now appears immediately and speech waits 600 ms.
A message that clears in that interval stays silent. Both full captures
completed the initial Save As, detector gap, Save and cleanup warning
in order. The two retries produced no extra utterance. The checker
also verifies the saved model and the four directory sync results.
This verifies synthesized playback. Listener review and VoiceOver
remain open under U23.

## U131 · Return to an unfinished edit

If you open **File → Recover a session…** during a rejected paste,
press Escape or click **Close** to return to the same entry. Select
all and copy without clicking in the editor. The text, error and
last valid plots should still agree. Choosing **Open a copy** gives
you a separate chance to keep editing before replacing an unsaved
project.

Run `AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --rapid-only`
from the built Linux workbench. The test opens the picker during
a rejected two-cell paste. It checks Escape at 1,280 × 820 and Close
at 510 × 570. Both paths must restore the focused entry and copy the
original tab, Unicode minus sign and incomplete exponent. The journal
bytes must remain unchanged. The same sequence continues through
cancelled, failed and successful Open.

The return request belongs to the original table. Disabled frames
during a dialog or load cannot consume it. Successfully restoring a
different project replaces that table. A separate Linux X11 trial
interrupted an edit of the first radius to 51.125 mm. Keeping the
current draft preserved the rejected paste. Confirming replacement
loaded 51.125 mm, cleared the old error and left the interrupted copy
untouched.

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

## U103 · Restore the last gap on row 200

Run the [native workbench check](../prototypes/workbench/macos/README.md)
on a Mac with a graphical session. For the Linux control run these
commands in an isolated environment with Xvfb and the workbench build
dependencies. Fetch the locked dependencies first if the cache is empty.

```sh
cd prototypes/workbench
xvfb-run -a -s '-screen 0 1560x980x24 -nolisten tcp' \
  dbus-run-session -- python3 -B macos/smoke.py --linux-control
```

After the ordinary walkthrough, two short-lived probe processes share
a new private home under the temporary working directory. The program
uses its normal platform recovery location. Only synthetic files enter
this test. The driver checks these steps.

1. Open the [200-row lens](long-prescription.md) and set the detector
   gap to 48.93712567890123 mm. All 128 rays should arrive with an
   RMS radius of 3.769 µm. Reject `0 mm` at the same cell.
2. Wait for both the visible diagnostic and a private published record
   with the expected source, canonical lens bytes, cell and rejected
   text. An earlier record containing just the valid edit is insufficient.
   Send SIGKILL only to this test child. Preserve the record.
3. Start a fresh window and activate the painted **Open a copy**
   button. Verify an unsaved copy with no path, the selected row, the
   rejected draft, its diagnostic, the last valid gap and the recomputed
   optical result. Escape cancels the draft.
4. Save as `Recovered copy.json` using the typed path. Reopen the file
   and quit. Require its bytes to match the committed design from the
   checkpoint. Check the source and original journal are unchanged and
   no second journal remains.

The first Debian 13 rerun found that the editor could finish loading
before the restored RMS label was visible. The probe now waits up to
five seconds for the matching result and row to appear together.
The full control and ten further interruption cycles passed. The
[stock and private Mac builds](https://github.com/david-hoffman/meridian-optics/actions/runs/50652843773/job/156298064959)
both restored the rejected draft, verified the copy and preserved the
input and journal. This probes the native window with app-local input
and real file I/O. It does not simulate a power loss,
exercise the system file chooser or test a schema change.

## U108 · Keep crash tests independent of file locks

A [Mac check](https://github.com/david-hoffman/meridian-optics/actions/runs/50655900796/job/156307652915)
on `f2062b2` found zero recoverable entries after the writer closed.
On Linux, parallel recovery and storage tests also intermittently
returned `WouldBlock` when restoring or discarding a draft. The files
were in different temporary directories.

A child process can briefly hold another thread's open file description
before exec closes it. An advisory lock can therefore outlive the last
close in the parent. To isolate this effect, both process-exit tests
take exclusive access to a test-only lock. Other recovery and storage
tests share access and still run in parallel, including the rename
stress test, concurrent saves and simultaneous writers. The application
continues to skip locked drafts. No retry or sleep was added to the
tests or the application.

Run this from the repository root. Both child exits must execute and
all 26 tests must pass on every iteration.

```sh
for run in $(seq 1 100); do
    cargo test --release --locked -p meridian-project --lib -- \
        --test-threads=20 recovery::tests:: storage::tests:: || exit 1
done
```

On Debian 13 the release test binary failed in 17 of 50 runs before
isolation. The diagnostic control excluding both process-exit tests
passed 50 of 50. With isolation, all 100 runs passed with both child
exits enabled. This implicates subprocess interference. The failing
Mac log did not identify the process holding the descriptor.

[Linux and macOS CI](https://github.com/david-hoffman/meridian-optics/pull/244)
passed both exit tests and the concurrent rename test on `e3b7015`.
