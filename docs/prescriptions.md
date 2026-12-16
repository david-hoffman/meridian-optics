# Trace and refocus a saved design

Run the following commands from a checkout with the [build prerequisites](../README.md).
Each analysis needs a new output directory whose parent already exists.

```sh
cargo run --locked -- validate examples/singlet.json
cargo run --locked -- analyze examples/singlet.json --out focus-run
cargo run --locked -- analyze focus-run/refocused.json --out check-focus
```

The first command writes a validated copy to standard output. Avoid redirecting
the output onto the input path because the shell truncates files before launch.
The second command traces 2,048 rays. Expect a 39.262813 µm RMS radius at
49.152542 mm behind the rear vertex. The final command verifies the exported
copy at 48.625408 mm. Both its current and minimum RMS should be 13.108176 µm.
These numbers come from the discrete pupil. The [independent comparison](validation.md)
explains the difference from the dense-pupil estimate.

Try editing a copy of [the example](../examples/singlet.json). Change the front
semi-diameter from 10 to 4 mm. The 10 mm beam now loses its outer annuli.
82 of the 128 equal-area rings pass, so the flux is 64.0625% versus the
continuous area ratio of 64%. Restore the original aperture, then reduce
the front radius to 8 mm. Validation identifies `row 1, shape.radius`.
A sphere of this radius cannot cover a 10 mm semi-diameter. Increase the
radius or reduce the aperture. No analysis is exported on validation failure.

## Prescription 1.0

Every field of the example is required. Version 1.0 accepts only its known
keys, tags and version numbers. Files are UTF-8 JSON. A validated copy
preserves binary64 values, identifiers, source, units and weights. Formatting
and member order can change. Both source and formatted files must fit 8 MiB.

| Field | Meaning and supported limits |
| --- | --- |
| `schema`, `name`, `source` | Integer major 1 and minor 0. Nonempty project name and origin. The example is synthetic. |
| `coordinates` | `right_handed_positive_z`. Light starts in air at n = 1. The first vertex sets z = 0. |
| `units` | Length in `m`, `mm` or `um`. Wavelength in `m`, `um` or `nm`. All computation uses metres. |
| `object` | `collimated_on_axis` with a positive beam diameter and a launch plane before every optical cap. |
| `wavelengths` | One or more positive values and relative weights with finite sum. Constant indices give identical geometric paths and normalized metrics for every line. |
| `surfaces` | 1 to 4,096 ordered interfaces. Unique IDs of 1–64 ASCII letters, digits, underscores or hyphens, starting with a letter. Row numbers start at 1. |
| `shape` | `{"kind":"plane"}` or `{"kind":"sphere","radius":50}`. Positive places the center toward +z. Radius magnitude must cover the positive clear semi-diameter. |
| `medium` and `gap` | Positive `constant` index and positive axial vertex spacing **after** the interface. Caps must stay separated across their common apertures. |
| `stop` | Stable ID of a limiting interface. All apertures are tested. The user specifies the illuminated beam directly. A stop designation alone does not aim rays. |
| `sensor` | Unbounded plane with its own unique ID. The last gap is measured from the rear vertex. The sensor must clear every cap, including the unsampled rim. |
| `analysis` | `equal_area`, one or more rings, at least three azimuths and at most 1,048,576 launches. |

## Reading an export

Use a bundle only after a successful command and a complete, readable
`summary.json`. Interruptions can leave a partial directory. Export writes
only into a newly created directory. Keep the original project for editing.

* `prescription.json` is the exact validated input in source units. If a
  unique forward minimum clears the optics, `refocused.json` changes only
  the final gap. The original bundle's ray coordinates still refer to its
  original plane.
* `summary.json` gives the job revision, CPU precision, [first-order data](first-order.md),
  [weighted spot data](spot.md), sampling, units, total and transmitted weights,
  and first failures by surface. The CLI starts a fresh document at revision 1.
  Use the included prescription to identify the design. Afocal focal data,
  undefined spots and unavailable optima are JSON null.
* `rays.csv` has one row per launch, ordered by zero-based ring then azimuth.
  Units are metres and unit direction cosines. Launch direction is +z. A failed
  ray retains its ID, weight, launch, reason and first failing surface ID.
  Its missing exit and detector coordinates are empty.
* `paths.csv` gives the [ordered interface hits](batch.md) for each ray.
  z is absolute from the first vertex. A clip, grazing hit or total internal
  reflection has a terminal point without outgoing direction. A miss has no
  hit. A large bundle can occupy significant disk space, proportional to
  launches times surfaces. Reduce sampling for initial diagnostics.

The engine follows forward transmission only. No Fresnel loss, absorption,
diffraction, polarization or manufacturing uncertainty enters these values.
