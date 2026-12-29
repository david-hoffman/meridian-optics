"""Regenerate the standalone M4 example through the same CLI used by a designer."""

import argparse
import json
import math
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "Quality.html"


def unpack(html):
    before, body = html.split('<script id="data" type="application/json">', 1)
    data, after = body.split("</script>", 1)
    return before, after, json.loads(data)


def matches(a, b, quantity=""):
    if type(a) is not type(b):
        return False
    if isinstance(a, list):
        return len(a) == len(b) and all(matches(x, y, quantity) for x, y in zip(a, b))
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(matches(a[k], b[k], k) for k in a)
    if isinstance(a, float):
        # Accommodate host math-library rounding in phase and Fourier sums.
        # Compare density in µm⁻² and prescription coordinates in file units.
        if quantity == "psf_per_m2":
            a, b = a * 1e-12, b * 1e-12
        floor = (
            1e-9
            if quantity in ("waves", "piston", "defocus", "without_piston", "residual")
            else 1e-12
        )
        return math.isclose(a, b, rel_tol=1e-10, abs_tol=floor)
    return a == b


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        report = Path(tmp) / "quality.html"
        subprocess.run(
            [
                "cargo",
                "run",
                "-q",
                "--release",
                "--locked",
                "--",
                "quality",
                "examples/achromat.json",
                "--report",
                report,
            ],
            check=True,
            cwd=ROOT,
            stdout=subprocess.DEVNULL,
        )
        if args.check:
            fresh = unpack(report.read_text(encoding="utf-8"))
            old = unpack(OUTPUT.read_text(encoding="utf-8"))
            if fresh[:2] != old[:2] or not matches(fresh[2], old[2]):
                raise SystemExit("Stale Quality.html. Run make preview.")
        else:
            OUTPUT.write_bytes(report.read_bytes())


if __name__ == "__main__":
    main()
