"""Render the accepted roadmap gates and the current milestone's tracker counts."""

import re
import sys
from html import escape
from xml.etree import ElementTree

from board import ROOT, read_tasks


def render(roadmap, tasks):
    rows = []
    for line in roadmap.splitlines():
        if re.match(r"^\|\s*M\d+\s*·", line):
            name, status, _, _ = (field.strip() for field in line.split("|")[1:-1])
            key = name.split("·")[0].strip()
            states = [t["state"] for t in tasks if t["track"] == key]
            if status not in ("Passed", "Pending") or not states:
                raise ValueError(f"Check the gate and tasks for {key}")
            rows.append((key, name, status, states))
    if [row[0] for row in rows] != [f"M{i}" for i in range(7)]:
        raise ValueError("Expected the ordered M0–M6 roadmap")
    passed = sum(row[2] == "Passed" for row in rows)
    if any(row[2] != "Passed" for row in rows[:passed]):
        raise ValueError("A later gate passed before a prerequisite")

    count = f"{passed} of {len(rows)} milestones passed"
    current, work = "All release milestones passed", ""
    if passed < len(rows):
        _, current, _, states = rows[passed]
        work = f"{states.count('Done')} of {len(states)} tasks done"

    segments = []
    for i, (key, _, _, _) in enumerate(rows):
        fill = "#5ce3c4" if i < passed else "#233e55"
        ink = "#102637" if i < passed else "#e8f1f9"
        stroke = "#87cfff" if i == passed else fill
        mark = ""
        if i < passed:
            mark = '<path d="M54 16l4 4 8-9" fill="none" stroke="#102637" stroke-width="3"/>'
        elif i == passed:
            mark = '<circle cx="59" cy="16" r="5" fill="#87cfff"/>'
        segments.append(f"""<g transform="translate({20 + i * 86} 47)">
    <rect width="78" height="32" rx="5" fill="{fill}" stroke="{stroke}" stroke-width="2"/>
    <text x="{30 if mark else 39}" y="23" text-anchor="middle" fill="{ink}">{key}</text>
    {mark}</g>""")
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="634" height="128" viewBox="0 0 634 128" role="img" aria-labelledby="title">
<title id="title">Meridian 1.0 · {count} · {escape(current)}{(" · " + work) if work else ""}</title>
<rect width="634" height="128" rx="12" fill="#102637"/>
<g font-family="system-ui, sans-serif" font-size="20" font-weight="600" fill="#f1f7fc">
  <text x="20" y="31">Meridian 1.0</text>
  <text x="614" y="31" text-anchor="end">{count}</text>
  {chr(10).join(segments)}
  <text x="20" y="111" fill="#9cdaff">{escape(current)}</text>
  <text x="614" y="111" text-anchor="end" fill="#d2e4f3" font-weight="400">{work}</text>
</g>
</svg>
"""


def update_readme(source, svg):
    # GitHub displays an external SVG as an image. Its internal title may
    # be unavailable to screen readers, so keep the Markdown equivalent.
    summary = ElementTree.fromstring(svg).findtext("{http://www.w3.org/2000/svg}title")
    link = "(docs/progress.svg)](ROADMAP.md#milestones-and-exit-tests)"
    pattern = r"^\[!\[[^\n]*?\]" + re.escape(link) + "$"
    alt = escape(summary).replace("[", "&#91;").replace("]", "&#93;")
    result, count = re.subn(pattern, lambda _: f"[![{alt}]{link}", source, flags=re.M)
    if count != 1:
        raise ValueError("Expected exactly one linked README progress bar")
    return result


if __name__ == "__main__":
    svg = render(
        (ROOT / "ROADMAP.md").read_text(encoding="utf-8"),
        read_tasks((ROOT / "TRACKER.md").read_text(encoding="utf-8")),
    )
    output = ROOT / "docs/progress.svg"
    readme = ROOT / "README.md"
    source = readme.read_text(encoding="utf-8")
    updated = update_readme(source, svg)
    if sys.argv[1:] == ["--check"]:
        if (
            updated != source
            or not output.exists()
            or output.read_text(encoding="utf-8") != svg
        ):
            sys.exit("Stale README progress. Run make preview and commit the result.")
        print("README milestone progress verified.")
    elif len(sys.argv) == 1:
        output.write_text(svg, encoding="utf-8")
        if source != updated:
            readme.write_text(updated, encoding="utf-8")
    else:
        sys.exit("Usage: python3 tools/progress.py [--check]")
