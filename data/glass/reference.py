"""Reproduce the glass fixtures with Decimal. Optionally verify original source bytes."""
import argparse
import csv
from decimal import Decimal, getcontext
import hashlib
from pathlib import Path


def verify(row, source):
    # The hash identifies the complete upstream YAML, including unused properties.
    raw = (source / "database/data/specs/schott/optical" / (row["name"] + ".yml")).read_bytes()
    if hashlib.sha256(raw).hexdigest() != row["source_sha256"]:
        raise ValueError(f"Upstream content changed for {row['name']}")
    # Match the fixed, reviewed layout only. This is not a general YAML parser.
    lines = [s.strip() for s in raw.decode("utf-8").splitlines()]
    i = lines.index("- type: formula 2")
    coefficients = " ".join(row[k] for k in (
        "offset", "b1", "c1_um2", "b2", "c2_um2", "b3", "c3_um2"))
    if (lines[i + 1] != f"wavelength_range: {row['min_um']} {row['max_um']}"
            or lines[i + 2] != "coefficients: " + coefficients
            or f"temperature: {row['temperature_k']}" not in lines
            or f"nd: {row['nd']}" not in lines
            or f"Vd: {row['vd']}" not in lines
            or "# copyright and related rights waived via CC0 1.0" not in lines):
        raise ValueError(f"Verify the extraction for {row['name']}")


def index(row, wavelength_um):
    inverse_square = 1 / Decimal(wavelength_um)**2
    n2 = 1 + Decimal(row["offset"])
    for i in range(1, 4):
        n2 += Decimal(row[f"b{i}"]) / (1 - Decimal(row[f"c{i}_um2"]) * inverse_square)
    return n2.sqrt()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream", type=Path, help="local checkout of the pinned database")
    args = parser.parse_args()
    getcontext().prec = 80
    if args.upstream:
        license_bytes = (args.upstream / "LICENSE").read_bytes()
        if hashlib.sha256(license_bytes).hexdigest() != (
                "36ffd9dc085d529a7e60e1276d73ae5a030b020313e6c5408593a6ae2af39673"):
            raise ValueError("Review upstream license")
    with Path(__file__).with_name("records.csv").open(encoding="utf-8", newline="") as records:
        for row in csv.DictReader(records):
            if row["formula"] != "2":
                raise ValueError("Only formula 2 is supported")
            if args.upstream:
                verify(row, args.upstream)
            f, d, c = [index(row, x) for x in ("0.4861327", "0.5875618", "0.6562725")]
            vd = (d - 1) / (f - c)
            if round(d, 5) != Decimal(row["nd"]) or round(vd, 2) != Decimal(row["vd"]):
                raise ValueError(f"Catalog check failed for {row['name']}")
            print(row["name"], *(f"{x:.18f}" for x in (f, d, c, vd)))
