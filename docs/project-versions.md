# Saving projects across versions

Meridian reads both supported [prescription formats](prescriptions.md)
directly. Opening, editing and saving a 1.0 project keeps it at 1.0. There
is no automatic upgrade or downgrade. The CLI validates and analyzes both
formats. The workbench edits 1.0 projects. For 1.1, choose
[File → Crown and achromat examples → Open…](imaging-study.md) to inspect a read-only project
or use the CLI for exports.

| Operation | Result |
| --- | --- |
| Open a valid 1.0 or 1.1 file with `ProjectFile::open` | The file handle records the original schema major and minor. Opening leaves the source untouched. |
| Save edits using the same schema | The [local save protocol](storage.md) applies. A replacement keeps a byte-for-byte backup, including the original spacing and line endings. An exact byte match needs no replacement. |
| Save a different schema through that handle | Both directions fail before staging, locking or publishing. The original bytes and file identity remain unchanged. The diagnostic names both versions. |
| Write a named recovery copy | The copy must match the open file's schema. The separate [session journal](recovery.md) has its own record format. |
| Use Save As with a validated design | `ProjectFile::create` writes to a new path, keeping the design's schema and establishing a separate handle. Existing destinations are refused. |
| Open an unknown version or a file with a mismatched version tag | Validation fails. Leave the input intact and open it with a reader supporting its actual schema. |

