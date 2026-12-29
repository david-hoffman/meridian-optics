"""Build and check the M5 offline example from a fresh CLI study."""

import argparse
import json
import math
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from quality_report import unpack

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "Design.html"


def equivalent(old, new, key=""):
    """Allow host rounding in the local fit, keeping the experiment fixed."""
    if type(old) is not type(new):
        return False
    if isinstance(old, dict):
        return old.keys() == new.keys() and all(
            equivalent(old[k], new[k], k) for k in old
        )
    if isinstance(old, list):
        return len(old) == len(new) and all(
            equivalent(a, b, key) for a, b in zip(old, new)
        )
    if isinstance(old, float):
        # Well below the 0.001 µm sampling budget and 0.04 mm radius errors.
        # A 0.001 change in index sensitivity moves RMS by only 2e-7 µm
        # across the full ±0.0002 range. Draws, counts and limits are exact.
        if key in ("offsets", "step", "wilson95", "yield_fraction"):
            return old == new
        if key in ("coarse", "fine"):
            return math.isclose(old, new, abs_tol=1e-3)
        return math.isclose(old, new, rel_tol=1e-9, abs_tol=1e-5)
    return old == new


def check(html):
    old_start, old_end, old = unpack(OUTPUT.read_text(encoding="utf-8"))
    start, end, new = unpack(html)
    if (old_start, old_end) != (start, end):
        raise ValueError("stale template")
    for k in ("format", "original", "plan", "tolerance_plan"):
        if old[k] != new[k]:
            raise ValueError(f"changed {k}")
    # Check the retained trajectory and the final design separately. A
    # near-stationary step may be accepted on only one host.
    for record in (old, new):
        report = record["optimization"]
        merit = report["initial"]["merit"]
        for step in report["history"]:
            if step["merit"] > merit or step["accepted"] != (step["merit"] < merit):
                raise ValueError("inconsistent step decision")
            merit = step["merit"]
        if merit != report["best"]["merit"] or merit >= report["initial"]["merit"]:
            raise ValueError("unexpected terminal merit")
        for k in ("evaluations", "history", "status"):
            del report[k]
        del report["best"]["revision"]
    for k in ("optimization", "candidate", "tolerance"):
        if not equivalent(old[k], new[k]):
            raise ValueError(f"changed {k}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        out = Path(tmp) / "study"
        subprocess.run(
            [
                "cargo",
                "run",
                "-q",
                "--locked",
                "--release",
                "--",
                "optimize",
                "examples/achromat.json",
                "examples/design/optimize.json",
                "--tolerance",
                "examples/design/tolerance.json",
                "--out",
                out,
            ],
            cwd=ROOT,
            check=True,
            stdout=subprocess.DEVNULL,
        )
        html = (out / "report.html").read_text(encoding="utf-8")
        if unpack(html)[2] != json.loads((out / "results.json").read_bytes()):
            raise SystemExit("Report and calculation disagree")
        if args.check:
            try:
                check(html)
            except ValueError as error:
                raise SystemExit(
                    f"Review Design.html ({error}) and run make preview."
                ) from None
        else:
            OUTPUT.write_text(html, encoding="utf-8")


if __name__ == "__main__":
    main()
