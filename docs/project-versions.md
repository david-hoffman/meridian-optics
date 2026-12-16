# Saving projects across versions

Meridian reads both supported [prescription formats](prescriptions.md)
directly. Opening, editing and saving a 1.0 project keeps it at 1.0. There
is no automatic upgrade or downgrade. The CLI validates and analyzes both
formats. The workbench edits 1.0 projects. For 1.1, choose
[File → Imaging study](imaging-study.md) to inspect a read-only project
or use the CLI for exports.

| Operation | Result |
| --- | --- |
| Open a valid 1.0 or 1.1 file with `ProjectFile::open` | The file handle records the original schema major and minor. Opening leaves the source untouched. |
| Save edits using the same schema | The [local save protocol](storage.md) applies. A replacement keeps a byte-for-byte backup, including the original spacing and line endings. An exact byte match needs no replacement. |
| Save a different schema through that handle | Both directions fail before staging, locking or publishing. The original bytes and file identity remain unchanged. The diagnostic names both versions. |
| Write a named recovery copy | The copy must match the open file's schema. The separate [session journal](recovery.md) has its own record format. |
| Use Save As with a validated design | `ProjectFile::create` writes to a new path, keeping the design's schema and establishing a separate handle. Existing destinations are refused. |
| Open an unknown version or a file with a mismatched version tag | Validation fails. Leave the input intact and open it with a reader supporting its actual schema. |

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
conversion. An explicit future migration must account for pupil sampling,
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