For an installed check, follow [which file Save replaces](installed-singlet.md#u03--which-file-does-save-replace)
after a failed Open and a refused Save As.

## R02 · Migrate with an exact backup

To use a compatible 1.0 prescription in the imaging workspace on Linux
or macOS, choose a new directory under a private, writable local folder.
From the repository root run

```sh
cargo run --locked -- migrate examples/singlet.json --out singlet-study
cmp examples/singlet.json singlet-study/backup.json
cargo run --locked -- analyze singlet-study/project.json --out singlet-results
cargo run --locked -- migrate examples/blank.json --out blank-study
```

Open `project.json` in **Imaging study**. Both examples keep the original
2,048 area rays and their spot results. To return to editing, open the
original 1.0 prescription or its independent `backup.json`. The latter
preserves the exact bytes read at Open, including spacing and line endings.
A concurrent change after Open stays in the source file. The migration
uses a single snapshot for both outputs.

This command applies the same [pupil and ray checks](#u80--create-a-checked-study-copy)
as `study-copy`. It creates a private directory only after verification,
then publishes the backup before the new study through the
[local file protocol](storage.md). Existing destinations and source file
symlinks are refused. An interruption or storage error can leave a partial
directory. Keep the original, verify both outputs and choose a new
directory for a retry.

### Compatibility policy

- Readers accept the exact 1.0 and 1.1 schemas. Keep a 1.0 file as-is
  when its beam or stop prevents verified migration. No migration is
  needed for 1.1. A change of version always requires a separate file.
- Unknown versions, extra keys, duplicate fields, invalid optical data
  and corrupt JSON fail validation. Keep an untouched copy when a newer
  reader is required. Editing a version tag alone can change the physics.
- Each UTF-8 prescription must fit 8 MiB before and after formatting.
  Both versions support 1–4,096 interfaces and at most 1,048,576 area
  samples in total. Version 1.1 also limits field and wavelength pairs
  to 4,096 and spectral surface entries to 1,048,576. See the
  [full limits and units](prescriptions.md). Saved views, analysis
  bundles and recovery journals have separate formats.
- Run `cargo test --locked -p meridian-cli --test migrate` to verify
  reopening both supplied legacy examples, byte preservation, private
  permissions, collision refusal and corrupt or incompatible inputs.

## U80 · Create a checked study copy

For an unsaved edit, use [File → Study this lens](imaging-study.md#study-this-lens)
to check a copy in memory. Exporting that study leaves the editable
1.0 project and its save destination intact.

For the CLI, choose an unused file name under a local directory.
Keep the original editable project. From the repository root run

```sh
cargo run --locked -- study-copy examples/singlet.json --out study-lens.json
cargo run --locked -- analyze study-lens.json --out study-results
```

In the workbench, open **File → Crown and achromat examples → Open…** and choose
`study-lens.json`. The detector receives 2,048 rays. The on-axis
geometric RMS radius is **39.263 µm**. This constant-index singlet
has no catalog glass to substitute. **Back to editor** returns to the
previous editable project, including unsaved changes.

![Single-field study of the copied singlet with all 2048 detector hits](screenshots/study-copy.png)

The command accepts a version 1.0 prescription with one wavelength,
the stop at the first surface and a beam that fits its aperture.
It checks overfill both in the file units and after SI conversion.
The v1.1 copy keeps the units, line and weight, source, launch plane,
geometry, detector and sampling. It sets the object to infinite fields
with one 0° field of weight 1 and uses reference line 0. The
[local file transaction](storage.md) creates a separate prescription.
It refuses an existing target, including an alias of the source.
Treat a directory sync warning as a reason to reopen and verify the file.

For a parallel axial beam, the transverse coordinates stay fixed until
the first interface. Targeting the first stop therefore preserves each
area ray. Before publication `Design::verified_study_copy` runs both
CPU analyses. It compares the ordered launch IDs, coordinates, directions,
conditional weights, physical outcomes and detector intercepts by exact
numerical equality. It also compares the conditional spot at the
original detector and the optional best spot. The field summary uses
normalized weights and its rounded flux can differ in the last bit.
The added chief and 21 fan rays have zero weight and no 1.0 counterpart.

Downstream clipping can be valid. With only the rear semi-diameter
reduced to 4 mm, 87 of the 128 equal-area rings pass, giving 1,392
transmitted rays and **21.840892 µm** RMS. The [independent scalar
check](#independent-verification) tests the calculated rear height
against that aperture. The CLI regression compares all 4,096 area
records across the two examples, including reasons for rejection.

A later stop, multiple wavelengths, total loss of the beam, unresolved
area rays, failed numerical calculations or a discrepancy prevent a
copy. An afocal design can have a valid current spot without a unique
best gap. This operation offers no general migration or downgrade.

## U03 · Interrupt a checked study copy

Run `cargo test --locked -p meridian-project --lib abrupt_exit_after_study_copy`.
The [storage test](../crates/meridian-project/src/storage.rs) starts a
child with a saved 1.0 lens, a separate +0.125 mm detector edit and the
unfinished beam diameter `8.2e+ µm`. The child publishes a verified 1.1
copy of the **saved** lens and exits just before syncing the directory.

After that exit the parent opens the complete study and checks that a
second creation at the same path fails. The original retains its inode
and CRLF bytes. Recovery still offers the gap edit and the exact unfinished
text. Saving the valid edit backs up the original and leaves the study
unchanged. This covers a process exit with the filesystem still running.
Device power loss remains outside the test.

## Why the version matters

In 1.0, the specified diameter illuminates a uniform disk of parallel
rays at the launch plane. The stop ID identifies an interface and all
apertures can clip rays. In 1.1, the diameter describes the projected
disk at the named stop. Each field and wavelength aims through that disk.
An optical surface before the stop can change the relation between the
two disks. Removing imaging settings loses field angles, field weights and the
reference line. A 1.0 file also cannot represent dispersive glass media.

For a numerical check, start with [the singlet](../examples/singlet.json).
Keep its 10 mm beam, 128 rings, 16 azimuths and original detector gap.
For each configuration compare the original 1.0 analysis with a separate
1.1 test input. Change the latter's minor to 1, use
`object.kind = "infinite_fields"`, and set `imaging` to
`{"fields":[{"angle_deg":0,"weight":1}],"reference_line":0}`. Run
`meridian analyze` on each input in a fresh output directory. Compare the
geometric RMS radii about the centroid at the saved detector.

| Singlet configuration | 1.0 | 1.1 |
| --- | --- | --- |
| Stop at `front` | 39.262813 µm | 39.262813 µm |
| Change only the stop to `rear` | 39.262813 µm | 43.172442 µm |
| Stop at `front`, front semi-diameter 4 mm | 1,312 of 2,048 rays pass | Rejected because the beam overfills the stop |

The first case agrees because there is no powered interface upstream of
the stop. Matching that example alone does not establish a general
conversion. A broader migration would need to account for pupil sampling,
the choice of field and reference line, spectral data, weights and the
different request limits. Keep the original design available for comparison.

## Independent verification

Run `python3 tools/version_reference.py` from the repository root. This
[70-digit scalar check](../tools/version_reference.py) uses rotational
symmetry, exact spherical sag and signed Snell angles. For radius R, let
s(h) = R − √(R² − h²). Given front height a, rear height b and internal
angle u, the second cap satisfies

    b − a = (5 mm − s(a) − s(b)) tan u
    u = asin(a / (1.5 R)) − asin(a / R).

The reference fixes a or b to 5 √((k + ½) / 128) mm and iterates the
other height to a residual below 10⁻⁶⁵ mm. It applies Snell at the rear
cap and propagates to the same saved detector. Symmetry gives zero
centroid. The outermost rear-stop sample at 4.990225 mm launches at
5.144687 mm. Direct CLI results on Debian agreed with all five valid
cases within 1.1 × 10⁻¹² µm. The [integration test](../tools/test_versions.py)
allows 10⁻⁸ µm absolute error on this specific example, consistent with the
precision of the existing singlet checks. Counts must match exactly. Neither
the solver residual nor this tolerance describes physical lens accuracy.

## Storage regression checks

Run `cargo test --locked -p meridian-project storage::tests --lib` on Linux
or macOS. The checks exercise both save directions, independent Save As
handles, same-version edits, fresh recovery copies, exact backups, future
versions and incompatible version tags. They use temporary directories.
