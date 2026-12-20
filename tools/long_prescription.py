#!/usr/bin/env python3
"""U36. Generate the 200-interface example or check two CLI exports without a GUI."""
import argparse
import csv
from decimal import Decimal as D, localcontext
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
INITIAL = D("49.152542372881356")
EDITED = D("48.93712567890123")
RINGS, AZIMUTHS = 16, 8
# U100. The CLI and two native Linux Save As runs produced these bytes.
EDITED_SHA256 = "82d6ddc191971ee1a1d218543fae84af823c3543f23dc4321fa1f858942d3c08"


def fixture(gap):
    model = json.loads((ROOT / "examples/singlet.json").read_text(encoding="utf-8"))
    model.update(name="200 interfaces", source="Synthetic singlet and 198 air spacers")
    model["analysis"].update(rings=RINGS, azimuths=AZIMUTHS)
    model["object"]["beam_diameter"] = 4
    model["surfaces"][-1]["gap"] = float(gap)
    model["surfaces"][:0] = [
        {"id": f"air{i:03}", "shape": {"kind": "plane"}, "semi_diameter": 5,
         "gap": 0.125, "medium": {"kind": "constant", "index": 1}}
        for i in range(1, 199)
    ]
    return (json.dumps(model, indent=2, ensure_ascii=False) + "\n").encode("utf-8")


def meridian(h):
    """Return the intercept, slope and two powered surface hits in mm."""
    # No slope change at an air-to-air plane. Work locally at the powered
    # faces. The two inward sags have the same magnitude at equal heights.
    def sag(y):
        return 50 - (2500 - y*y).sqrt()

    # Scalar Snell at the front. The glass angle is asin(h/75) - asin(h/50).
    a = h / (2500 - h*h).sqrt()
    b = h / (5625 - h*h).sqrt()
    u = (b - a) / (1 + a*b)
    r = h
    for _ in range(48):
        next_r = h + u * (5 - sag(h) - sag(r))
        if abs(next_r - r) < D("1e-64"):
            break
        r = next_r
    else:
        raise ArithmeticError("Rear height did not converge")

    # Subtract the rear normal angle, refract into air, then add it back.
    w = r / (2500 - r*r).sqrt()
    sine = D("1.5") * (u - w) / ((1 + u*u) * (1 + w*w)).sqrt()
    t = sine / (1 - sine*sine).sqrt()
    slope = (w + t) / (1 - w*t)
    front = (h, D("24.75") + sag(h), u)
    rear = (r, D("29.75") - sag(r), slope)
    return (r + sag(r)*slope, slope), (front, rear)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def near(label, actual, expected, tolerance):
    value = D(str(actual))
    require(value.is_finite() and abs(value - expected) <= tolerance,
            f"{label} measured {value}, expected {expected} within {tolerance}")


def records(path, count):
    with path.open(encoding="utf-8", newline="") as stream:
        rows = list(csv.DictReader(stream))
    require(len(rows) == count, f"Unexpected record count in {path.name}")
    return rows


