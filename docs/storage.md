# Local project files

Use `meridian_project::storage::ProjectFile` on Linux and macOS with
a private, writable project directory. Projects use the same validated
[JSON prescriptions](prescriptions.md) as the command line. File operations
are synchronous. Submit them away from the user interface on slow disks.

## Saving a design

1. Open a regular file with `ProjectFile::open(path, revision)`. Keep
   the returned file handle with its document. Opening has an 8 MiB limit.
   Unknown versions and malformed prescriptions fail without modifying
   the input. Versions 1.0 and 1.1 open directly without migration.
2. Resolve any [draft](editing.md) before saving. For an example or a
   separate copy, use `ProjectFile::create(path, design)`. Choose a new
   path. A collision with a file, directory or link fails. If another
   application already saved there, select a different path.
3. For subsequent explicit saves use `file.save(design)`. Successful
   replacement returns the path of the backup. An exact byte match
   requires no replacement. After a [folder sync error](#u123--when-a-save-needs-confirmation)
   an identical save retries the pending sync. If the file’s contents
   or identity changed on disk, reopen it or save under a new name. Keep unsaved edits
   visible through any error, including a directory sync warning.
4. For a crash checkpoint, use `file.recoverable_copy(design)`. It
   returns a self-contained sibling with a UTC Unix nanosecond timestamp,
   process ID and sequence number in its name. Open a chosen recovery
   copy as a separate document, inspect it and use Save As. A recovery
   file never triggers an overwrite at startup.

The files named `*.meridian-backup-*.json` contain the exact previous
source bytes, including spacing and line endings. The files named
`*.meridian-recovery-*.json` contain the validated working revision.
Base names longer than 128 bytes use a short `project` prefix. Both
forms are ordinary projects. Keep these copies private. They accumulate
until explicitly removed. The [desktop session journal](recovery.md)
separately discovers interrupted edits, including those in untitled documents.

An opened handle records the [project version](project-versions.md).
Use a new file for a design of a different version. Replacing a 1.0
file with 1.1 or the reverse can change which rays enter the pupil.

## Guarantees and limits

Each operation writes a private sibling with mode 0600, flushes the file,
reads the bytes back and revalidates the design. Save As publishes with
one exclusive hard link. Replacement takes a nonblocking advisory lock
on the original, saves an independent backup, rechecks the files and
permissions, then renames the sibling over the original. Both paths sync
the containing directory. A directory-sync error **after** publication
means the new name may already be visible. Follow the guidance below
for the specific file that was published.
A process killed during a write can leave a hidden `.meridian-*.tmp` file.
Those files may be incomplete. Recovery uses published JSON copies only.

This protocol targets cooperative local writers and local filesystems
with advisory locking, hard links, atomic same-directory rename and
directory sync. The file must be writable for an in-place save.
Replacement intentionally creates a private new inode and does not
preserve group sharing, ACLs, extended attributes or hard-link aliases.
Use Save As when those properties matter. The last identity check and
rename are separate system calls. A noncooperating writer or directory
change in between can still race. Network mounts, untrusted shared
directories and power-loss durability on a specific device await separate
qualification.

## Repeat the checks

Run `cargo test --locked -p meridian-project storage:: --lib`. The suite
checks both file versions, exclusive creation races, interrupted saves,
tampered backups and staging files, symlink refusal, long names and stale
sessions. A separate Linux review killed a process before rename and
observed 95,348 complete reads during 50 replacements. This tests process
interruption and atomic visibility on that filesystem. It cannot certify
physical power loss.

## U104 · Exit just before replacing the project

Use a private directory. From the repository root run

```sh
cargo test --offline --locked --release -p meridian-project --lib \
  storage::tests::abrupt_replace_exit_keeps_both_schemas_and_allows_retry -- --exact
```

The test writes the supplied singlet and achromat separately with CRLF
line endings. A child opens the selected project and adds 0.25 mm to
the last gap. After the normal file and backup sync operations, the
existing pre-publication hook exits with code 73. The child skips Rust
destructors before the final verification and rename.

Check the same original inode and the unchanged bytes in the original
and backup. The unpublished sibling has mode 0600 and contains the
first edit. Opening the selected JSON again must return the original.
Retry with a **different** change of 0.5 mm. Reopening must now show
that second edit. Both backup files must contain the original bytes.
The abandoned stage must still contain only the first edit. A successful
retry also checks that the previous process released the lock.

Both schema versions passed on Debian 13 and in
[Linux and macOS CI](https://github.com/david-hoffman/meridian-optics/pull/244).
This covers one interruption
point on a local filesystem. It cannot establish power-loss durability
or replay of in-flight filesystem operations.

## U123 · When a save needs confirmation

If you see **Project replaced. Folder sync failed**, the new bytes
already reached the project name. The folder update could not be
confirmed. Keep the project open. Use **Save** again to check the
same file and retry the sync, or **Save As** to write a fresh copy.
If another program has changed or replaced the file, choose a new
name. Check the copy before closing the original window.

![The 510-pixel window shows Unsaved, the 48.625408 mm gap and the options to retry Save or use Save As.](screenshots/unconfirmed-save.png)

**Unsaved** stays visible even if you undo the edit. The displayed
lens may now differ from the file you just wrote. Saving that earlier
lens makes a new replacement with its own backup. A successful save
establishes a new baseline for Undo and [recovery](recovery.md).

| File report | What reached disk | What to do |
| --- | --- | --- |
| `Save · backup-sync` | The backup name exists. This attempt stopped before replacing the project. | Check the disk and retry the save. |
| `Save · replacement-sync` | The edited project replaced the original. | Verify the current lens and retry Save. An identical retry checks the file identity and bytes before syncing the folder. |
| `Save As · new-file-sync` or `Recovery copy · new-file-sync` | A new file was published. The active file binding is unchanged. | Verify the new file separately. Choose an unused path for another Save As. |

The [storage tests](../crates/meridian-project/src/storage.rs) fail a
specified directory sync on the test thread. Both project formats must
retain the exact pre-save bytes in the backup. A persistent error must
prevent success. An unchanged retry must leave the existing backup and
file identity alone. After confirmation a further identical save needs
no sync. A changed file or an identical copy on a different inode must
be rejected before resync.

To repeat the desktop check on Linux, open a disposable copy of the
singlet in a private folder. Put the recovery profile elsewhere. Launch
the workbench under `strace` with these options and an absolute folder
path. The filter targets folder syncs on this test path only.

```sh
strace -f -yy -P "$project_folder" -e trace=fsync \
  -e inject=fsync:error=EIO:when=2+ "$workbench"
```

Apply **Best RMS** and save. The first folder sync is for the backup.
The second must fail after the rename. Check that the disk gap is
48.62540776710226 mm and the backup contains the original. Repeat Save
and check for another failed sync. Undo must restore 49.152542372881356 mm
in the editor and its next checkpoint. Opening another file must ask
before discarding the edit. In a fresh trial with `when=2`, the third
sync succeeds and Save can confirm the revision. With `when=1`, the
backup sync fails and the project must remain untouched. These checks
exercise application behavior after an I/O error. They cannot certify
power-loss durability or a failing device.

## U110 · Share a file error

After a failed Open, Save, Save As or recovery copy, open **File**.
The bottom of the menu previews the entire support report. Review it
and use **Copy file report** if you want it on the clipboard. Paste it
in a support issue with a short description of what you were trying
to do. Use synthetic examples. Keep your project, recovery journal,
full error message and screenshots of private designs out of public
issues.

![The File menu shows the report for a missing synthetic project and the focused Copy file report button.](screenshots/file-report.png)

Only the application version, platform, operation and fixed category
are included. The worker sends local error text separately. Reports
cannot contain arbitrary error text, file names, paths, draft values,
prescriptions or panic payloads. The app keeps one report in memory.
The next file operation replaces it on failure or clears it on success.
Resetting the file session or closing the app also discards it. The
system clipboard and any clipboard manager can retain an explicit copy.

This covers the project file worker. Native dialog errors, automatic
checkpoints, study exports, trace errors and application crashes are
outside this report. A category such as `file-error` can have several
causes. There is no automatic upload or persistent error log.

From `prototypes/workbench`, run the following checks.

```sh
cargo test --locked --offline files::tests::
cargo test --locked --offline file_report_requires_explicit_copy
```

For a desktop check, open a nonexistent synthetic path with
**File → Open by path**. Put a marker on the clipboard, open **File**
and confirm the marker remains. Inspect the preview, focus **Copy file
report** with Tab and press Enter. Compare the copied text with the
preview. Repeat by clicking the button. Then open a valid singlet
and check that the old report is gone. Linux X11 at 510 × 570 passed
both copy routes for a missing file. The worker tests also cover a
bad prescription, a write collision, permission failure, interruption,
a stopped worker and a successful retry.

## U134 · Exit just after replacing the project

After a crash during Save, the selected project can be newer than
the recovery copy. Open the project separately and compare the last
gap. Save any recovered edits under a fresh name before discarding
a checkpoint. Keep the backup if you want the exact original file.

Run the before and after cases together from the repository root.

```sh
cargo test --offline --locked -p meridian-project --lib abrupt_
```

For each of the singlet and achromat, the new child records a checkpoint
with an extra 0.125 mm at the detector. It then saves a 0.25 mm increase
over the original and exits with code 74 just before the second folder
sync. The backup has already synced and the rename has completed.

On Debian 13 the project had the full 0.25 mm edit. The old handle could
no longer save. Recovery reported a changed source and restored the
0.125 mm edit separately. Save As refused to overwrite the project.
Reopening and saving the identical lens made no additional backup.
Adding another 0.5 mm created a backup of the 0.25 mm edit, leaving
the CRLF original backup and earlier checkpoint intact.

The operating system kept running. The new handle has no record of
the interrupted folder sync. An unchanged save after reopening does
not retry that sync or prove durability after power loss.

### Installed Linux trial

A [private Debian 13 pilot](debian-pilot.md) repeated U134 in the
installed workbench after upgrade and again after rollback. The two
local debug builds used the U134 tree from #323 and the application
sources from #325. Both package archives reproduced byte for byte.
The distribution hold remains in place.

To repeat the interruption use a new disposable profile and project
directory at each phase, outside the package root. Use only the
synthetic [singlet](../examples/singlet.json). Check the installed
executable digest and the running process image as in the pilot.

1. Start the installed process on a private X11 display under
   `strace -D -f -yy -P "$project_folder" -e trace=fsync -e inject=fsync:error=EIO:signal=SIGKILL:when=2`.
   Supply its absolute executable path as the last argument. The
   filter must name the existing test folder. Keep the recovery
   directory separate.
2. Open the singlet, apply Best RMS and wait for the completed
   checkpoint with gap 48.62540776710226 mm. Record its bytes.
   Set mode 0500 on **only that test profile’s recovery directory**
   to keep the checkpoint from advancing.
3. Set the detector gap to 48 mm, press Enter and Save. Confirm the
   backup folder sync returned zero and the second call was interrupted
   by SIGKILL. The second call may be marked unfinished. Restore mode
   0700 on the test recovery directory before relaunch.
4. Confirm the backup matches the original and the project holds
   48 mm. Start normally. Check **Source changed on disk** and choose
   **Open a copy**. Save it to a new path and confirm 48.62540776710226 mm.
   Check the first checkpoint, backup and project again.

Both installed trials restored 13.108 µm RMS. AT-SPI exposed the changed
source, copy action, saved status and RMS. The known AT-SPI cache
warnings recurred. The observations establish the labels available
to assistive software. A listener still needs to check speech.
After purge all eight files across the two interruptions remained
byte-identical, including the checkpoints. This local driver extended
the pilot during the trial. The stock pilot runs its normal launch and
focus checks. A clean OS, physical input and macOS installation remain
separate qualifications.
