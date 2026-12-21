"""Verify a completed smoke-orca.sh capture without replaying the recording."""
import argparse
from array import array
from datetime import datetime
import json
from math import isfinite
from pathlib import Path
import re
from statistics import median
import sys
import wave

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("route", choices=["discard", "keyboard", "focus", "charts", "trial", "paste", "files",
                                      "location", "cleanup"])
parser.add_argument("directory", type=Path)
args = parser.parse_args()
root = args.directory

# Each step names the key and any target utterances it should trigger.
radius = ("Surface 1 · front · Stop · Radius mm.", "50. Press Enter to edit.")
entry = "Row 1 · Clear semi-diameter entry 10 selected."
best = "Detector gap 48.62540776710226 mm"
rear = ("Surface 2 · rear · Radius mm.", "-50. Press Enter to edit.")
corrected = ("Surface 2 · rear · Radius mm.", "-51. Press Enter to edit.")
pair = "Row 2 · Radius entry -8.125 mm 42.8e+ µm."
rejected = "row 2, Gap — expected a finite length in m, mm or µm. No cells changed."
saved = "Project saved"
cleanup = "An older recovery copy may remain. Retrying cleanup."
opened = "Project opened"
open_failed = "Open failed"
new_warning = "Unsaved changes. Starting a new prescription will discard your edits."
open_warning = "Unsaved changes. Opening another project will discard your edits."
first = root.resolve() / "Alpha/Lens.json"
second = root.resolve() / "Beta/Lens.json"


def chart(role, glass, rms):
    return (f"{role} S2 {glass} · Crown singlet · 100 mm. Field 2, 0°. "
            f"F 486.1327 nm. RMS radius {rms} µm. ±1250 µm on both axes. "
            "512 marks from 512 detector hits.")


route = {
    "keyboard": [
        ("Tab", *radius),
        ("Return", "Row 1 · Radius entry 50 selected."),
        ("0",),
        ("Return", "row 1, Radius — use Plane for a flat surface"),
        ("Escape", *radius),
        ("Right",),
        ("Down", "49.152542372881356. Press Enter to edit."),
        ("ctrl+shift+f", "48.62540776710226. Press Enter to edit"),
    ],
    "focus": [
        ("Tab",), ("Right",), ("Right",), ("Right",),
        ("Return", entry), ("Escape",), ("Return", entry), ("Escape",),
        ("ctrl+shift+f", best), ("ctrl+z",), ("ctrl+shift+f", best),
    ],
    "discard": [
        ("ctrl+shift+f", best), ("ctrl+n", new_warning),
        ("Tab", "Discard and continue button.", new_warning),
        ("shift+Tab", "Keep editing button.", new_warning), ("Escape",),
        ("ctrl+alt+o", open_warning), ("Escape",), ("ctrl+n", new_warning), ("Escape",),
    ],
    "cleanup": [
        ("ctrl+alt+s",), ("ctrl+v",), ("Return", saved),
        ("ctrl+shift+f", best), ("ctrl+s", saved, cleanup),
    ],
    "paste": [
        ("Tab",), ("Down", *rear), ("ctrl+v", pair),
        ("Return", rejected), ("KP_Enter", pair, rejected), ("Escape", *rear),
    ],
    "files": [
        ("Tab", *radius), ("Down", *rear), ("ctrl+v", pair), ("Return", rejected),
        ("ctrl+a",), ("ctrl+v",), ("Return", *corrected),
        ("ctrl+alt+s",), ("ctrl+v",), ("Return", *corrected, saved),
        ("ctrl+s", saved), ("ctrl+s", saved),
        ("ctrl+alt+o",), ("ctrl+v",), ("Return", opened),
        *[("Tab",)] * 9, ("Tab", *radius),
        ("Down", *corrected),
        ("Right", "Surface 2 · rear · Gap mm.", "48. Press Enter to edit."),
        ("ctrl+alt+o",), ("ctrl+v",), ("Return", open_failed),
    ],
    "location": [
        ("Tab", *radius), ("Down", *rear),
        ("ctrl+alt+s",), ("ctrl+v",), ("Return", *rear, saved),
        ("ctrl+alt+p", "Close button.", f"{first}."), ("Escape", *rear),
        ("ctrl+alt+s",), ("ctrl+v",), ("Return", *rear, saved),
        ("ctrl+alt+s",), ("ctrl+v",), ("Return", *rear, "Save As failed"),
        ("ctrl+alt+p", "Close button.", f"{second}."), ("Escape", *rear),
        ("Right", "Surface 2 · rear · Gap mm.", "49.152542372881356. Press Enter to edit."),
    ],
    "trial": [
        ("ctrl+shift+i",), ("ctrl+shift+g",), ("Return",), ("ctrl+shift+r",),
        ("ctrl+Down",), ("Tab",), ("Insert+KP_Home",),
        *[("KP_Page_Up",)] * 4,
        ("KP_Page_Up", chart("Geometric spot. Trial ·", "N-F2", "782.604")),
    ],
    "charts": [
        ("ctrl+shift+i",), ("ctrl+shift+g",), ("Return",),
        ("ctrl+Down",), ("Tab",), ("Insert+KP_Home",),
        *[("KP_Page_Up",)] * 9,
        ("KP_Page_Up", chart("Reference.", "N-BK7", "37.431")),
        ("KP_Page_Up",),
        ("KP_Page_Up", chart("Current.", "N-F2", "782.604")),
    ],
}[args.route]
chart_route = args.route in ("charts", "trial")
steps = route if chart_route or args.route in ("discard", "cleanup") else [("Tab",)] * 9 + route