def verify_export(folder, gap):
    """Use 70 decimal digits, except for the binary64 CLI values being checked."""
    # Midpoints in squared radius. Eight equally spaced azimuths give a
    # zero centroid, so one signed miss per ring determines the RMS.
    heights = [2 * (D(2*k + 1) / (2*RINGS)).sqrt() for k in range(RINGS)]
    rays, hits = zip(*(meridian(h) for h in heights))
    best = -sum(c*s for c, s in rays) / sum(s*s for _, s in rays)

    def rms(g):
        return (sum((c + s*g)**2 for c, s in rays) / RINGS).sqrt() * 1000

    summary = json.loads((folder / "summary.json").read_text(encoding="utf-8"))
    focal = summary["first_order"]["focal"]
    spot = summary["spot"]
    require(spot["transmitted"] == RINGS * AZIMUTHS and spot["valid_flux"] == 1,
            "Expected 128 transmitted rays and unit flux")
    require(summary["stop"] == "front", "The physical stop must stay on row 199")

    # All comparisons below use metres. See docs/long-prescription.md.
    near("rear vertex", summary["rear_vertex_z_m"], D("0.02975"), D("1e-15"))
    near("effective focal length", focal["efl_m"], D(3)/59, D("1e-14"))
    near("back focal length", focal["bfl_m"], D("2.9")/59, D("1e-14"))
    for key, g in [("current", gap), ("best", best)]:
        near(key + " gap", spot[key]["gap_m"], g/1000, D("1e-14"))
        near(key + " RMS", spot[key]["rms_radius_m"], rms(g)/1000000, D("1e-17"))

    q = D("0.5").sqrt()
    cosines = [1, q, 0, -q, -1, -q, 0, q]
    def check_hit(row, i, hit, prefix=""):
        radius, z, slope = hit
        dz = 1 / (1 + slope*slope).sqrt()
        j = i % AZIMUTHS
        for axis, unit in (("x", cosines[j]), ("y", cosines[j - 2])):
            near(f"{i} hit {axis}", row[prefix + axis + "_m"], unit*radius/1000, D("1e-15"))
            near(f"{i} slope {axis}", row["d" + axis], unit*slope*dz, D("1e-14"))
        near(f"{i} hit z", row[prefix + "z_m"], z/1000, D("1e-15"))
        near(f"{i} slope z", row["dz"], dz, D("1e-14"))

    launches = records(folder / "rays.csv", RINGS * AZIMUTHS)
    for i, row in enumerate(launches):
        ring, j = divmod(i, AZIMUTHS)
        c, slope = rays[ring]
        require(int(row["ray_id"]) == i and row["status"] == "transmitted"
                and not row["failed_surface"] and D(row["launch_z_m"]) == D("-0.001")
                and D(row["weight"]) == D(1) / (RINGS * AZIMUTHS),
                f"Unexpected ray {i}")
        check_hit(row, i, hits[ring][1], "exit_")
        for axis, unit in [("x", cosines[j]), ("y", cosines[j - 2])]:
            near(f"launch {i} {axis}", row[f"launch_{axis}_m"],
                 unit*heights[ring]/1000, D("1e-15"))
            near(f"detector {i} {axis}", row[f"sensor_{axis}_m"],
                 unit*(c + slope*gap)/1000, D("1e-15"))

    for j, step in enumerate(records(folder / "paths.csv", len(launches) * 200)):
        i, k = divmod(j, 200)
        name = f"air{k + 1:03}" if k < 198 else ("front", "rear")[k - 198]
        require(int(step["ray_id"]) == i and step["surface_id"] == name,
                f"Wrong path order at ray {i}, row {k + 1}")
        if k < 198:
            require([D(step[f"d{a}"]) for a in "xyz"] == [0, 0, 1] and
                    all(D(step[a + "_m"]) == D(launches[i][f"launch_{a}_m"]) for a in "xy"),
                    f"Air spacer {name} changed ray {i}")
            near(name, step["z_m"], D("0.000125")*k, D("1e-15"))
        else:
            check_hit(step, i, hits[i // AZIMUTHS][k - 198])
    return rms(gap), best, rms(best)


def check(gap, cli=None, saved=None):
    expected = fixture(gap)
    raw = expected
    if saved:
        require(saved.is_file(), "Select a regular saved project")
        limit = 8 * 1024 * 1024
        with saved.open("rb") as stream:
            raw = stream.read(limit + 1)
        require(len(raw) <= limit, "File exceeds the 8 MiB project limit")
    require(json.loads(raw) == json.loads(expected), "Unexpected prescription data")
    result, canonical = analyze(raw, gap, cli)
    if saved:
        require(canonical == raw, "Save As bytes differ from the canonical CLI prescription")
    return result


def analyze(raw, gap, cli=None):
    """Return independently checked metrics and the CLI's saved prescription."""
    command = ([str(cli.resolve())] if cli else
               ["cargo", "run", "--quiet", "--locked", "--offline", "-p", "meridian-cli", "--"])
    with TemporaryDirectory() as temp, localcontext() as ctx:
        ctx.prec = 70
        source, export = Path(temp) / "lens.json", Path(temp) / "result"
        source.write_bytes(raw)
        subprocess.run([*command, "analyze", source, "--out", export], cwd=ROOT,
                       stdout=subprocess.DEVNULL, check=True)
        require(source.read_bytes() == raw, "Analysis changed the input")
        canonical = (export / "prescription.json").read_bytes()
        require(json.loads(canonical) == json.loads(raw), "Canonical prescription changed the lens")
        if gap == EDITED:
            verify_edited_bytes(canonical)
        return verify_export(export, gap), canonical


def verify_edited_bytes(raw):
    require(hashlib.sha256(raw).hexdigest() == EDITED_SHA256,
            "Unexpected row 200 Save As bytes. Check the full gap and project encoding.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--write", type=Path, help="write the original project to a fresh file")
    mode.add_argument("--saved", type=Path, help="also verify the edited workbench Save As file")
    parser.add_argument("--cli", type=Path, help="use a built meridian binary instead of Cargo")
    args = parser.parse_args()
    if args.write:
        raw = fixture(INITIAL)
        try:
            with args.write.open("xb") as stream:
                stream.write(raw)
        except OSError as error:
            parser.error(str(error))
        return
    for gap in (INITIAL, EDITED):
        rms, best, minimum = check(gap, args.cli, args.saved if gap == EDITED else None)
        print(f"128/128 rays at {gap} mm, RMS {rms:.12f} µm, "
              f"minimum {minimum:.12f} µm at {best:.12f} mm")


if __name__ == "__main__":
    main()
