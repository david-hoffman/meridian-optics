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
   requires no replacement. A file whose bytes or identity changed on
   disk must be reopened or saved under a new name. Keep unsaved edits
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
means the new name may already be visible. Reopen and verify the file.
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