with wave.open(str(root / "monitor.wav")) as recording:
    if recording.getparams()[:3] != (1, 2, 22050):
        sys.exit("Expected 22050 Hz mono signed 16-bit PCM")
    pcm = array("h", recording.readframes(recording.getnframes()))
    if len(pcm) != recording.getnframes():
        sys.exit("Truncated recording")
    if sys.byteorder != "little":
        pcm.byteswap()

# Each mark pairs wall time with raw bytes written so far at 44100 bytes/s.
marks = [line.split(maxsplit=2) for line in (root / "events").read_text().splitlines()]
if any(len(row) != 3 for row in marks):
    sys.exit("Incomplete event record")
actions = [action for _, _, action in marks]
keys = ["key " + step[0] for step in steps] + ["finish"]
# The first two captures also timestamped startup before the first Tab.
if actions not in (keys, ["begin", "reader", "launch"] + keys):
    sys.exit("Unexpected or incomplete key sequence")
times, offsets = [], []
last_bytes = 0
for stamp, count, _ in marks:
    try:
        t, n = float(stamp), int(count)
    except ValueError:
        sys.exit("Invalid recorder mark")
    if not isfinite(t) or (times and t <= times[-1]):
        sys.exit("Invalid or unordered event time")
    if not last_bytes < n <= 2 * len(pcm) or n % 2:
        sys.exit("Invalid or unordered PCM byte count")
    times.append(t)
    offsets.append(t - n / 44100)
    last_bytes = n
epoch = median(offsets)
duration = len(pcm) / 22050
# The finish mark can lag the last written sample by up to the observed
# timing spread. Its byte count must still fall inside the recording.
events = [t - epoch for t in times[-len(keys):]]
if max(offsets) - min(offsets) > 0.1 or not 0 <= times[0] - epoch < events[-2] <= duration:
    sys.exit("Unstable or out-of-range recorder timestamps")

# After each Ctrl+S, Orca may read back the restored radius before
# speaking the outcome. Keep the entire pair in that key's time window.
target_variants = [[]]
for i, step in enumerate(steps):
    choices = [step[1:]]
    if args.route == "files" and step[0] == "ctrl+s":
        choices.append(corrected + step[1:])
    target_variants = [prefix + [(i, text) for text in choice]
                       for prefix in target_variants for choice in choices]
messages = {text for variant in target_variants for _, text in variant}
if args.route in ("files", "location", "cleanup"):
    # Recognize all file outcomes so an unexpected failure/success cannot
    # be silently ignored as unrelated speech.
    messages |= {saved, opened, open_failed, "Save failed", "Save As failed", "Recovery copy saved",
                 "Recovery copy failed", "File operation failed"}
    project = {"files": root / "Corrected.json", "location": first, "cleanup": root / "Focus.json"}[args.route]
    try:
        actual = json.loads(project.read_text())
        example_path = Path(__file__).resolve().parents[2] / "examples" / "singlet.json"
        expected = json.loads(example_path.read_text())
        if args.route == "location" and first.read_bytes() != second.read_bytes():
            sys.exit("The copies no longer match")
        if args.route == "cleanup":
            expected["surfaces"][1]["gap"] = 48.62540776710226
            journal = root.resolve() / "data/meridian-optics/recovery-v1"
            results = []
            # Ignore termination signals, but account for every traced sync.
            for line in (root / "sync.trace").read_text().splitlines():
                if "fsync" not in line:
                    continue
                call, _, result = line.partition(" = ")
                if not call.rstrip().endswith(f"<{journal}>)"):
                    sys.exit("Expected fsync only on the private recovery directory")
                results.append(result)
            fault = "-1 EIO (Input/output error) (INJECTED)"
            if results != ["0", fault, fault, "0"]:
                sys.exit("Expected checkpoint sync, two injected cleanup failures and a successful retry")
    except (OSError, json.JSONDecodeError) as exc:
        sys.exit(f"Could not read saved project or example: {exc}")
    if args.route == "files":
        expected["surfaces"][1]["shape"]["radius"] = -51
        expected["surfaces"][1]["gap"] = 48
    if actual != expected:
        sys.exit("Saved JSON differs from the expected project")
