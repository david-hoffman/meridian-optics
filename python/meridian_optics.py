"""Ordered SI ray batches through the Meridian Optics command line."""

import json
import subprocess


class MeridianError(RuntimeError):
    """The CLI rejected the request or returned an incompatible report."""


def _array(values):
    # Convert array-library scalars to JSON-compatible Python numbers.
    return values.tolist() if hasattr(values, "tolist") else list(values)


def trace_batch(
    project, positions_m, directions, *, line=0, ids=None, executable="meridian"
):
    """Trace N incident rays at one zero-based spectral line.

    Supply two arrays of N triples in x, y, z order. Positions are in metres.
    Supply N unsigned integer IDs or use 0 through N−1. Repeated IDs are valid.
    Each result array retains input order. Failed slots contain a status and
    surface ID with None for coordinates. See docs/python.md for the contract.
    """
    positions = [_array(row) for row in positions_m]
    request = {
        "line": line,
        "ids": list(range(len(positions))) if ids is None else _array(ids),
        "positions_m": positions,
        "directions": [_array(row) for row in directions],
    }
    response = subprocess.run(
        [executable, "trace-batch", project],
        input=json.dumps(request, allow_nan=False, separators=(",", ":")).encode(),
        capture_output=True,
    )
    if response.returncode:
        raise MeridianError(
            response.stderr.decode(errors="replace").strip()
            or f"CLI exit {response.returncode}"
        )
    try:
        report = json.loads(response.stdout)
    except ValueError as error:
        raise MeridianError("Invalid Meridian response") from error
    if (
        not isinstance(report, dict)
        or report.get("format") != "meridian-batch-1"
        or report.get("line") != line
        or report.get("ids") != request["ids"]
        or any(
            not isinstance(report.get(key), list) or len(report[key]) != len(positions)
            for key in (
                "status",
                "failed_surface",
                "exit_m",
                "exit_direction",
                "sensor_m",
            )
        )
    ):
        raise MeridianError("CLI result does not match the requested batch")
    return report
