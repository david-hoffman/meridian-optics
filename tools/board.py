"""Validate the work graph and render the offline project view from Git inputs."""
import argparse
import csv
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
STAGES = {
    "M0": "Feasibility", "M1": "Headless design", "M2": "Desktop alpha",
    "M3": "Imaging beta", "M4": "Image quality", "M5": "Design tools",
    "M6": "Distribution", "M7": "Spectral design", "M8": "Spatial geometry",
    "M9": "Field diffraction", "M10": "Design controls", "M11": "Exchange",
    "M12": "Physical optics", "GPU": "GPU acceleration", "Lab": "Longer term",
}


def read_tasks(source):
    tasks = {}
    for line in source.splitlines():
        if not line.startswith("|") or line.startswith(("| ID |", "| ---")):
            continue
        key, track, state, deps, title, check = (s.strip() for s in line.split("|")[1:-1])
        if not re.fullmatch("[A-Z][1-9]?[0-9]{2}", key) or key in tasks:
            raise ValueError(f"Invalid or duplicate ID: {key}")
        if track not in STAGES or state not in ("Done", "Active", "Blocked", "Open", "Parked"):
            raise ValueError(f"Unknown track or state for {key}")
        if not title or not check:
            raise ValueError(f"Missing title or check for {key}")
        tasks[key] = dict(id=key, track=track, state=state, title=title, check=check,
                          deps=[] if deps == "-" else deps.split(","))
    if not tasks:
        raise ValueError("Empty tracker")
    checked = set()

    def visit(key, stack):
        if key in checked:
            return
        if key in stack or key not in tasks:
            raise ValueError(f"Invalid dependency path: {' -> '.join(stack + [key])}")
        task = tasks[key]
        for dep in task["deps"]:
            visit(dep, stack + [key])
        unblocked = all(tasks[d]["state"] == "Done" for d in task["deps"])
        if task["state"] in ("Active", "Done") and not unblocked:
            raise ValueError(f"{key} requires unfinished work")
        task["ready"] = task["state"] == "Open" and unblocked
        checked.add(key)

    for key in tasks:
        visit(key, [])
    return list(tasks.values())


def render():
    tasks = read_tasks((ROOT / "TRACKER.md").read_text(encoding="utf-8"))
    result = subprocess.check_output(
        ["cargo", "run", "--quiet", "--locked", "-p", "meridian-cli", "--", "--samples"],
        cwd=ROOT, text=True,
    )
    rows = csv.reader(result.splitlines())
    if next(rows) != ["input_y_m", "exit_y_m", "exit_z_from_rear_m", "slope"]:
        raise ValueError("Unexpected sample format")
    # Convert distances to mm. Round only the presentation snapshot.
    rays = [[round(float(v) * (1000 if i < 3 else 1), 11) for i, v in enumerate(row)]
            for row in rows]
    if len(rays) != 129 or rays[-1][0] != 5.0 or any(len(r) != 4 for r in rays):
        raise ValueError("Unexpected pupil sampling")
    data = json.dumps(dict(tasks=tasks, stages=STAGES, rays=rays), allow_nan=False,
                      ensure_ascii=False).replace("<", r"\u003c")
    return (ROOT / "tools/board.html").read_text(encoding="utf-8").replace("/*DATA*/", data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    output = ROOT / "Meridian.html"
    view = render()
    if args.check:
        if output.read_text(encoding="utf-8") != view:
            raise SystemExit("Stale Meridian.html. Run make preview and commit the result.")
        print("Tracker, dependencies and embedded CPU samples verified.")
    else:
        output.write_text(view, encoding="utf-8")