orca = (root / "orca.log").read_text()
# On the desktop keymap Orca consumes unmodified keypad Enter. Require
# the handler itself, so repeating Apply cannot count as a readback.
if args.route == "paste" and orca.count(
        "KEYBOARD EVENT: Handler is Perform the basic Where Am I operation (enabled: True)") != 1:
    sys.exit("Expected one basic Where Am I command")
requests = re.findall(r"SPEECH DISPATCHER: Speaking '(<speak>.*?</speak>)'", orca)
spoken = [" ".join(re.sub("<[^>]+>", "", s).split()) for s in requests]
if args.route == "trial" and any(s.startswith("Geometric spot.") and s not in messages for s in spoken):
    sys.exit("Unexpected single chart identity")
if args.route == "discard" and any(s.startswith("Unsaved changes.") and s not in messages for s in spoken):
    sys.exit("Unexpected action in discard warning")
if args.route == "cleanup" and any(
        s != cleanup and any(part in s for part in (
            "An older recovery copy", "Retrying cleanup", "Automatic recovery unavailable",
            "Recovery update unconfirmed", "Save your work", "Input/output error", "os error",
            "recovery directory changed", "rescan before retrying", "Save unconfirmed"))
        for s in spoken):
    sys.exit("Unexpected recovery or file warning")
observed = [s for s in spoken if s in messages]
matching = [variant for variant in target_variants
            if [text for _, text in variant] == observed]
if len(matching) != 1:
    sys.exit("Unexpected, duplicate or incomplete Orca requests")
targets = matching[0]

# Pair each target with the triggering key and the dispatcher begin and end or stop.
text = start = None
previous = 0
for line_number, line in enumerate((root / "speech.txt").read_text().splitlines(), 1):
    try:
        stamp, event = line.split("] ", 1)
        stamp, micros = stamp[1:].split(" : ")
        when = datetime.strptime(stamp, "%a %b %d %H:%M:%S %Y")
        t = when.replace(microsecond=int(micros)).timestamp() - epoch
    except (ValueError, OSError, OverflowError):
        sys.exit("Invalid dispatcher time")
    if t < previous:
        sys.exit(f"Unordered dispatcher time at speech.txt line {line_number} "
                 f"({previous - t:.6f} s backwards). Repeat the capture.")
    previous = t
    if "MSG before index marking: |" in line:
        if text is not None:
            sys.exit("Incomplete playback for " + text)
        message = " ".join(line.split("|")[1].split())
        # Speech Dispatcher 0.12 substitutes Greek mu for the micro sign.
        if chart_route or args.route in ("paste", "files"):
            message = message.replace("μm", "µm")
        if message in messages:
            if not targets or targets[0][1] != message:
                sys.exit("Unexpected dispatcher message or order")
            i, text = targets.pop(0)
    elif text is not None:
        state = event.partition("INDEX MARK: __spd_")[2]
        if t > duration:
            sys.exit("Playback beyond the recording")
        if state == "begin" and start is None and events[i] <= t < events[i + 1]:
            start = t
            continue
        undo = keys[i + 1] == "key ctrl+z"
        if start is None or start >= t or state != ("stopped" if undo else "end"):
            sys.exit("Missing or unexpected playback state for " + text)
        if undo and not events[i + 1] <= t < events[i + 2]:
            sys.exit("Expected interruption during undo")
        if not undo and t > events[i + 1]:
            sys.exit("Expected completion before the next key")
        # 441 samples = 20 ms. Compare each block's mean-square level to -45 dBFS.
        signal = pcm[round(start * 22050):round(t * 22050)]
        threshold = 441 * 32768**2 * 10**-4.5
        active = sum(sum(x * x for x in signal[j:j+441]) > threshold
                     for j in range(0, len(signal) - 440, 441))
        print(f"{start:.2f}–{t:.2f} s  {state:7}  {active:3} active blocks  {text}")
        # The F-line names take about 21 s each at this fixture's rate.
        # A few beats of output cannot account for either full name.
        if active < (500 if chart_route else 30):
            sys.exit("Insufficient audio for " + text)
        text = start = None
if targets or text is not None:
    sys.exit("Missing playback events")
