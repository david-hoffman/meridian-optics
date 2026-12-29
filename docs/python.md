# Trace ray batches from Python

Use the optional Python client to send explicit [CPU ray batches](batch.md)
through either a 1.0 or 1.1 project. It calls the local CLI once per batch.
The CLI loads the saved surfaces and glass data and traces at the selected
wavelength. The caller supplies incident rays in air. To use the saved
field angles, stop aiming and pupil sampling instead, run
[`meridian analyze`](prescriptions.md).

## Install from source

Run these commands from the repository root with the [Rust build
prerequisites](../README.md#build-from-source), Python 3.10+ and its venv
and pip modules. Keep the CLI and client on the same revision.

```sh
cargo build --release --locked
python3 -m venv target/automation
. target/automation/bin/activate
python -m pip install --no-index --no-deps ./python
```

Pip builds and installs a local pure Python wheel offline. It contains
one module, metadata and the MIT license. The Rust executable stays
separate. No third-party Python packages are required at runtime.

## Pass a marginal ray, a clipped ray and an axial ray

Run this from the same directory with the virtual environment active.

```python
from meridian_optics import trace_batch

result = trace_batch(
    "examples/singlet.json",
    positions_m=[[0, 0.005, -0.001], [0, 0.012, -0.001], [0, 0, -0.001]],
    directions=[[0, 0, 1]] * 3,
    ids=[9, 4, 9],
    line=0,
    executable="target/release/meridian",
)
for ray, status, xy in zip(result["ids"], result["status"], result["sensor_m"]):
    print(ray, status, None if xy is None else xy[1] * 1e6)
```

Expect the first ray to reach y ≈ −78.975 µm. The second clips at
`front` and has no exit or detector hit. The third reaches y = 0 µm.
Repeated IDs preserve their input slots. The equivalent CLI call is

```sh
target/release/meridian trace-batch examples/singlet.json <<'JSON'
{
  "line": 0,
  "ids": [9, 4, 9],
  "positions_m": [[0, 0.005, -0.001], [0, 0.012, -0.001], [0, 0, -0.001]],
  "directions": [[0, 0, 1], [0, 0, 1], [0, 0, 1]]
}
JSON
```

## Batch contract

- Supply 1–65,536 rows and at most 8 MiB of request JSON. Each
  position and direction is a finite x, y, z triple. Lengths are
  **metres** regardless of the project's file units. Directions are
  dimensionless and normalized by the tracer. A nonpositive z direction
  gives `invalid_input` at the first surface.
- The CLI requires all four keys. In Python, IDs default to 0 through
  N−1, `line` defaults to 0, and `executable` defaults to `meridian` on
  PATH. IDs are unsigned 64-bit integers. Line indices follow saved order
  starting at zero. For the achromat, 0, 1 and 2 select F, d and C.
- The result is a dictionary with format `meridian-batch-1`,
  `line`, `wavelength_m` and `detector_z_m`. Arrays `ids`, `status`,
  `failed_surface`, `exit_m` (xyz), `exit_direction` (xyz) and
  `sensor_m` (xy) all retain the same N slots. A failed ray has a
  surface ID and null vectors (`None` in Python). A transmitted ray has
  a null failure ID.
- Bad geometry, unknown lines, mismatched shapes and projection errors
  fail the entire invocation. The CLI exits with a diagnostic on stderr.
  Python raises `MeridianError` on CLI failure and `ValueError` when
  encoding nonfinite floats. Treat only a successful call as a result.

Run `python3 -B tools/test_python_wheel.py -v` after the Rust build.
A fresh environment builds and installs the wheel without a package
index. The checks reverse 2,048 incident rays from a singlet export with
a 4 mm rear aperture, including all 656 clips. Positions, directions,
statuses, failure surfaces and detector hits must match exactly on the
same host. Additional tests compare skew rays on all three achromat
lines and verify malformed requests. The [release replay](release-report.md) checks every explicit launch in the independent detector archive.
