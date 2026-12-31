#!/usr/bin/env python3
"""Exercise a built workbench under a private X server and retain PNG evidence.

Run cargo build --locked in prototypes/workbench, then python3 smoke-x11.py.
Pass --paths-only to exercise typed project paths, optionally with --ime.
Requires Linux, Xvfb, xauth, xdotool, xclip, dbus-run-session, ImageMagick
and software OpenGL. No input goes to an existing display or clipboard.
Each interruption check kills one disposable child only after its checkpoint
has published. Pass --recovery-only to skip the general editing walkthrough.
Add --recovery-peer PATH with AT_SPI_PYTHON to restore between two Linux builds.
Set AT_SPI_PYTHON to a Python executable with gi.repository.Atspi installed
to also validate accessibility labels and focus (requires gdbus and at-spi2-core).
Pass --blank-only to build a singlet and navigate a 200-row example,
or --beam-only for beam editing.
Pass --desktop-only with AT_SPI_PYTHON=/usr/bin/python3 for U05 and U03 from source.
Pass --dense-pair-only with AT_SPI_PYTHON and a release build for two million-ray layers.
Pass --rapid-only for queued edits, history and optional AT-SPI and discard checks.
Pass --wheel-only for zoom, Fit and the locked before/after comparison.
Pass --gtk-portal-only to exercise native Open and Save As on Debian.
Pass --sweep-only to inspect through focus without moving the detector.
Pass --studio-only to build, focus, exchange and reopen a triplet.
Pass --study-only to inspect, export and reopen imaging studies.
Use --study-sync-failure role or record for a one-shot storage fault and retry.
Use --recovery-sync-failure with AT-SPI and strace to check recovery cleanup retries.
Optional --ime also uses
Fcitx 5 with Pinyin, XIM, Classic UI, D-Bus, gdbus and xprop.
"""
import argparse
from collections import Counter
from contextlib import ExitStack, contextmanager, suppress
import csv
import hashlib
import json
from math import atan2, degrees, isclose
import os
from pathlib import Path
import re
import runpy
import signal
import shutil
import subprocess
import sys
import tempfile
import time


SCRIPT = Path(__file__).resolve()
HERE = SCRIPT.parent
WORKER = "import runpy, sys; runpy.run_path(sys.argv[1])[sys.argv[2]](*sys.argv[3:])"
AT_SPI_PYTHON = os.environ.get('AT_SPI_PYTHON')
# These are the CPU minima for examples/singlet.json's 128 × 16 quadrature,
# first as shipped and then with the front clear semi-diameter set to 4 mm.
INITIAL = '49.152542372881356'
BEST = 48.625408
BEST_CLIPPED = 48.816399
RADIUS_CELL = (180, 230)
BEST_BUTTON = (426, 390)
PARAXIAL_BUTTON = (345, 390)
# The 510 px toolbar uses tighter padding than the 770 px toolbar.
PLOTS_TAB_510 = (301, 69)
# Matrix A = 29/30 and C = -59/3 per metre. Evaluating A × (-1/C)
# in f64, then converting to mm, differs by one ulp from the fixture.
PARAXIAL = '49.15254237288135'


def check(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def command(*args, timeout=8):
    return subprocess.run(args, stdout=subprocess.PIPE, check=True,
                          timeout=timeout, text=True).stdout.strip()


def read_labels():
    # A system Python may provide introspection bindings even when the
    # Python running the rest of the smoke test does not.
    import gi
    gi.require_version('Atspi', '2.0')
    from gi.repository import Atspi, GLib

    roles = {Atspi.Role.ENTRY: 'entry', Atspi.Role.TABLE_CELL: 'cell',
             Atspi.Role.PUSH_BUTTON: 'button'}
    focused = {kind: [] for kind in roles.values()}

    def labels(node):
        if node is None:
            # A dialog closed between counting children and reading one.
            # Discard the entire snapshot, including any focus evidence.
            raise SystemExit(os.EX_TEMPFAIL)
        try:
            name = node.get_name()
            role = node.get_role()
            if role in roles and node.get_state_set().contains(Atspi.StateType.FOCUSED):
                focused[roles[role]].append([name, node.get_description()])
            children = [node.get_child_at_index(i) for i in range(node.get_child_count())]
        except GLib.Error as error:
            # AccessKit can remove a node between two calls. Only accept
            # UnknownObject for this exact numeric accessible, never a
            # parent, cache failure or unrelated bus error.
            path = node.path
            if (error.domain == 'atspi_error' and error.code == 1 and path
                    and re.fullmatch(r'/org/a11y/atspi/accessible/[0-9]+/[0-9]+', path)
                    and error.message in (path, f"Unknown object '{path}'")):
                raise SystemExit(os.EX_TEMPFAIL) from error
            raise
        yield name
        for child in children:
            yield from labels(child)

    Atspi.init()
    print(json.dumps([list(labels(Atspi.get_desktop(0))), focused]))


def accessibility_snapshot():
    for attempt in range(3):
        try:
            return json.loads(command(AT_SPI_PYTHON, '-c', WORKER, SCRIPT, 'read_labels'))
        except subprocess.CalledProcessError as exc:
            if exc.returncode != os.EX_TEMPFAIL or attempt == 2:
                raise
            time.sleep(0.08)


def verify_labels(*expected, entry=None, cell=None, button=None, absent=()):
    if AT_SPI_PYTHON:
        labels, focused = accessibility_snapshot()
        for role, target in [('entry', entry), ('cell', cell), ('button', button)]:
            if target:
                check(list(target) in focused[role],
                      f'Expected focused {role} {target!r}, saw {focused!r}')
        unexpected = set(absent).intersection(labels)
        check(not unexpected, f'AT-SPI retained stale labels {unexpected!r}')
        missing = set(expected).difference(labels)
        check(not missing, f'AT-SPI missing {missing!r}. Read {labels!r}')
        print('AT-SPI verified ' + ', '.join(expected), flush=True)


class Window:
    def __init__(self, process, shots):
        self.shots = shots
        self.process = process
        self.id = command('xdotool', 'search', '--sync', '--onlyvisible',
                          '--pid', str(process.pid), timeout=25).splitlines()[0]
        command('xdotool', 'windowfocus', '--sync', self.id)
        self.park()
        time.sleep(0.6)

    @staticmethod
    def park():
        command('xdotool', 'mousemove', '1500', '950')

    @staticmethod
    def key(*keys):
        command('xdotool', 'key', '--delay', '75', *keys)
        time.sleep(0.15)

    def click(self, x, y, *, park=True):
        command('xdotool', 'mousemove', '--window', self.id, str(x), str(y))
        time.sleep(0.1)
        command('xdotool', 'click', '1')
        if park:
            self.park()
        time.sleep(0.18)

    def copy_heading(self):
        # Parking in the same frame as the release can turn the click
        # into a drag. Wait for the label to reach the clipboard first.
        self.click(78, 130, park=False)
        self.expect('Prescription')
        self.park()

    @staticmethod
    def clipboard(value):
        # The selection owner forks and waits for requests until ownership
        # changes. Let it close all inherited test output streams.
        subprocess.run(['xclip', '-selection', 'clipboard', '-i'], check=True,
                       input=value.encode(), timeout=4, stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL)

    def paste(self, value):
        self.clipboard(value)
        self.key('ctrl+v')

    def expect(self, expected, *, cut=False):
        # A leftover paste must never satisfy a failed Copy or Cut.
        self.clipboard('waiting for Copy')
        self.key('ctrl+x' if cut else 'ctrl+c')
        deadline = time.monotonic() + 4
        while time.monotonic() < deadline:
            actual = command('xclip', '-selection', 'clipboard', '-o', timeout=2)
            if actual != 'waiting for Copy':
                break
            time.sleep(0.1)
        if isinstance(expected, float):
            check(isclose(float(actual), expected, abs_tol=1e-6, rel_tol=0),
                  f'Expected {expected} mm, copied {actual!r}')
        else:
            check(actual == expected, f'Expected {expected!r}, copied {actual!r}')
        return actual

    def fingerprint(self, name, crop):
        region = f'{self.shots / (name + ".png")}[{crop}]'
        mean, digest = command('identify', '-format', '%[fx:mean] %#', region).split()
        return float(mean), digest

    def capture(self, name, expected_size=(1280, 820)):
        time.sleep(0.4)
        check(self.process.poll() is None, 'Workbench exited before ' + name)
        file = self.shots / f'{name}.png'
        command('import', '-window', self.id, '-depth', '8', 'PNG24:' + str(file))
        w, h, mean = command('identify', '-format', '%w %h %[fx:mean]', file).split()
        if expected_size:
            check((int(w), int(h)) == expected_size, f'Unexpected {name} size {w} × {h}')
        print(f'Captured {name} ({w} × {h})', flush=True)
        return float(mean)

    def gap(self, expected):
        self.click(*RADIUS_CELL)
        self.key('End', 'Right')
        return self.expect(expected)

    def path(self, shortcut, file):
        self.key(shortcut)
        time.sleep(0.2)
        self.submit_path(file)
        time.sleep(0.4)

    def submit_path(self, path):
        # PathEntry ignores Enter in a frame that changes the path. Wait for
        # the field to copy back the full paste before sending Enter. A click
        # after a dropped Enter would silently dismiss the open modal.
        self.paste(str(path))
        self.key('ctrl+a')
        self.expect(str(path))
        self.key('Return')


def walkthrough(w):
    light = w.capture('initial')
    verify_labels('2048 / 2048 rays', 'RMS 39.263 µm', 'Revision 1',
                  absent=('Recover a session', 'After wheel.json'))
    # Selecting the name should focus the first value. Merely displaying
    # the detector slider must preserve every bit of the stored gap.
    w.click(81, 229)  # front
    w.key('End', 'Right')
    w.expect(INITIAL)
    w.click(*RADIUS_CELL)
    w.expect('50')
    w.key('Return', '0', 'Return')
    w.capture('invalid-radius')
    w.key('ctrl+a')
    w.expect('0')
    w.click(81, 269)  # Another surface must leave the original draft active.
    w.key('ctrl+a')
    w.expect('0')
    w.key('Escape')
    w.expect('50')

    w.key('Right', 'Right', 'Right')
    w.expect('10')
    w.paste('4 mm')
    w.key('Return')
    w.expect('4')
    w.capture('clipped')
    verify_labels('1312 / 2048 rays', 'RMS 19.968 µm')

    def failed_at_front(name, ray):
        # Start from the rear radius. A blue stripe must appear on the front row.
        w.capture(name)
        stripe = f'{w.shots / name}.png[2x24+27+216]'
        blue = command('identify', '-format', '%[fx:mean.b-mean.g]', stripe)
        check(float(blue) > 0.2, f'{name} did not highlight the front surface')
        verify_labels(f'Ray {ray}', 'S1   clipped')

    w.click(180, 270)
    w.expect('-50')
    w.click(640, 222)  # Red incoming ray
    failed_at_front('failed-ray', 1412)
    w.click(180, 270)
    w.expect('-50')
    w.click(1074, 588)  # 736 rejected
    w.key('End', 'Return')
    failed_at_front('rejected-end', 2047)
    verify_labels('Shown revision 2  ·  Gap 49.152542 mm')
    w.click(855, 364)  # Ray path
    verify_labels('Ray 2047   ·   failed at S1   ·   Projected layout coordinates')
    w.click(920, 126)  # Close Details

    # A clipped beam should change the actual focus calculation.
    w.key('ctrl+shift+f')
    w.gap(BEST_CLIPPED)
    w.key('ctrl+z')
    w.gap(INITIAL)
    w.key('ctrl+z')
    w.click(*RADIUS_CELL)
    w.key('Right', 'Right', 'Right')
    w.expect('10')
    time.sleep(0.3)
    w.click(*BEST_BUTTON)
    best = w.gap(BEST)
    w.key('ctrl+z')
    w.gap(INITIAL)
    w.key('ctrl+shift+z')
    w.gap(best)
    w.capture('best-rms')
    verify_labels('2048 / 2048 rays', 'RMS 13.108 µm')

    # Both Save As attempts target the temporary workspace. The second
    # destination already contains another valid prescription.
    focused = Path.cwd() / 'focused singlet.json'
    w.path('ctrl+alt+s', focused)
    deadline = time.monotonic() + 6
    while not focused.exists() and time.monotonic() < deadline:
        time.sleep(0.1)
    model = json.loads(focused.read_text(encoding='utf-8'))
    check(model['surfaces'][1]['gap'] == float(best), 'Save lost detector precision')
    check(model['surfaces'][0]['semi_diameter'] == 10, 'Save lost the aperture undo')
    model['surfaces'][1]['gap'] = 46.125
    occupied = Path.cwd() / 'another project.json'
    original = json.dumps(model).encode()
    occupied.write_bytes(original)
    w.path('ctrl+alt+s', occupied)
    w.capture('save-conflict')
    check(occupied.read_bytes() == original, 'Save As replaced an existing file')
    w.path('ctrl+alt+o', occupied)
    w.gap('46.125')
    w.path('ctrl+alt+o', focused)
    w.gap(best)
    w.key('ctrl+alt+d')
    dark = w.capture('dark')
    check(light - dark > 0.1, 'Dark mode did not reduce frame brightness')
    command('xdotool', 'windowsize', '--sync', w.id, '770', '600')
    w.capture('narrow', (770, 600))
    # Both radius labels must be painted in the same frame. Sample the
    # interior only, away from borders and the selected rear Gap cell.
    for y in (220, 260):
        crop = f'{w.shots / "narrow.png"}[32x18+303+{y}]'
        contrast = command('identify', '-format', '%[fx:standard_deviation]', crop)
        check(float(contrast) > 0.08, f'Missing compact radius text at y={y}')
    w.click(355, 69)  # Plots
    w.capture('narrow-plots', (770, 600))
    verify_labels('Optical layout', 'Detector spot')
    w.click(300, 69)  # Lens must restore the rear Gap without a cell click.
    w.key('Left')
    w.expect('-50')
    w.key('Up')
    w.expect('50')
    w.key('Down', 'Right', 'Return', 'ctrl+a', '7', 'ctrl+a')
    w.expect('7')
    w.key('Escape')
    w.expect(best)


def build_singlet(w):
    # Insert in air first. The new plane inherits medium and aperture.
    w.key('ctrl+n')
    w.capture('blank-plane')
    verify_labels('Afocal', 'No valid minimum', '2048 / 2048 rays', 'RMS 3535.534 µm', 'Paraxial')
    w.click(345, 350)  # Disabled Paraxial, one row higher on the starter
    w.gap('5')
    w.key('ctrl+shift+p')
    w.gap('5')
    verify_labels('afocal system has no finite paraxial focus', 'Revision 1')
    w.click(*RADIUS_CELL)
    w.expect('Plane')
    w.click(54, 161)  # + Insert
    w.expect('Plane')
    verify_labels(cell=('Surface 2 · s2 · Radius mm', 'Plane. Press Enter to edit'))
    w.key('Return', 'ctrl+a')
    w.expect('Plane')
    w.key('Escape')
    w.click(*RADIUS_CELL)

    def replace(before, after):
        w.expect(before)
        w.paste(after)
        w.key('Return')
        w.expect(after)

    replace('Plane', '50')
    w.key('Right', 'Right')
    replace('1', '1.5')
    w.key('Down')
    w.expect('1')
    w.key('Left', 'Left')
    replace('Plane', '-50')
    w.key('Right')
    w.expect('5')
    w.key('ctrl+shift+p')
    w.expect(PARAXIAL)
    w.capture('built-paraxial')
    # Also match the original example down to the last file-unit bit.
    replace(PARAXIAL, INITIAL)
    w.capture('built-singlet')
    verify_labels('2048 / 2048 rays', 'RMS 39.263 µm',
                  'Min RMS 13.108 µm at 48.625408 mm')
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    w.capture('built-prediction-small', (510, 570))
    verify_labels('Min RMS 13.108 µm at 48.625408 mm', 'RMS 39.263 µm')
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')

    path = Path.cwd() / 'constructed singlet.json'
    w.path('ctrl+alt+s', path)
    wait_for(path.is_file, 'No saved singlet')
    original = path.read_bytes()
    examples = HERE.parents[1] / 'examples'
    starter = json.loads((examples / 'blank.json').read_bytes())
    expected = json.loads((examples / 'singlet.json').read_bytes())
    # Only provenance, title and stable IDs differ from the built-in example.
    expected.update(name=starter['name'], source=starter['source'], stop='s1')
    for row, identifier in zip(expected['surfaces'], ('s1', 's2')):
        row['id'] = identifier
    check(json.loads(original) == expected, 'Constructed prescription differs from singlet')

    w.key('ctrl+shift+f')
    best = w.gap(BEST)
    w.capture('built-best')
    verify_labels('2048 / 2048 rays', 'RMS 13.108 µm')
    w.key('ctrl+shift+p')
    w.gap(PARAXIAL)
    verify_labels('2048 / 2048 rays', 'RMS 39.263 µm')
    w.key('ctrl+z')
    w.gap(best)
    w.key('ctrl+shift+z')
    w.gap(PARAXIAL)
    w.key('ctrl+z')
    w.gap(best)
    w.click(*PARAXIAL_BUTTON)
    w.gap(PARAXIAL)
    w.key('ctrl+shift+p')
    verify_labels('The detector is already at paraxial focus')
    # A repeated command adds no history. Undo each distinct setting.
    w.key('ctrl+z')
    w.gap(best)
    w.key('ctrl+z')
    w.gap(INITIAL)
    # Prove Open replaces a different model, rather than seeing a cached result.
    w.key('ctrl+n')
    w.gap('5')
    w.path('ctrl+alt+o', path)
    w.gap(INITIAL)
    w.capture('built-reopened')
    verify_labels('2048 / 2048 rays', 'RMS 39.263 µm', 'Revision 1')
    w.click(*BEST_BUTTON)
    w.gap(best)
    verify_labels('2048 / 2048 rays', 'RMS 13.108 µm')
    w.key('ctrl+z')
    w.gap(INITIAL)
    verify_labels('2048 / 2048 rays', 'RMS 39.263 µm')
    check(path.read_bytes() == original, 'Unexpected write after Save As')
    print('Built singlet from one plane, verified exact prescription, focus and reopen', flush=True)

    # U138. Treat infinity as an editor token and store an ordinary plane.
    w.click(*RADIUS_CELL)
    w.expect('50')
    w.key('Return', 'ctrl+a', 'i', 'n', 'f', 'Return')
    w.expect('Plane')
    w.key('ctrl+z')
    w.expect('50')
    w.key('ctrl+shift+z')
    w.expect('Plane')
    w.key('ctrl+z')
    w.expect('50')
    w.paste('∞')
    w.key('Return')
    w.expect('Plane')
    flat = Path.cwd() / 'plane radius.json'
    w.path('ctrl+alt+s', flat)
    wait_for(flat.is_file, 'No saved plane radius')
    expected['surfaces'][0]['shape'] = {'kind': 'plane'}
    check(json.loads(flat.read_bytes()) == expected, 'Plane edit changed other fields')
    w.path('ctrl+alt+o', path)
    w.click(*RADIUS_CELL)
    w.expect('50')
    w.path('ctrl+alt+o', flat)
    w.click(*RADIUS_CELL)
    w.expect('Plane')
    # With zero front power, (1 - 1.5) / (-50 mm) gives both 100 mm lengths.
    verify_labels('EFL 100.000 mm    BFL 100.000 mm', '2048 / 2048 rays',
                  cell=('Surface 1 · s1 · Stop · Radius mm', 'Plane. Press Enter to edit'))
    w.capture('built-plane-reopened')
    check(path.read_bytes() == original, 'Plane edit replaced the original singlet')
    print('Plane shorthand, Undo, Redo, save and reopen passed', flush=True)

    # Select by name with an existing radius selection, then navigate
    # beyond the visible rows without another pointer event.
    long_lens = Path.cwd() / 'long prescription.json'
    command(sys.executable, '-B', HERE.parents[1] / 'tools/long_prescription.py',
            '--write', long_lens)
    w.path('ctrl+alt+o', long_lens)
    w.click(*RADIUS_CELL)
    w.expect('Plane')
    w.click(81, 269)  # air002
    verify_labels('Surface 2 · air002', cell=('Surface 2 · air002 · Radius mm',
                                              'Plane. Press Enter to edit'))
    w.key('End', 'Right')
    w.expect(INITIAL)
    w.capture('long-rear')
    verify_labels('128 / 128 rays', 'Surface 200 · rear · Gap mm',
                  cell=('Surface 200 · rear · Gap mm', f'{INITIAL}. Press Enter to edit'))

    check_row_boundary(w)

    # Keep the last surface in view while the toolbar changes the palette.
    w.key('Left')
    for mode in ('light', 'dark', 'restored'):
        if mode != 'light':
            w.key('ctrl+alt+d')
        w.expect('-50')
        verify_labels('128 / 128 rays',
                      cell=('Surface 200 · rear · Radius mm', '-50. Press Enter to edit'))
        check_radius_ink(w, mode)
    w.key('Return', '0', 'Return')
    for mode in ('error-light', 'error-dark'):
        if mode == 'error-dark':
            w.key('ctrl+alt+d')
        w.key('ctrl+a')
        w.expect('0')
        check_radius_ink(w, mode)
    w.key('Escape')
    w.expect('-50')
    # Save last. The success notice resizes the grid and would
    # move the radius out of the fixed contrast crop above.
    trial = Path.cwd() / 'Header trial.json'
    w.path('ctrl+alt+s', trial)
    wait_for(trial.is_file, 'No copy after dropping on the heading')
    check(json.loads(trial.read_bytes()) == json.loads(long_lens.read_bytes()),
          'Releasing on the heading changed the prescription')


def drag_number(w, source, targets, *, preview=False):
    command('xdotool', 'mousemove', '--window', w.id, '42', str(source))
    time.sleep(0.15)
    command('xdotool', 'mousedown', '1')
    try:
        time.sleep(0.3)
        for y, hint in targets:
            command('xdotool', 'mousemove', '--window', w.id, '42', str(y))
            if AT_SPI_PYTHON:
                wait_for(lambda hint=hint: hint in accessibility_snapshot()[0],
                         f'Unexpected drop target at y={y}. Expected {hint!r}')
            else:
                time.sleep(0.4)
        if preview:
            w.capture('reorder-preview')
            verify_labels('Surface 1 · rear', 'Surface 2 · front · Stop', 'Saved')
    finally:
        command('xdotool', 'mouseup', '1')
    time.sleep(0.25)
    w.park()


def check_row_boundary(w):
    # U147. At 1280 × 820 the heading ends at y=208. Start with a
    # positive drop target, then cross into the heading before release.
    drag_number(w, 284, [(210, 'Move row 196 before row 194'),
                         (208, 'Drag row 196 onto another row')])
    verify_labels('Saved', 'Revision 1', 'Detector gap', f'{INITIAL} mm')
    w.click(275, 205)
    verify_labels('Detector gap', f'{INITIAL} mm')
    w.click(275, 209)
    w.expect('0.125')
    verify_labels('Surface 194 · air194 · Gap mm',
                  cell=('Surface 194 · air194 · Gap mm', '0.125. Press Enter to edit'))
    # At Home, row 7 ends behind the readout. The lower edge of
    # the viewport must reject drops while the partial row accepts them.
    w.key('Home')
    w.expect('0.125')
    drag_number(w, 269, [(463, 'Move row 2 after row 7'),
                         (465, 'Drag row 2 onto another row')])
    w.click(180, 465)
    verify_labels('Saved', 'Revision 1', '0.125 mm')
    w.click(275, 463)
    verify_labels('Surface 7 · air007 · Gap mm',
                  cell=('Surface 7 · air007 · Gap mm', '0.125. Press Enter to edit'))
    w.key('End')
    w.expect(INITIAL)


def check_radius_ink(w, mode):
    # Locate the focus outline in the fixed 1280 × 820 X11 fixture.
    # Showing a draft moves the last row up. The committed -50 stays
    # on the grid even while the separate draft editor shows zero.
    name = 'long-radius-' + mode
    w.capture(name)
    failed = mode.startswith('error')
    crop = f'{w.shots / name}.png[70x20+139+{382 if failed else 434}]'
    raw = subprocess.run(['convert', crop, '-depth', '8', 'RGB:-'],
                         check=True, stdout=subprocess.PIPE, timeout=8).stdout
    check(len(raw) == 70 * 20 * 3, f'Unexpected radius crop for {mode}')
    rgb = list(zip(raw[::3], raw[1::3], raw[2::3]))
    outline = rgb[::70]
    check(all((r - b if failed else b - r) > 90 for r, _, b in outline),
          f'Missing radius focus outline for {mode}')
    pixels = Counter(c for i, c in enumerate(rgb) if i % 70 >= 36)
    fill, count = pixels.most_common(1)[0]
    check(count > 340 and (fill[0] < 128) == mode.endswith('dark'),
          f'Unexpected cell background for {mode}')

    def luminance(rgb):
        def linear(c):
            v = c / 255
            return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
        r, g, b = map(linear, rgb)
        return 0.2126 * r + 0.7152 * g + 0.0722 * b

    def contrast(color):
        a, b = luminance(color), luminance(fill)
        return (max(a, b) + 0.05) / (min(a, b) + 0.05)

    # Estimate the solid ink from the strongest glyph pixels. Edges
    # include antialiasing and naturally approach the fill.
    ratio = max(map(contrast, pixels))
    visible = sum(n for rgb, n in pixels.items() if contrast(rgb) >= 3)
    print(f'U101 {mode} radius contrast {ratio:.3f}, {visible} ink pixels', flush=True)
    check(ratio >= 4.5 and visible >= 12, f'Indistinct radius value for {mode}')
    check(min(map(contrast, outline)) >= 3, f'Indistinct radius outline for {mode}')


def wait_for(probe, reason):
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        result = probe()
        if result:
            return result
        time.sleep(0.08)
    raise RuntimeError(reason)


def chart_label(role, name, field, line, rms, scale, hits):
    angles = (-3, 0, 3, 6)
    angle = f'{angles[field]:g}°'
    spectrum = ('All 3 wavelengths (F, d, C)' if line is None else
                ('F 486.1327 nm', 'd 587.5618 nm', 'C 656.2725 nm')[line])
    return (f'{role}. {name}. Field {field + 1}, {angle}. {spectrum}. '
            f'RMS radius {rms}. ±{scale} µm on both axes. '
            f'{hits} marks from {hits} detector hits.')


def focus_accessible(name, *, activate=False):
    import gi
    gi.require_version('Atspi', '2.0')
    from gi.repository import Atspi

    def find(node):
        if node is None:
            return None
        if node.get_name() == name:
            return node
        for i in range(node.get_child_count()):
            found = find(node.get_child_at_index(i))
            if found is not None:
                return found
        return None

    Atspi.init()
    node = wait_for(lambda: find(Atspi.get_desktop(0)), f'No accessible {name}')
    if activate:
        check(Atspi.Action.get_action_name(node, 0) == 'click', 'Expected a surface button')
        check(Atspi.Action.do_action(node, 0), 'Could not activate the rear name')
    else:
        check(Atspi.Component.grab_focus(node), f'Could not focus {name}')


def activate_and_paste(action):
    # The service and X11 can deliver these commands on separate frames.
    # The Rust tests also deliver Focus, Paste and Enter in the same frame.
    name = 'Surface 2 · rear' if action == 'name' else 'Surface 2 · rear · Radius mm'

    focus_accessible(name, activate=action == 'name')
    command('xdotool', 'key', '--delay', '0', 'ctrl+v', 'Return')


def accessible_entry(w):
    original = (HERE.parents[1] / 'examples/singlet.json').read_bytes()
    for action, front, before, after, column in [
            ('name', (258, 230), '5', '45', 'Gap'),
            ('focus', RADIUS_CELL, '50', '-57', 'Radius')]:
        w.click(*front)
        w.expect(before)
        w.clipboard(after)
        command(AT_SPI_PYTHON, '-c', WORKER, SCRIPT, 'activate_and_paste', action, timeout=15)
        w.capture('atspi-' + action)
        verify_labels('Unsaved', cell=(f'Surface 2 · rear · {column} mm',
                                        f'{after}. Press Enter to edit'))
        destination = Path.cwd() / f'Accessible {action}.json'
        w.path('ctrl+alt+s', destination)
        wait_for(destination.is_file, 'Could not save ' + action)
        expected = json.loads(original)
        rear = expected['surfaces'][1]
        if action == 'name':
            rear['gap'] = 45
        else:
            rear['shape']['radius'] = -57
        check(json.loads(destination.read_bytes()) == expected, f'Incorrect {column} after paste')
        w.key('ctrl+z')
        w.key('ctrl+s')
        wait_for(lambda: json.loads(destination.read_bytes()) == json.loads(original),
                 f'Undo and Save after {action} did not restore the entire prescription')


def mixed_unit_paste(w):
    """U133. Follow one rectangular paste through disk and both history directions."""
    destination = Path.cwd() / 'Mixed units.json'
    w.path('ctrl+alt+s', destination)
    wait_for(destination.is_file, 'Could not save the original singlet')
    original = destination.read_bytes()
    expected = json.loads((HERE.parents[1] / 'examples/singlet.json').read_bytes())
    check(json.loads(original) == expected, 'Unexpected initial prescription')
    front, rear = expected['surfaces']
    front['shape']['radius'], front['gap'] = 52, 6.25
    rear['shape']['radius'], rear['gap'] = -51, 48.125

    w.click(*RADIUS_CELL)
    w.expect('50')
    w.paste('0.052 m\t6250 µm\r\n−51 mm\t0.048125 m')
    w.key('Return')
    w.gap('48.125')
    w.key('ctrl+s')
    wait_for(lambda: json.loads(destination.read_bytes()) == expected,
             'Saving the rectangle changed other cells or lost a unit conversion')
    edited = destination.read_bytes()
    for shortcut, gap, saved in [('ctrl+z', INITIAL, original), ('ctrl+shift+z', '48.125', edited)]:
        w.key(shortcut)
        w.gap(gap)
        w.key('ctrl+s')
        wait_for(lambda: destination.read_bytes() == saved,
                 f'{shortcut} did not restore the exact saved prescription')
    print('Mixed-unit paste, Undo and Redo preserved the complete saved files', flush=True)


def reorder_history(w):
    """U135. Move the rear row, including the air gap, past the glass and stop."""
    destination = Path.cwd() / 'Reordered singlet.json'
    w.path('ctrl+alt+s', destination)
    wait_for(destination.is_file, 'Could not save before reordering')
    original = destination.read_bytes()
    expected = json.loads((HERE.parents[1] / 'examples/singlet.json').read_bytes())
    check(json.loads(original) == expected, 'Unexpected singlet before Move up')
    # At -50 mm the clear edge would extend behind the launch plane.
    diagnostic = 'object.launch_z: launch before the clear edge of row 1'
    w.click(180, 269)  # Rear radius
    w.expect('-50')

    # U139. A drag must fail the same placement check as Move up.
    drag_number(w, 269, [(230, 'Move row 2 before row 1')])
    w.expect('-50')
    verify_labels(diagnostic, 'Saved', 'Revision 1',
                  cell=('Surface 2 · rear · Radius mm', '-50. Press Enter to edit'))
    w.key('Right', 'Left')
    w.expect('-50')
    verify_labels(absent=(diagnostic,))
    w.click(184, 161)  # Move up
    w.expect('-50')
    verify_labels(diagnostic, 'Saved', 'Revision 1', 'Surface 1 · front · Stop',
                  cell=('Surface 2 · rear · Radius mm', '-50. Press Enter to edit'))
    w.key('ctrl+s')
    check(destination.read_bytes() == original, 'Rejected Move up changed the project')

    # Correct the selected radius without returning to the cell by mouse.
    # A slightly flatter surface clears the launch plane in both orders.
    w.paste('-51')
    w.key('Return')
    w.expect('-51')
    expected['surfaces'][1]['shape']['radius'] = -51
    w.key('ctrl+s')
    wait_for(lambda: json.loads(destination.read_bytes()) == expected,
             'Could not save the corrected rear radius')
    corrected = destination.read_bytes()
    expected['surfaces'].reverse()

    def check_order(moved):
        w.click(*RADIUS_CELL)
        w.expect('-51' if moved else '50')
        w.key('Down')
        w.expect('50' if moved else '-51')
        w.key('Right')
        w.expect('5' if moved else INITIAL)
        if moved:
            verify_labels('Surface 1 · rear', 'Surface 2 · front · Stop',
                          '2048 / 2048 rays', 'RMS 3421.323 µm', absent=(diagnostic,))
        else:
            verify_labels('Surface 1 · front · Stop', 'Surface 2 · rear')

    w.click(184, 161)
    check_order(True)
    w.key('ctrl+s')
    wait_for(lambda: json.loads(destination.read_bytes()) == expected,
             'Move up changed the stop, surface contents or another project field')
    moved = destination.read_bytes()
    for shortcut, saved in [('ctrl+z', corrected), ('ctrl+shift+z', moved)]:
        w.key(shortcut)
        check_order(shortcut == 'ctrl+shift+z')
        w.key('ctrl+s')
        wait_for(lambda: destination.read_bytes() == saved,
                 f'{shortcut} did not restore the entire saved prescription after Move up')

    w.key('ctrl+n')
    w.click(*RADIUS_CELL)
    w.expect('Plane')
    w.path('ctrl+alt+o', destination)
    check_order(True)
    w.capture('reordered-singlet')
    print('Move up, Undo, Redo and reopen preserved surface identity and the stop', flush=True)

    # The previously selected column is Gap. Move the first row back down.
    drag_number(w, 230, [(269, 'Move row 1 after row 2')], preview=True)
    w.expect(INITIAL)
    verify_labels('Surface 1 · front · Stop', 'Surface 2 · rear', 'Unsaved',
                  cell=('Surface 2 · rear · Gap mm', f'{INITIAL}. Press Enter to edit'))
    w.key('ctrl+s')
    wait_for(lambda: destination.read_bytes() == corrected, 'Drag changed other lens data')
    for shortcut, saved in [('ctrl+z', moved), ('ctrl+shift+z', corrected)]:
        w.key(shortcut)
        w.key('ctrl+s')
        wait_for(lambda: destination.read_bytes() == saved,
                 f'{shortcut} did not restore the entire file after dragging a surface')
    w.key('ctrl+n')
    w.path('ctrl+alt+o', destination)
    check_order(False)
    w.capture('drag-reopened')
    print('Dragging the row number preserved the stop and both saved prescriptions', flush=True)


def rapid_entry(w):
    # Queue keys only for our disposable app, as if it were redrawing
    # slowly. Never signal a PID discovered through a window search.
    app = w.process
    check(Path(os.environ['HOME']) == Path.cwd() / 'HOME'
          and isinstance(app, subprocess.Popen) and app.pid > 1 and app.poll() is None,
          'Rapid entry requires a private workbench child')
    original = (HERE.parents[1] / 'examples/singlet.json').read_bytes()

    def queue(*keys):
        try:
            app.send_signal(signal.SIGSTOP)
            wait_for(lambda: os.waitid(os.P_PID, app.pid, os.WSTOPPED | os.WNOHANG),
                     'Could not pause the private workbench')
            command('xdotool', 'key', '--delay', '0', *keys)
        finally:
            app.send_signal(signal.SIGCONT)
        time.sleep(0.5)

    def saved(name, radius, gap):
        destination = Path.cwd() / f'Rapid {name}.json'
        w.path('ctrl+alt+s', destination)
        wait_for(destination.is_file, 'Could not save ' + name)
        expected = json.loads(original)
        front = expected['surfaces'][0]
        front['shape']['radius'] = radius
        front['gap'] = gap
        actual = json.loads(destination.read_bytes())
        check(actual == expected, f'{name} changed the prescription, saw {actual["surfaces"]!r}')
        return destination

    w.click(*RADIUS_CELL)
    w.expect('50')
    queue('5', '5', 'Tab', '6', 'Return')
    w.capture('rapid-pair')
    saved('pair', 55, 6)
    w.key('ctrl+z')
    one_edit = saved('undo gap', 55, 5)
    w.key('ctrl+z')
    saved('undo radius', 50, 5)
    w.key('ctrl+shift+z')
    saved('redo radius', 55, 5)
    w.key('ctrl+shift+z')
    named = saved('redo gap', 55, 6)

    # A named Save must observe the preceding Undo. Copy must still see
    # the selected gap as it was before Undo, even with all keys queued.
    w.click(258, 230)
    w.expect('6')
    w.clipboard('waiting for Copy')
    queue('ctrl+c', 'ctrl+z', 'ctrl+s')
    wait_for(lambda: named.read_bytes() == one_edit.read_bytes(),
             'Undo then Save did not persist the 55 mm radius and 5 mm gap')
    wait_for(lambda: command('xclip', '-selection', 'clipboard', '-o', timeout=2) == '6',
             'Copy before Undo missed the 6 mm gap')
    verify_labels('Project saved', absent=('Unsaved',))
    w.key('ctrl+shift+z')
    queue('ctrl+z', 'ctrl+z')
    saved('two undos', 50, 5)
    queue('ctrl+shift+z', 'ctrl+shift+z')
    saved('two redos', 55, 6)

    w.click(*RADIUS_CELL)
    w.expect('55')
    queue('0', 'Tab', '6', '0', 'Return')
    w.capture('rapid-invalid')
    verify_labels('Unsaved', absent=('Project saved',))
    w.key('ctrl+a')
    w.expect('0')
    w.key('Escape')
    saved('cancel invalid', 55, 6)
    # Deleting the trailing digit must precede a coalesced New command.
    w.click(*RADIUS_CELL)
    w.key('5', '1', '5')
    queue('BackSpace', 'ctrl+n')
    w.key('ctrl+a')
    w.expect('51')
    w.key('Return')
    saved('delete before new', 51, 6)

    # Escape belongs to the File menu while it is open. Only the next
    # deliberate cancellation in the field may discard the invalid radius.
    w.click(*RADIUS_CELL)
    w.key('0', 'Return')
    w.click(36, 69)
    verify_labels('Open project…')
    w.key('Escape')
    verify_labels('Unsaved', 'row 1, Radius — use Plane for a flat surface',
                  absent=('Open project…',))
    w.capture('draft-after-menu')
    w.click(56, 340)
    w.key('ctrl+a')
    w.expect('0')
    w.key('Escape')
    saved('cancel after menu', 51, 6)
    print('Rapid entry preserved cell boundaries, history and invalid draft', flush=True)


# Focus belongs to the first pasted cell even when the second value fails.
PASTE_FIELD = 'Row 2   ·   Radius'
PASTE_ERROR = 'row 2, Gap — expected a finite length in m, mm or µm'
REJECTED_ENTRY = (PASTE_FIELD, f'{PASTE_ERROR}. No cells changed.')


def repeated_errors(w):
    # Keep one edit open. A new paste must clear the previous description
    # even when both pairs eventually produce the same gap diagnostic.
    w.click(180, 270)
    w.expect('-50')
    w.key('0', 'Return')
    invalid_radius = 'row 2, Radius — use Plane for a flat surface'
    verify_labels(invalid_radius, entry=(PASTE_FIELD, invalid_radius),
                  absent=('No cells changed',))
    for text in ('-8.125 mm\t42.8e+ µm', '-7 mm\t123x'):
        w.key('ctrl+a')
        w.paste(text)
        w.key('ctrl+a')
        w.expect(text)
        verify_labels('Draft  ·  previous plots', entry=(PASTE_FIELD, ''),
                      absent=(invalid_radius, PASTE_ERROR, 'No cells changed'))
        w.key('Return')
        verify_labels(PASTE_ERROR, 'No cells changed', entry=REJECTED_ENTRY)
    w.key('ctrl+a')
    w.paste('-51 mm\t48 mm')
    w.key('Return')
    w.click(180, 270)
    w.expect('-51')
    w.gap('48')
    verify_labels('RMS 78.481 µm', absent=(PASTE_ERROR, 'No cells changed'))
    w.key('ctrl+z')
    w.gap(INITIAL)
    w.click(180, 270)
    w.expect('-50')
    verify_labels('RMS 39.263 µm', absent=(invalid_radius, PASTE_ERROR, 'No cells changed'))
    print('Single-cell error, repeated paste failures, correction and Undo passed', flush=True)


def hide_rejected_paste(w, checkpoint, raw):
    # The last valid focus and the unapplied paste belong to the same
    # checkpoint. Switching views must not replace either of them.
    original = checkpoint.read_bytes()
    size = (770, 600)
    command('xdotool', 'windowsize', '--sync', w.id, '770', '600')
    w.capture('compact-rejected-paste', size)
    for visit in ('inspect', 'interrupt'):
        w.click(355, 69)  # Plots
        w.capture('compact-plots-' + visit, size)
        verify_labels('Layout · revision 2', 'Spot · revision 2', 'Unsaved',
                      'Draft  ·  previous plots', 'RMS 13.108 µm',
                      absent=('Row 2   ·   Radius',))
        check(checkpoint.read_bytes() == original, 'Changing views rewrote the checkpoint')
        if visit == 'inspect':
            w.click(300, 69)  # Lens
            w.capture('compact-return-to-draft', size)
            verify_labels(PASTE_ERROR, 'Unsaved', entry=REJECTED_ENTRY)
            w.key('ctrl+a')
            w.expect(raw)


def executable_digest(path):
    with open(path, 'rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def interrupted_session(binary, shots, *, compact=False, reader=None, digests=None):
    # Only use the private profile prepared by main. Every project, user data
    # file, selection and process manipulated by this check belongs to it.
    data = Path(os.environ['XDG_DATA_HOME'])
    check(data == Path.cwd() / 'XDG_DATA_HOME'
          and Path(os.environ['HOME']) == Path.cwd() / 'HOME',
          'Recovery test requires the disposable profile')
    journal = data / 'meridian-optics/recovery-v1'
    prefix = 'compact-' if compact else ''
    source = Path.cwd() / (prefix + 'source project.json')
    copy = Path.cwd() / (prefix + 'recovered project.json')
    raw = '−8.125 mm\t42.8e+ µm'

    @contextmanager
    def launch(path):
        with session(path, shots) as window:
            if digests is not None:
                actual = Path(f'/proc/{window.process.pid}/exe')
                check(actual.samefile(path) and executable_digest(actual) == digests[path],
                      'Unexpected recovery executable')
                print('Recovery executable SHA-256', digests[path], flush=True)
            yield window

    def checkpoints():
        return set(journal.glob('meridian-*.draft'))

    def header(path):
        return json.loads(path.read_bytes().split(b'\n', 2)[1])

    def with_draft(paths):
        for path in paths:
            with suppress(FileNotFoundError):
                if raw.encode() in path.read_bytes():
                    return path
        return None

    with launch(binary) as w:
        w.path('ctrl+alt+s', source)
        wait_for(source.is_file, 'Could not create the original test project')
        original, initial = source.read_bytes(), source.stat()
        model = json.loads(original)
        check(model['surfaces'][1]['gap'] == float(INITIAL), 'Unexpected starting project')

        # The committed focus and the rejected two-cell paste exercise separate
        # parts of the journal. The paste starts on row two, away from the default.
        w.key('ctrl+shift+f')
        best = w.gap(BEST)
        w.click(180, 270)
        w.expect('-50')
        w.paste(raw)
        w.key('Return', 'ctrl+a')
        w.expect(raw)
        crashed = wait_for(lambda: with_draft(checkpoints()),
                           'Checkpoint never included the raw invalid paste')
        check(checkpoints() == {crashed}, 'Expected one active session')
        check(not (journal.stat().st_mode & 0o077 or crashed.stat().st_mode & 0o077),
              'Recovery data must be private')
        if compact:
            hide_rejected_paste(w, crashed, raw)
        else:
            w.capture('recovery-before-interruption')
        # Intentionally bypass all normal exit handlers on this test child only.
        w.process.kill()
        check(w.process.wait(timeout=6) == -signal.SIGKILL, 'Child exited unexpectedly')

    # The source path is a byte array in the v1 JSON header. Only the
    # interrupted edit should be associated with a named project.
    interrupted = crashed.read_bytes()
    check(header(crashed)['source'] == list(os.fsencode(source)),
          'Interrupted session does not identify its source')
    with launch(reader or binary) as w:
        w.capture(prefix + 'recovery-prompt')
        verify_labels('Recover a session', 'Open a copy')
        w.click(415, 455)  # Open a copy, without consuming the interrupted session.
        restored = wait_for(lambda: with_draft(checkpoints() - {crashed}),
                            'Restored draft did not get its own checkpoint')
        check(header(restored)['source'] is None,
              'Restored copy must be untitled')
        w.capture(prefix + 'recovery-restored-draft')
        if reader is None:
            verify_labels('No cells changed', PASTE_ERROR, 'RMS 13.108 µm', entry=REJECTED_ENTRY)
            if compact:
                command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
                w.capture('recovered-paste-small', (510, 570))
                verify_labels('No cells changed', PASTE_ERROR, entry=REJECTED_ENTRY)
                command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
        # The reopened editor should already have keyboard focus.
        w.key('ctrl+a')
        w.expect(raw)
        w.key('Return', 'ctrl+a')
        w.expect(raw)
        w.key('Escape')
        w.expect('-50')
        w.gap(best)
        wait_for(lambda: restored.exists() and header(restored)['draft'] is None,
                 'Cancelling the paste must leave the valid edits unsaved')
        w.path('ctrl+alt+s', copy)
        wait_for(copy.is_file, 'Could not save a recovered copy')
        model['surfaces'][1]['gap'] = float(best)
        check(json.loads(copy.read_bytes()) == model, 'Recovered project lost edits')
        wait_for(lambda: checkpoints() == {crashed},
                 'Save As did not retire the new session')
        check(crashed.read_bytes() == interrupted, 'Restore changed the original checkpoint')
        w.capture(prefix + 'recovery-saved')

    # Restore a separate copy to check correction after testing Escape.
    # Keep the cross-build comparison limited to its original workflow.
    if compact and reader is None:
        with launch(binary) as w:
            w.click(415, 455)
            w.capture('recovered-paste-before-correction')
            verify_labels('No cells changed', entry=REJECTED_ENTRY)
            w.key('ctrl+a')
            w.paste('-51 mm\t48 mm')
            verify_labels('Draft  ·  previous plots', entry=(PASTE_FIELD, ''),
                          absent=('No cells changed', PASTE_ERROR))
            w.key('Return')
            w.click(180, 270)
            w.expect('-51')
            w.gap('48')
            verify_labels('2048 / 2048 rays', 'RMS 78.481 µm',
                          'Min RMS 12.725 µm at 49.114016 mm',
                          absent=('No cells changed', 'Draft  ·  previous plots'))
            corrected = Path.cwd() / 'corrected pair.json'
            w.path('ctrl+alt+s', corrected)
            wait_for(corrected.is_file, 'Could not save the corrected pair')
            model['surfaces'][1]['shape']['radius'] = -51
            model['surfaces'][1]['gap'] = 48
            check(json.loads(corrected.read_bytes()) == model, 'Corrected pair did not apply together')
            check(crashed.read_bytes() == interrupted, 'Saving the correction changed the original draft')
            w.capture('recovered-paste-corrected')

    # A fresh launch must still offer the interrupted edit. Discard is a
    # two-step operation, with no deletion until the explicit confirmation.
    with launch(binary) as w:
        w.click(510, 455)  # Discard…
        time.sleep(0.65)  # The confirmation has a 600 ms double-click guard.
        w.capture(prefix + 'recovery-confirm-discard')
        verify_labels('Permanently delete this copy', 'Keep')
        check(crashed.read_bytes() == interrupted, 'Unconfirmed discard deleted the copy')
        w.click(445, 472)  # Permanently delete this copy
        wait_for(lambda: not any(journal.iterdir()), 'Discard left recovery entries')
        w.capture(prefix + 'recovery-empty')
        verify_labels('No interrupted sessions found.')

    final = source.stat()
    check(source.read_bytes() == original and os.path.samestat(initial, final)
          and initial.st_mtime_ns == final.st_mtime_ns,
          'Recovery changed the original project')
    check(not any(journal.iterdir()), 'Session shutdown left a recovery file')
    print('Recovery preserved the source, invalid draft and full-precision edit', flush=True)
    return copy.read_bytes()


def recovery_sync_session(w):
    """Save succeeds, but the journal unlink needs two directory sync retries."""
    data = Path(os.environ['XDG_DATA_HOME'])
    check(AT_SPI_PYTHON and data == Path.cwd() / 'XDG_DATA_HOME'
          and Path(os.environ['HOME']) == Path.cwd() / 'HOME',
          'Recovery sync test requires AT-SPI and the disposable profile')
    journal = data / 'meridian-optics/recovery-v1'
    trace = w.shots / 'sync.trace'

    def synced(count):
        # Read only complete lines. Ignore PIDs, descriptor numbers and signals.
        results = []
        for line in trace.read_text().splitlines(keepends=True):
            if 'fsync(' not in line or not line.endswith('\n'):
                continue
            check(f'<{journal}>' in line, 'Traced a sync outside the recovery directory')
            result = line.rsplit(' = ', 1)[-1].strip()
            if result.startswith('-1 EIO ') and 'INJECTED' in result:
                result = 'EIO'
            results.append(result)
        check(results == ['0', 'EIO', 'EIO', '0'][:len(results)],
              f'Unexpected recovery sync sequence {results!r}')
        return len(results) >= count

    alert = 'An older recovery copy may remain. Retrying cleanup.'

    def warning():
        # A correct status must not mask a stale or more revealing footer.
        labels, _ = accessibility_snapshot()
        forbidden = ('An older recovery copy', 'Retrying cleanup.', 'Automatic recovery unavailable.',
                     'Save your work.', 'Could not clear the recovery copy.', 'Retrying automatically.',
                     'recovery directory changed', 'sync failed', 'rescan before retrying',
                     'Input/output error', 'os error', 'EIO', str(journal))
        check(not any(part in label for label in labels if label and label != alert
                      for part in forbidden),
              'Recovery alert exposed stale advice or private diagnostics')
        return alert in labels

    source = Path.cwd() / 'Recovery sync lens.json'
    original = (HERE.parents[1] / 'examples/singlet.json').read_bytes()
    with source.open('xb') as file:
        file.write(original)
    w.path('ctrl+alt+o', source)
    await_label(source.name)
    verify_labels('Saved', absent=('Unsaved',))
    w.key('ctrl+shift+f')
    await_label('RMS 13.108 µm')
    wait_for(lambda: synced(1), 'Checkpoint directory sync did not complete')
    draft, = journal.glob('meridian-*.draft')
    _, header, body = draft.read_bytes().split(b'\n', 2)
    header = json.loads(header)
    check(header['source'] == list(os.fsencode(source)), 'Wrong checkpoint source')
    expected = body[:header['model_len']]
    check(source.read_bytes() == original, 'Checkpoint changed the named project')
    verify_labels(source.name, 'Unsaved', 'RMS 13.108 µm')

    started = time.monotonic()
    w.key('ctrl+s')
    await_label('Project saved')
    wait_for(lambda: synced(2) and warning(), 'Missing recovery cleanup warning')
    verify_labels('Saved', 'Project saved', alert, absent=('Unsaved',))
    check(not draft.exists() and source.read_bytes() == expected,
          'Expected the saved prescription and an already unlinked journal')

    # The first retry is due after 2 seconds, the second after 4 more.
    wait_for(lambda: synced(3), 'No retry of the failed recovery directory sync')
    check(time.monotonic() - started >= 1.9, 'First retry skipped backoff')
    check(warning(), 'Recovery cleanup warning disappeared during retry')
    verify_labels('Saved', 'Project saved', alert, absent=('Unsaved',))
    wait_for(lambda: synced(4), 'No successful sync after the second failure')
    check(time.monotonic() - started >= 5.9, 'Second retry skipped backoff')
    wait_for(lambda: not warning(), 'Recovery warning remained after successful sync')
    verify_labels(source.name, 'Saved', 'Project saved', absent=('Unsaved', alert))
    w.gap(BEST)
    saved = source.read_bytes()
    check(saved == expected and isclose(json.loads(saved)['surfaces'][-1]['gap'], BEST,
                                        abs_tol=1e-6, rel_tol=0),
          'Recovery retries changed the saved bytes or detector gap')
    check(not any(journal.glob('meridian-*.draft')) and synced(4),
          'Recovery retry changed the journal inventory')
    print('Recovery sync confirmed after two failures, saved lens unchanged', flush=True)


@contextmanager
def session(binary, shots, *, sync_failure=None):
    launch = [binary]
    if sync_failure == 'recovery':
        # Only trace fsync on the recovery directory in this isolated profile.
        # Publish once, fail removal and its first retry, then observe success.
        target = Path.cwd() / 'XDG_DATA_HOME/meridian-optics/recovery-v1'
        target.mkdir(mode=0o700, parents=True)
        launch = ['strace', '-D', '-f', '-yy', '-P', target,
                  '-e', 'trace=fsync', '-e', 'inject=fsync:error=EIO:when=2..3',
                  '-o', Path(shots) / 'sync.trace', binary]
    elif sync_failure:
        # Start only this disposable child under strace. Filter on the
        # test-owned directory and detach at the failed call, before retry.
        root = Path.cwd() / PAIR_FOLDER
        target, nth = (root / 'current', 1) if sync_failure == 'role' else (root, 2)
        launch = ['strace', '-D', '-f', '-yy', '-P', target, f'--syscall-limit={nth}',
                  '-e', 'trace=fsync', '-e', f'inject=fsync:error=EIO:when={nth}',
                  '-o', Path(shots) / 'sync.trace', binary]
    app = subprocess.Popen(launch)
    try:
        window = Window(app, Path(shots))
        try:
            yield window
        except Exception:
            with suppress(Exception):
                window.capture('failure', None)
            raise
    finally:
        if app.poll() is None:
            app.terminate()
            try:
                app.wait(timeout=4)
            except subprocess.TimeoutExpired:
                app.kill()
                app.wait()


BEAM_KEY = 'ctrl+shift+b'
BEAM_ENTRY = 'Beam diameter (mm)'
LENGTH_ERROR = 'expected a finite length in m, mm or µm'


def beam_status(diameter, revision):
    # Independent singlet reference. Sample each ring at radial height
    # diameter/2 * sqrt((i + 0.5)/128) with the original detector gap.
    rays, rms = {10: (2048, '39.263'), 8: (2048, '19.939'), 25: (1312, '338.045')}[diameter]
    verify_labels(f'Beam {diameter:.3f} mm…', f'Revision {revision}',
                  f'{rays} / 2048 rays', f'RMS {rms} µm')


def beam_session(binary, shots, ime):
    data = Path(os.environ['XDG_DATA_HOME'])
    check(data == Path.cwd() / 'XDG_DATA_HOME' and Path(os.environ['HOME']) == Path.cwd() / 'HOME',
          'Beam recovery test requires the disposable profile')
    journal = data / 'meridian-optics/recovery-v1'
    source = Path.cwd() / 'eight mm.json'
    overfill = Path.cwd() / 'overfill.json'
    copy = Path.cwd() / 'recovered beam.json'
    raw = '−6.8e+ µm'

    def checkpoint(original, skip=None):
        for path in journal.glob('meridian-*.draft'):
            if path == skip:
                continue
            with suppress(FileNotFoundError):
                magic, meta, body = path.read_bytes().split(b'\n', 2)
                header = json.loads(meta)
                if magic != b'MERIDIAN-RECOVERY-2' or body[header['model_len']:-8] != raw.encode():
                    continue
                expected = list(os.fsencode(original)) if original else None
                check(header['source'] == expected, 'Wrong source in beam checkpoint')
                check(header['draft'] is None and header['beam_len'] == len(raw.encode()),
                      'Beam draft metadata changed')
                check(json.loads(body[:header['model_len']]) == model, 'Invalid beam changed model')
                check(not ((path.stat().st_mode | journal.stat().st_mode) & 0o077),
                      'Recovery data must be private')
                return path

    def save(w, path):
        w.path('ctrl+alt+s', path)
        wait_for(path.is_file, f'Could not save {path.name}')
        return json.loads(path.read_bytes())

    with session(binary, shots) as w:
        w.copy_heading()
        w.key(BEAM_KEY)
        w.expect('10')  # Automatically selected on entry
        w.expect('10', cut=True)
        w.key('ctrl+v')
        w.key('ctrl+a')
        w.expect('10')
        w.paste('0')
        w.key('Return')
        verify_labels('Incident beam', entry=(BEAM_ENTRY, 'beam diameter must be positive'))
        w.capture('beam-invalid')
        w.click(510, 491)  # Disabled Apply diameter
        w.click(640, 430)
        w.key('ctrl+a')
        w.expect('0')
        w.key('Escape')
        beam_status(10, 1)
        w.key(BEAM_KEY)
        w.paste('0.008 m')
        w.key('Return')
        w.capture('beam-eight')
        beam_status(8, 2)
        w.click(1190, 69)  # Beam…
        w.expect('8')
        w.paste('25 mm')
        w.click(510, 491)  # Apply diameter
        w.capture('beam-overfill')
        beam_status(25, 3)
        w.key('ctrl+z')
        beam_status(8, 4)
        w.key('ctrl+shift+z')
        beam_status(25, 5)
        w.key('ctrl+z')
        beam_status(8, 6)
        if ime:
            beam_pinyin(w)
        model = save(w, source)
        original, initial = source.read_bytes(), source.stat()
        check(model['object']['beam_diameter'] == 8, 'Incorrect beam conversion from metres')
        check([s['semi_diameter'] for s in model['surfaces']] == [10, 10], 'Apertures changed')
        check(model['surfaces'][1]['gap'] == float(INITIAL), 'Detector moved')
        w.key(BEAM_KEY)
        w.paste('25000 µm')
        w.key('Return')
        model['object']['beam_diameter'] = 25
        check(save(w, overfill) == model, 'Overfill changed more than the beam')
        w.path('ctrl+alt+o', source)
        beam_status(8, 1)
        w.key(BEAM_KEY)
        w.expect('8')
        w.paste('25')
        w.key('Return')
        beam_status(25, 2)
        w.key(BEAM_KEY)
        w.paste(raw)
        w.key('Return')
        verify_labels('Incident beam', entry=(BEAM_ENTRY, LENGTH_ERROR))
        crashed = wait_for(lambda: checkpoint(source), 'No pending beam checkpoint')
        w.capture('beam-before-interruption')
        w.process.kill()
        check(w.process.wait(timeout=6) == -signal.SIGKILL, 'Unexpected child exit')

    interrupted = crashed.read_bytes()
    with session(binary, shots) as w:
        w.click(415, 455)  # Open a copy
        restored = wait_for(lambda: checkpoint(None, crashed), 'No restored beam draft')
        w.capture('beam-restored')
        verify_labels('Incident beam', entry=(BEAM_ENTRY, LENGTH_ERROR))
        w.key('ctrl+a')
        w.expect(raw)
        w.key('Return', 'ctrl+a')
        w.expect(raw)
        w.key('Escape')
        check(save(w, copy) == model, 'Recovered copy lost the valid overfilled beam')
        wait_for(lambda: not restored.exists(), 'Saving left the restored draft behind')
    final = source.stat()
    check(source.read_bytes() == original and os.path.samestat(initial, final)
          and initial.st_mtime_ns == final.st_mtime_ns, 'Recovery changed the source')
    check(crashed.read_bytes() == interrupted, 'Restore changed the interrupted checkpoint')
    print('Beam edits, overfill, history, saved model and interrupted draft passed', flush=True)


@contextmanager
def pinyin_session(enabled):
    if not enabled:
        yield
        return
    os.environ['XMODIFIERS'] = '@im=fcitx'
    folder = Path(os.environ['XDG_CONFIG_HOME']) / 'fcitx5'
    folder.mkdir(mode=0o700)
    (folder / 'profile').write_text(
        '[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=pinyin\n\n'
        '[Groups/0/Items/0]\nName=keyboard-us\nLayout=\n\n'
        '[Groups/0/Items/1]\nName=pinyin\nLayout=\n\n[GroupOrder]\n0=Default\n')
    with open('fcitx.log', 'w') as log:
        process = subprocess.Popen(['fcitx5', '-D', '--ui', 'classicui', '--disable', 'all',
                                    '--enable', 'keyboard,pinyin,xcb,xim,classicui,punctuation,dbus,dbusfrontend'],
                                   stdout=log, stderr=log)
        try:
            command('gdbus', 'wait', '--session', 'org.fcitx.Fcitx5', '--timeout', '8', timeout=10)
            wait_for(lambda: '@server=fcitx' in command('xprop', '-root', 'XIM_SERVERS'), 'No XIM')
            yield
        finally:
            if process.poll() is None:
                process.terminate()
                with suppress(subprocess.TimeoutExpired):
                    process.wait(timeout=4)
                if process.poll() is None:
                    process.kill()
                    process.wait()


def unsaved_changes(w):
    # After the current lens changes, entry must focus the safe choice.
    new = 'Unsaved changes. Starting a new prescription will discard your edits.'
    opening = 'Unsaved changes. Opening another project will discard your edits.'
    keep, discard = 'Keep editing', 'Discard and continue'
    w.key('ctrl+shift+f')
    verify_labels('Unsaved', 'RMS 13.108 µm')
    w.key('ctrl+n')
    verify_labels(new, button=(keep, new))
    w.key('Escape')
    verify_labels('Unsaved', absent=(new, keep, discard))
    w.click(*RADIUS_CELL)
    w.key('0', 'Return')
    for keys in [('Tab', 'Escape'), ('Return',)]:
        w.key('ctrl+n')
        verify_labels('Unsaved', button=(keep, new), absent=(new,))
        w.key(*keys)
        verify_labels('Unsaved', absent=(new, keep, discard))
        w.key('ctrl+a')
        w.expect('0')
    w.key('Escape')
    w.expect('50')

    # Consent to Open, then cancel in the path field. Only a successful
    # Open should replace this unsaved prescription.
    w.key('ctrl+alt+o')
    verify_labels('Unsaved', button=(keep, opening))
    w.key('Tab')
    verify_labels('Unsaved', button=(discard, opening))
    w.key('Return')
    verify_labels('Open project', absent=(keep, discard, opening))
    w.key('Escape')
    verify_labels('Unsaved', 'RMS 13.108 µm', absent=(opening, 'Open project'))
    w.gap(BEST)
    w.key('ctrl+n')
    verify_labels('Unsaved', button=(keep, new))
    w.key('Tab')
    verify_labels('Unsaved', button=(discard, new))
    w.key('Return')
    verify_labels('Afocal', 'RMS 3535.534 µm', absent=('Unsaved', new, keep, discard))
    w.gap('5')
    journal = Path.cwd() / 'XDG_DATA_HOME/meridian-optics/recovery-v1'
    wait_for(lambda: not list(journal.glob('*.draft')), 'New left an unsaved checkpoint')
    print('U127 kept the invalid draft and unsaved focus until deliberate New', flush=True)


def resume_after_open(w):
    """Consent to replacement with a rejected paste still in the editor."""
    examples = HERE.parents[1] / 'examples'
    source = Path.cwd() / 'Unfinished lens.json'
    study = Path.cwd() / 'Imaging study.json'
    original = (examples / 'singlet.json').read_bytes()
    source.write_bytes(original)
    study.write_bytes((examples / 'crown.json').read_bytes())
    w.path('ctrl+alt+o', source)
    await_label(source.name)
    w.key('ctrl+shift+f')
    await_label('RMS 13.108 µm')
    w.click(180, 270)
    w.expect('-50')
    raw = '−8.125 mm\t42.8e+ µm'
    w.paste(raw)
    w.key('Return')
    verify_labels(PASTE_ERROR, 'No cells changed', entry=REJECTED_ENTRY)
    journal = Path.cwd() / 'XDG_DATA_HOME/meridian-optics/recovery-v1'

    def checkpoint():
        for path in journal.glob('meridian-*.draft'):
            with suppress(FileNotFoundError):
                data = path.read_bytes()
                if raw.encode() in data:
                    return data
        return None

    saved = wait_for(checkpoint, 'Missing checkpoint of the rejected paste')
    # Manual recovery is a separate modal from Open. Close it both ways
    # before replacing the document. Copy must work without a refocus click.
    for compact in (False, True):
        if compact:
            command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
            await_label('Plots')
        w.key('ctrl+a')
        w.expect(raw)
        w.click(36, 69)
        verify_labels('Recover a session…')
        w.click(86, 376)
        await_label('No interrupted sessions found.')
        verify_labels('Recover a session', 'Close')
        if compact:
            w.click(55, 350)
        else:
            w.key('Escape')
        verify_labels('Unsaved', 'No cells changed', entry=REJECTED_ENTRY,
                      absent=('Recover a session',))
        w.key('ctrl+a')
        w.expect(raw)
        check(checkpoint() == saved, 'Closing recovery changed the checkpoint')
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    await_label('RMS 13.108 µm')
    print('U131 resumed the rejected paste after Escape and Close in recovery', flush=True)

    opening = 'Unsaved changes. Opening another project will discard your edits.'
    for path in (None, Path.cwd() / 'Missing lens.json', study, source):
        w.key('ctrl+alt+o')
        verify_labels('Unsaved', button=('Keep editing', opening))
        w.key('Tab', 'Return')
        verify_labels('Open project', entry=('Project path', ''))
        if path is None:
            w.key('Escape')
        else:
            w.submit_path(path)
            if path == source:
                break
            await_label('Open failed')
        verify_labels(source.name, 'Unsaved', PASTE_ERROR, 'No cells changed',
                      'RMS 13.108 µm', entry=REJECTED_ENTRY, absent=('Open project',))
        w.key('ctrl+a')
        w.expect(raw)
        check(checkpoint() == saved, 'Unsuccessful Open changed the recovery copy')

    await_label('RMS 39.263 µm')
    verify_labels(source.name, 'Project opened', 'Saved',
                  absent=('Unsaved', 'No cells changed', PASTE_ERROR, 'Open failed'))
    w.gap(INITIAL)
    wait_for(lambda: not list(journal.glob('*.draft')), 'Open left a discarded draft')
    check(source.read_bytes() == original, 'Open changed the source lens')
    print('U128 returned to the rejected paste until a successful Open', flush=True)


def path_session(w, ime):
    check(Path(os.environ['HOME']) == Path.cwd() / 'HOME',
          'Path test requires the disposable profile')
    w.key('ctrl+alt+o')
    for previous, shortcut, title, shot in [
            ('Abandoned Open.json', 'ctrl+alt+s', 'Save project as', 'path-save-undo'),
            ('Abandoned Save As.json', 'ctrl+alt+o', 'Open project', 'path-open-undo')]:
        w.paste(previous)
        time.sleep(1.1)  # egui records an undo checkpoint after one second of stable text.
        w.key('Home')  # Repaint while the field is still focused.
        w.key('Escape')
        w.key(shortcut)
        w.key('ctrl+z')
        w.capture(shot)
        w.key('Return')  # The fresh field must still be empty.
        check(not Path(previous).exists(), 'Undo submitted a path from a cancelled dialog')
        verify_labels(title, entry=('Project path', ''))

    w.paste('Still open')
    w.key('ctrl+a')
    w.expect('Still open')
    w.key('Escape')
    # A cursor left on a label once replaced a focused editor's clipboard.
    w.copy_heading()
    w.key('ctrl+alt+s')
    draft = 'Keep this α path.json'
    w.paste(draft)
    w.key('ctrl+a')
    w.expect(draft)
    w.expect(draft, cut=True)
    w.key('ctrl+v')
    w.key('ctrl+a')
    w.expect(draft)
    w.paste('not permitted\nsecond line.json')
    w.key('Return')
    w.capture('path-rejected')
    error = 'Use one line without control or direction override characters.'
    verify_labels('Save project as', error, entry=('Project path', error))
    w.key('ctrl+a')
    w.expect(draft)
    check(not Path(draft).exists(), 'Rejected paste submitted the previous path')

    name = 'Étalon'
    w.paste(name)
    if ime:
        pinyin(w, 'nihao', 'Escape')
        verify_labels('Save project as', entry=('Project path', ''))
        w.key('ctrl+a')
        w.expect(name)
        w.key('End')
        pinyin(w, 'guangxue', '1')
        name += '光学'
        w.key('ctrl+a')
        w.expect(name)
        w.capture('path-ime')
        w.key('End')
    w.paste('.json')
    destination = Path(name + '.json')
    check(not destination.exists(), 'Path editing wrote without explicit confirmation')
    # The X11 input method reports Disabled after Tab leaves the entry.
    # Preserve button focus through that notification and Space's text event.
    w.key('Tab', 'shift+space')
    check(not destination.exists(), 'Modified Space activated the Save As button')
    w.key('space')
    wait_for(destination.is_file, 'Space on the focused Save As button did not save')
    expected = json.loads((HERE.parents[1] / 'examples/singlet.json').read_bytes())
    check(json.loads(destination.read_bytes()) == expected, 'Saved the wrong lens')
    w.capture('path-saved')
    verify_labels(destination.name)
    print('Project path undo, paste rejection and corrected Save As passed', flush=True)

    # A filename alone cannot distinguish a repaired copy from its source.
    def identify(path):
        resolved = str(path.resolve(strict=True))
        w.clipboard('unchanged marker')
        w.key('ctrl+alt+p')
        verify_labels('Current project path', resolved, button=('Close', resolved))
        check(command('xclip', '-selection', 'clipboard', '-o') == 'unchanged marker',
              'Inspecting a path replaced the clipboard')
        w.key('Escape')
        verify_labels(path.name, absent=('Current project path', resolved))

    identify(destination)
    copy = Path('Other folder') / destination.name
    copy.parent.mkdir()
    w.path('ctrl+alt+s', copy)
    wait_for(copy.is_file, 'Missing second project with the same name')
    identify(copy)
    w.path('ctrl+alt+s', destination)  # Existing file. Keep the second binding.
    verify_labels('Save As failed')
    identify(copy)
    check(copy.read_bytes() == destination.read_bytes()
          and json.loads(copy.read_bytes()) == expected, 'Changed a project while checking its path')
    print('Project path verified after Save As and a collision', flush=True)


def choose_ime(method):
    command('fcitx5-remote', '-s', method)
    wait_for(lambda: command('fcitx5-remote', '-n') == method, 'No ' + method)


def pinyin(w, keys, decision):
    def popup():
        result = subprocess.run(['xdotool', 'search', '--onlyvisible', '--name',
                                 '^Fcitx5 Input Window$'], stdout=subprocess.PIPE, timeout=2)
        return result.returncode == 0 and result.stdout

    choose_ime('pinyin')
    w.key(*keys)
    wait_for(popup, 'Pinyin candidate list missing')
    w.key(decision)
    wait_for(lambda: not popup(), 'Pinyin popup not dismissed')
    choose_ime('keyboard-us')


def beam_pinyin(w):
    w.key(BEAM_KEY)
    choose_ime('keyboard-us')
    w.key('8')
    pinyin(w, 'nihao', 'Escape')
    verify_labels('Incident beam', entry=(BEAM_ENTRY, ''))
    w.key('ctrl+a')
    w.expect('8')
    w.key('BackSpace')
    pinyin(w, 'guangxue', '1')
    w.key('Return')
    verify_labels('Incident beam', entry=(BEAM_ENTRY, LENGTH_ERROR))
    w.key('ctrl+a')
    w.expect('光学')
    w.capture('beam-ime-invalid')
    w.key('Escape')
    beam_status(8, 6)
    print('XIM cancellation and committed Unicode input survived exactly', flush=True)


def check_study_export(folder, paired):
    # +6° and F describe the visible selection. Every field and line still belongs in the files.
    manifest = json.loads((folder / 'study.json').read_bytes())
    check((manifest['format'], manifest['index_base'], manifest['field'], manifest['line'])
          == ('meridian-study-1', 0, 3, 0), 'Wrong exported study or selection')
    designs = {'current': 'achromat.json'}
    if paired:
        designs['reference'] = 'crown.json'
    else:
        check(manifest['reference'] is None and not (folder / 'reference').exists(),
              'An unpinned study exported a stale reference')
    check(manifest['metrics'] == 'metrics.csv', 'Missing metrics table')
    with (folder / 'metrics.csv').open(encoding='utf-8', newline='') as src:
        rows = list(csv.DictReader(src))
    keys = Counter((row['role'], row['field'], row['line']) for row in rows)
    check(keys == Counter((role, str(i), line) for role in designs
                          for i in range(4) for line in ('', '0', '1', '2')),
          'Metrics must cover every field, combined spectrum and line exactly once')
    for role, file in designs.items():
        check(manifest[role] == f'{role}/summary.json', f'Incorrect {role} link')
        source = json.loads((HERE.parents[1] / 'examples' / file).read_bytes())
        exported = json.loads((folder / role / 'prescription.json').read_bytes())
        report = json.loads((folder / role / 'summary.json').read_bytes())
        check(manifest['inputs'][role] == exported == source and report['project'] == source['name'],
              f'Incorrect {role} prescription or summary')
        selected = next(r for r in rows if (r['role'], r['field'], r['line']) == (role, '3', '0'))
        rms, dy = (56.981, 0.273) if role == 'current' else (89.363, -2.453)
        check(isclose(float(selected['rms_radius_m']) * 1e6, rms, abs_tol=0.0005)
              and isclose(float(selected['delta_y_m']) * 1e6, dy, abs_tol=0.0005),
              f'Exported {role} F-line metrics disagree with the plotted selection')
    if paired:
        runpy.run_path(str(HERE.parents[1] / 'tools/desktop_pair.py'))['verify_pair'](folder)
    else:
        with (folder / 'current/rays.csv').open(encoding='utf-8', newline='') as src:
            rays = Counter((r['field'], r['line'], r['kind']) for r in csv.DictReader(src))
        check(rays == {(str(i), str(j), kind): n for i in range(4) for j in range(3)
                       for kind, n in [('area', 512), ('chief', 1), ('fan', 21)]},
              'Missing or duplicated current ray records')


PAIR_FOLDER = 'Étalon · λ'


def retry_sync_error(w, destination):
    w.submit_path(destination)
    message = ('Could not export the study. Folder sync failed. Check the destination '
               'before retrying. (Input/output error (os error 5))')
    await_label(message)
    verify_labels(message, 'Export imaging study', 'Export', entry=('New output folder', ''),
                  absent=('Study exported', 'Done'))
    check(not destination.exists(), 'Failed sync left the test bundle behind')
    trace = (w.shots / 'sync.trace').read_text()
    check(trace.count('INJECTED') == 1 and 'EIO' in trace, 'Expected one injected sync error')
    w.capture('study-folder-error')
    w.key('ctrl+a')
    w.expect(str(destination))
    w.key('Return')


def field_trial(w, original, snapshot):
    """Edit a weighted, off-axis achromat on a copy. Recompute from its record."""
    source = Path.cwd() / 'Mixed spectrum.json'
    destination = Path.cwd() / 'Two fields'
    project = json.loads((HERE.parents[1] / 'examples/achromat.json').read_bytes())
    project['imaging'] = {
        'fields': [{'angle_deg': a, 'weight': 1} for a in (-3, 3)],
        'reference_line': 0,
    }
    for line, weight in zip(project['wavelengths'], (2, 1, 3), strict=True):
        line['weight'] = weight
    source.write_text(json.dumps(project))
    original[source] = snapshot(source)
    w.path('ctrl+alt+o', source)
    await_label('14.5069 µm')
    w.key('ctrl+Right', 'ctrl+shift+f')
    verify_labels('Try different fields', entry=('Field 2 angle (degrees)', ''))
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    w.key('ctrl+a')
    w.paste('90')
    w.key('Return')
    w.capture('study-field-invalid', (510, 570))
    verify_labels('Field 2 needs an angle strictly between −90° and 90°.',
                  entry=('Field 2 angle (degrees)', ''))
    w.key('ctrl+a')
    w.paste('6')
    w.key('Tab', 'ctrl+a')
    w.paste('0')
    w.key('Return')
    verify_labels('Field 2 needs a positive weight.', entry=('Field 2 weight', ''))
    w.key('ctrl+a')
    w.paste('3')
    w.capture('study-field-input', (510, 570))
    w.key('Return')
    trial = 'Field trial · original unchanged'
    await_label(trial)
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    w.capture('study-field-result')
    values = ('Field 2   6°   ·   All', 'Weight 3', 'Reference   F   486.1327 nm',
              '50.3565 µm', '57.54 µm', '1536 of 1536 hits shown')
    verify_labels(trial, *values)

    w.key('ctrl+shift+e')
    w.submit_path(destination)
    marker = destination / 'study.json'
    wait_for(lambda: marker.is_file() and marker.stat().st_size, 'Field trial export failed')
    await_label('Study exported')
    record = json.loads(marker.read_bytes())
    embedded = json.loads((destination / 'current/prescription.json').read_bytes())
    project['imaging']['fields'][1] = {'angle_deg': 6, 'weight': 3}
    check(record['inputs']['current'] == embedded == project,
          'The copy must change only the requested field angle and weight')
    check((record['field'], record['line'], record['reference']) == (1, None, None),
          'Field trial exported a stale selection or reference')
    w.key('Return', 'ctrl+Left', 'ctrl+Down')
    w.path('ctrl+alt+o', marker)
    await_label('Recomputed from embedded prescriptions')
    w.capture('study-field-reopened')
    verify_labels('Recomputed from embedded prescriptions', *values, absent=(trial,))
    check(snapshot(source) == original[source], 'Field trial changed its source file')


def spectrum_trial(w, original, snapshot):
    """Show C while F is the reference. Restore both independently."""
    source = HERE.parents[1] / 'examples/achromat.json'
    original[source] = snapshot(source)
    w.path('ctrl+alt+o', source)
    await_label('27.6723 µm')
    w.key('ctrl+Left', 'ctrl+Up')  # +6°, C
    selection = 'Field 4   6°   ·   C'
    verify_labels(selection, '57.43 µm', 'Reference   d   587.5618 nm')
    w.key('ctrl+shift+l')
    verify_labels('Try a different spectrum', entry=('Line 3 weight', ''))
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    w.key('ctrl+a')
    w.paste('3')
    w.click(270, 302)
    w.key('ctrl+a')
    w.paste('1')
    w.click(270, 270)
    w.key('ctrl+a')
    w.paste('0')
    w.key('Return')
    verify_labels('Line 1 needs a positive weight.', entry=('Line 1 weight', ''))
    # I34. A valid decimal can still underflow when divided among rays.
    # Correct the retained draft after the worker's rejection.
    w.key('ctrl+a')
    w.paste('1e-322')
    w.key('Return')
    await_label('Could not trace this spectrum. imaging: normalized sample weight outside '
                'numerical range. Check field 1 and line 1 against the other weights.')
    w.capture('study-spectrum-range', (510, 570))
    w.click(270, 265)
    w.key('ctrl+a')
    w.paste('2')
    w.click(389, 270)  # F becomes the reference. Keep the C plot.
    w.capture('study-spectrum-input', (510, 570))
    w.click(424, 435)
    trial = 'Spectrum trial · original unchanged'
    await_label(trial)
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    w.capture('study-spectrum-c')
    values = (selection, '57.43 µm', 'Weight 3', '27.3282 µm', 'Reference   F   486.1327 nm')
    verify_labels(trial, *values)

    # Export at C. Reload after deliberately changing the displayed line.
    folder = Path.cwd() / 'Weighted spectrum'
    w.key('ctrl+shift+e')
    w.submit_path(folder)
    marker = folder / 'study.json'
    wait_for(lambda: marker.is_file() and marker.stat().st_size, 'Spectrum export failed')
    await_label('Study exported')
    saved = json.loads(marker.read_bytes())
    expected = json.loads(source.read_bytes())
    for line, weight in zip(expected['wavelengths'], (2, 1, 3), strict=True):
        line['weight'] = weight
    expected['imaging']['reference_line'] = 0
    check((saved['field'], saved['line'], saved['reference']) == (3, 2, None)
          and saved['inputs']['current'] == expected,
          'Export mixed up the plotted line, reference line or spectral weights')
    w.key('Return', 'ctrl+Down')
    w.path('ctrl+alt+o', marker)
    await_label('Recomputed from embedded prescriptions')
    verify_labels('Recomputed from embedded prescriptions', *values, absent=(trial,))
    w.key('ctrl+Down')
    w.capture('study-spectrum-f')
    verify_labels('57.54 µm', '27.3282 µm', '-0.1908 %', 'Reference   F   486.1327 nm')

    # Only the reference changes. The centroid distortion changes, the spot stays.
    w.key('ctrl+shift+l')
    verify_labels('Try a different spectrum', entry=('Line 1 weight', ''))
    w.key('Tab', 'Tab', 'Tab', 'space')
    w.key('Tab', 'Return')
    await_label(trial)
    w.capture('study-spectrum-d')
    verify_labels('57.54 µm', '27.3282 µm', '-0.1340 %', 'Reference   d   587.5618 nm')
    # Compare actual image pixels away from headings, toggles and scrollbars.
    region = '450x450+385+275'
    first = w.fingerprint('study-spectrum-f', region)
    second = w.fingerprint('study-spectrum-d', region)
    check(first[0] < 0.45 and first == second,
          'The reference line alone must leave the visible spot unchanged')
    check(snapshot(source) == original[source], 'Spectrum trial changed the source file')


def focus_trial(w, original, snapshot):
    """One gap per study. The line shown, paraxial reference and pin stay independent."""
    stock = HERE.parents[1] / 'examples/achromat.json'
    original[stock] = snapshot(stock)
    w.path('ctrl+alt+o', stock)
    await_label('27.6723 µm')
    w.key('ctrl+Right')
    w.click(673, 67)  # Focus…
    await_label('Focus a study copy')
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    w.capture('study-focus-dialog', (510, 570))
    verify_labels('94.938860 mm', '95.368450 mm', 'Back focal length at reference d · 587.5618 nm',
                  button=('Pin & compare', ''))
    w.key('Escape')
    verify_labels('1.026 µm', '27.6723 µm', absent=('Focus a study copy', 'Unpin'))
    w.key('ctrl+shift+p')
    await_label('Pin & compare')
    w.key('Return')
    minimum = 'Minimum RMS copy · All fields RMS   27.6723 → 22.5446 µm'
    await_label(minimum)
    w.capture('study-focus-compact', (510, 570))
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    w.capture('study-focus-trial')
    verify_labels(minimum, '1.026 µm', '16.172 µm', 'Detector z  103.39 mm',
                  'Detector z  102.93886 mm', 'Field 2   0°   ·   All')
    # An existing pin stays on the left even after a second focus move.
    w.key('ctrl+shift+p')
    await_label('Already at 94.938860 mm')
    verify_labels('95.368450 mm', button=('Compare', ''))
    w.key('Return')
    paraxial = 'Paraxial copy · All fields RMS   27.6723 → 27.2350 µm'
    await_label(paraxial)
    verify_labels('1.026 µm', '1.375 µm', 'Detector z  103.39 mm', 'Detector z  103.36845 mm')
    w.key('ctrl+shift+r')

    source = Path.cwd() / 'Weighted achromat.json'
    project = json.loads(stock.read_bytes())
    project['imaging'] = {'reference_line': 0, 'fields': [
        {'angle_deg': -3, 'weight': 1}, {'angle_deg': 6, 'weight': 3}]}
    for line, weight in zip(project['wavelengths'], (2, 1, 3), strict=True):
        line['weight'] = weight
    source.write_text(json.dumps(project))
    original[source] = snapshot(source)
    w.path('ctrl+alt+o', source)
    await_label('50.3565 µm')
    w.key('ctrl+Right', 'ctrl+Up', 'ctrl+shift+d', 'ctrl+shift+p')
    await_label('Focus a study copy')
    w.key('Down')
    verify_labels('94.189363 mm', '95.418576 mm', 'Back focal length at reference F · 486.1327 nm',
                  button=('Pin & compare', ''))
    w.key('Return')
    await_label('Paraxial copy · All fields RMS   50.3565 → 51.2347 µm')
    selection = ('Field 2   6°   ·   C', 'Reference   F   486.1327 nm', 'Weight 3')
    w.capture('study-focus-paraxial-fan')

    def chief_labels(field, half, angle):
        return tuple(f'{role} ray fan. Cemented achromat · 100 mm. {field}. C 656.2725 nm. '
                     f'Stop y ±5 mm. Δy ±{half} µm. 21 departures. Image-space chief angle {angle}°.'
                     for role in ('Reference', 'Current'))

    chiefs = chief_labels('Field 2, 6°', 200, '+5.946721')
    verify_labels(*selection, '21 departures', 'Detector z  103.418576 mm', *chiefs)
    w.key('ctrl+shift+d', 'ctrl+shift+p')
    await_label('Already at 95.418576 mm')
    w.key('Return')
    trial = 'Minimum RMS copy · All fields RMS   50.3565 → 26.1447 µm'
    await_label(trial)
    pair = (*selection, '57.43 µm', '24.207 µm', 'Detector z  103.39 mm',
            'Detector z  102.189363 mm')
    w.capture('study-focus-weighted-c')
    verify_labels(trial, *pair)

    folder = Path.cwd() / 'Focused pair'
    w.key('ctrl+shift+e')
    w.submit_path(folder)
    marker = folder / 'study.json'
    await_label('Study exported')
    manifest = json.loads(marker.read_bytes())
    check((manifest['field'], manifest['line']) == (1, 2), 'Lost +6° or C selection')
    def replay(root):
        report = command(sys.executable, '-B', HERE.parents[1] / 'tools/focus_pair.py', root, timeout=30)
        print(report, flush=True)

    def saved_study():
        return {p.relative_to(folder): snapshot(p) for p in folder.rglob('*') if p.is_file()}

    replay(folder)
    preserved = saved_study()
    # Independent skew projections in docs/common-focus.md. Compare all
    # fields, including the one whose image got worse at the new detector.
    planes = {}
    for role, gap, overall, fields in (
            ('reference', 95.39, 50.356549141171, (14.506914367274, 57.540355696877)),
            ('current', 94.189363124199, 26.144685219048, (30.934853861928, 24.339358231431))):
        embedded = manifest['inputs'][role]
        check(embedded == json.loads((folder / role / 'prescription.json').read_bytes()),
              f'{role} prescription disagrees with the manifest')
        stored = embedded['surfaces'][-1]['gap']
        embedded['surfaces'][-1]['gap'] = 95.39
        check(embedded == project and isclose(stored, gap, rel_tol=0, abs_tol=1e-9),
              f'Unexpected {role} detector gap or prescription change')
        summary = json.loads((folder / role / 'summary.json').read_bytes())
        planes[role] = summary
        radii = [summary['rms_radius_m']]
        radii.extend(f['combined']['current']['rms_radius_m'] for f in summary['fields'])
        check(all(isclose(a * 1e6, b, rel_tol=0, abs_tol=1e-8)
                  for a, b in zip(radii, (overall, *fields), strict=True)),
              f'Wrong {role} weighted or individual RMS')
    # In image space the chief ray follows a straight line. Subtract
    # nearer from farther to keep +z forward, irrespective of pin order.
    near, far = sorted(planes.values(), key=lambda plane: plane['sensor_z_m'])
    dz = far['sensor_z_m'] - near['sensor_z_m']
    for field, angles in enumerate(((-2.974947475859, -2.974007275789, -2.973668140452),
                                    (5.949291666435, 5.947402657833, 5.946721473610))):
        for index, expected in enumerate(angles):
            lo, hi = (s['fields'][field]['lines'][index]['chief_m'][1] for s in (near, far))
            check(isclose(degrees(atan2(hi - lo, dz)), expected, abs_tol=1e-9, rel_tol=0),
                  f'Chief angle disagrees with exported planes at field {field}, line {index}')
    w.key('Return', 'ctrl+shift+r', 'ctrl+Left', 'ctrl+Down')
    w.path('ctrl+alt+o', marker)
    await_label('Recomputed from embedded prescriptions')
    verify_labels(*pair, absent=(trial,))
    reopened = Path.cwd() / 'Focused pair reopened'
    w.key('ctrl+shift+e')
    w.submit_path(reopened)
    await_label('Study exported')
    replay(reopened)
    check(saved_study() == preserved, 'Reopening or exporting modified the pinned study')
    w.key('Return', 'ctrl+shift+d')
    w.capture('chief-reopened')
    verify_labels(*selection, *chiefs)
    w.key('ctrl+Left')
    w.capture('chief-negative')
    verify_labels('Field 1   -3°   ·   C', *chief_labels('Field 1, -3°', 60, '-2.973668'),
                  absent=chiefs)
    w.key('ctrl+shift+d', 'ctrl+Down')
    w.capture('study-focus-weighted-minus')
    verify_labels('14.507 µm', '30.935 µm', 'Field 1   -3°   ·   All')
    w.key('ctrl+shift+r')
    check(snapshot(source) == original[source], 'Focus changed the source file')


def unavailable_focus(w, original, snapshot):
    """With no sampled light, never offer a provisional focus or drop the study."""
    source = Path.cwd() / 'Dark pupil.json'
    project = json.loads((HERE.parents[1] / 'examples/crown.json').read_bytes())
    project['name'] = 'Dark sampled pupil'
    project['surfaces'][1]['semi_diameter'] = 0.01
    project['imaging']['fields'] = [{'angle_deg': 0, 'weight': 1}]
    source.write_text(json.dumps(project))
    original[source] = snapshot(source)
    w.path('ctrl+alt+o', source)
    await_label('No transmitted area samples at this setting.')
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    w.key('ctrl+shift+p')
    w.capture('study-focus-dark', (510, 570))
    verify_labels('Focus a study copy', 'No transmitted area rays', button=('Close', ''),
                  absent=('Pin & compare', 'Compare'))
    w.key('Return')
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    await_label('Pin reference')
    verify_labels('Dark sampled pupil', absent=('Focus a study copy', 'Unpin'))


def study_session(w, *, sync_failure=None):
    check(Path(os.environ['HOME']) == Path.cwd() / 'HOME',
          'Study test requires the disposable profile')
    journal = Path.cwd() / 'XDG_DATA_HOME/meridian-optics/recovery-v1'
    lens = Path.cwd() / 'Edited lens.json'
    external = Path.cwd() / 'Read only imaging.json'
    malformed = Path.cwd() / 'Invalid study.json'
    model = json.loads((HERE.parents[1] / 'examples/crown.json').read_bytes())
    model['name'] = 'Typed path study'
    external.write_text(json.dumps(model))
    malformed.write_bytes(b'{"schema":')
    mismatch = Path.cwd() / 'Different sampling.json'
    analysis = dict(model['analysis'], azimuths=8)
    mismatch.write_text(json.dumps(dict(model, name='Different sampling', analysis=analysis)))

    def snapshot(path):
        return path.read_bytes(), path.stat().st_mtime_ns

    w.path('ctrl+alt+s', lens)
    wait_for(lens.is_file, 'Could not save the editable lens')
    original = {path: snapshot(path) for path in (lens, external, malformed, mismatch)}
    w.click(*RADIUS_CELL)
    w.expect('50')
    w.key('Return')
    w.paste('51.125')
    w.key('Return')
    w.expect('51.125')
    verify_labels(lens.name, 'Unsaved')

    # Accessibility nodes can survive outside the viewport. Also require
    # a visible dark chart with different pixels for each optical state.
    charts = set()

    def sample(name):
        w.capture(name)
        return w.fingerprint(name, '360x350+445+284')

    def study(name, *expected, absent=()):
        def changed():
            mean, digest = sample(name)
            if mean >= 0.45 or digest in charts:
                return False
            charts.add(digest)
            return True

        wait_for(changed, f'Missing or unchanged geometric spot in {name}')
        verify_labels('Read-only', 'Back to editor', 'Geometric spot', *expected, absent=absent)

    w.key('ctrl+shift+i')
    study('study-crown', 'Crown singlet · 100 mm', '35.1026 µm', '20.856 µm')

    def pair(name, field, line, scale, count, crown_rms, achromat_rms,
             *line_details, compact=False):
        size = (510, 570) if compact else (1280, 820)
        left, right, top = (52, 278, 344) if compact else (129, 751, 432)

        def rendered():
            w.capture(name, size)
            panels = [w.fingerprint(name, f'180x180+{x}+{top}') for x in (left, right)]
            fresh = {digest for mean, digest in panels if mean < 0.45}
            if len(fresh) != 2 or charts.intersection(fresh):
                return False
            charts.update(fresh)
            return True

        wait_for(rendered, f'Missing, identical or unchanged spot charts in {name}')
        names = ('Crown singlet · 100 mm', 'Cemented achromat · 100 mm')
        chart = (
            chart_label('Reference', names[0], field, line,
                             crown_rms, scale, count),
            chart_label('Current', names[1], field, line,
                             achromat_rms, scale, count),
        )
        axes = f'±{scale} µm on both axes'
        verify_labels('Read-only', 'Unpin', 'Shared scale', axes, 'Detector z  103.39 mm',
                      *names, *chart, crown_rms, achromat_rms, *line_details)

    w.key('ctrl+shift+r')  # Pin the on-axis crown as reference.
    w.click(348, 67)
    pair('study-pair-axis', 1, None, 80, 1536, '20.856 µm', '1.026 µm')
    w.key('ctrl+Right')
    w.key('ctrl+Right')
    pair('study-pair-six', 3, None, 200, 1536, '61.419 µm', '58.092 µm')
    w.key('ctrl+Down')  # F stays on the all-lines scale.
    six_f = ('89.363 µm', '56.981 µm', 'F  486.1327 nm',
             'Δy vs all lines', '−2.453 µm', '+0.273 µm')
    pair('study-pair-six-f', 3, 0, 200, 512, *six_f)
    # RMS about each line's own centroid, from the 512 v1 area hits per role.
    w.key('ctrl+Down')
    pair('study-pair-six-d', 3, 1, 200, 512, '53.062 µm', '58.965 µm', 'd  587.5618 nm')
    w.key('ctrl+Down')
    pair('study-pair-six-c', 3, 2, 200, 512, '38.25 µm', '57.43 µm', 'C  656.2725 nm')
    w.key('ctrl+Up', 'ctrl+Up')
    verify_labels(*six_f)

    def inspect_fans(source, compact=False):
        size = (510, 570) if compact else (1280, 820)
        left, right, top = (52, 278, 344) if compact else (129, 751, 432)

        def panels(name):
            return [w.fingerprint(name, f'180x180+{x}+{top}') for x in (left, right)]

        baseline = panels(source)
        w.key('ctrl+shift+d')
        fan = source + '-fan'
        w.capture(fan, size)
        curves = panels(fan)
        check(len({digest for mean, digest in curves if mean < 0.45}) == 2
              and all(a != b for a, b in zip(baseline, curves)),
              f'Missing, identical or unchanged fans in {fan}')
        names = ('Reference ray fan. Crown singlet · 100 mm.',
                 'Current ray fan. Cemented achromat · 100 mm.')
        suffix = (' Field 4, 6°. F 486.1327 nm. Stop y ±5 mm. '
                  'Δy ±250 µm. 21 departures.')
        angles = ('+5.857672', '+5.949292')
        chiefs = tuple(f'{n}{suffix} Image-space chief angle {a}°.'
                       for n, a in zip(names, angles, strict=True))
        verify_labels('Read-only', 'Unpin', 'Ray fan', 'Stop y ±5 mm',
                      'Δy ±250 µm', 'F  486.1327 nm', *chiefs,
                      absent=('±200 µm on both axes',))
        if not compact:
            w.key('ctrl+Up')
            w.capture('study-fan-all')
            verify_labels('Δy ±250 µm', '63 departures', absent=('21 departures', *chiefs))
            w.key('ctrl+Down')
            verify_labels(*chiefs)
        w.key('ctrl+shift+d')
        restored = source + '-restored'
        w.capture(restored, size)
        check(panels(restored) == baseline, f'Fans did not restore the plots in {source}')
        verify_labels('Shared scale', '±200 µm on both axes', *six_f,
                      absent=('Δy ±250 µm',))
        return chiefs

    six_f_chiefs = inspect_fans('study-pair-six-f')

    def export(path, paired, prefix='study-export'):
        if sync_failure and path == both:
            retry_sync_error(w, path)
        else:
            w.submit_path(path)
        marker = path / 'study.json'
        wait_for(lambda: marker.is_file() and marker.stat().st_size, f'No export at {path}')
        w.capture(prefix + ('-pair' if paired else '-single'))
        verify_labels('Study exported', 'Done')
        check_study_export(path, paired)
        w.key('Escape' if paired else 'Return')  # Done receives focus on success.

    both = Path.cwd() / PAIR_FOLDER
    w.key('ctrl+shift+e')
    w.key('Return')  # An empty path cannot submit.
    w.capture('study-export-entry')
    verify_labels('Export imaging study', 'All fields and wavelengths', 'Choose parent…',
                  'Reference   ·   Crown singlet · 100 mm',
                  'Current   ·   Cemented achromat · 100 mm',
                  entry=('New output folder', ''))
    export(both, True)
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    pair('study-pair-compact', 3, 0, 200, 512, *six_f, compact=True)
    inspect_fans('study-pair-compact', compact=True)
    w.click(226, 23)  # Export… at the minimum width
    abandoned = Path('Cancelled output')
    w.paste(str(abandoned))
    w.key('ctrl+o', 'ctrl+a')  # Open must not reach the study through the modal.
    w.expect(str(abandoned))
    w.capture('study-export-compact', (510, 570))
    verify_labels('Export imaging study', 'New output folder', 'Cancel')
    w.key('Escape')
    check(not abandoned.exists(), 'Cancelling created the destination')
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    w.key('ctrl+shift+r')  # Unpin without replacing the current achromat.
    study('study-unpinned', 'Pin reference', 'Cemented achromat · 100 mm',
          '56.981 µm', '±150 µm on both axes')

    def saved_pair():
        return {p.relative_to(both): snapshot(p) for p in both.rglob('*') if p.is_file()}

    preserved = saved_pair()
    w.key('ctrl+shift+e')
    w.submit_path(both)
    w.capture('study-export-conflict')
    verify_labels('That path already exists. Choose a new folder.')
    w.key('ctrl+a')
    w.expect(str(both))
    single = Path('Étalon single')
    export(single, False)  # Retry in the same dialog, now with a relative path.
    check(saved_pair() == preserved, 'Export collision changed the original study')
    for name in ('prescription.json', 'summary.json', 'rays.csv'):
        check((single / 'current' / name).read_bytes() == preserved[Path('current') / name][0],
              f'Unpinning changed the exported {name}')
    w.click(287, 67)
    study('study-crown-six-f', 'Crown singlet · 100 mm', '89.363 µm')
    w.key('ctrl+Left', 'ctrl+Up')  # +3° and all wavelengths
    study('study-crown-field', '27.557 µm', '1536 of 1536 hits shown')
    w.key('ctrl+Down')  # F
    study('study-crown-f', 'F  486.1327 nm', '50.235 µm', '512 of 512 hits shown')
    w.click(348, 67)  # Achromat keeps the field and line selection.
    study('study-achromat-f', 'Cemented achromat · 100 mm', 'F  486.1327 nm', '13.908 µm')
    w.key('ctrl+Left', 'ctrl+Up')  # On axis and all wavelengths
    study('study-achromat', '27.6723 µm', '1.026 µm', '1536 of 1536 hits shown')
    command('xdotool', 'windowsize', '--sync', w.id, '770', '600')
    light = w.capture('study-narrow', (770, 600))
    w.key('ctrl+alt+d')
    dark = w.capture('study-dark', (770, 600))
    check(light - dark > 0.1, 'Dark mode did not update the study')
    verify_labels('Read-only', 'Back to editor', 'Light', 'Geometric spot')
    command('xdotool', 'mousemove', '--window', w.id, '360', '390')
    command('xdotool', 'click', '--repeat', '3', '--delay', '50', '5')
    w.park()
    w.capture('study-scrolled', (770, 600))
    w.key('ctrl+alt+d')
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')

    # Move the records alone. The reports, CSVs and projects stay behind.
    portable = Path.cwd() / 'Portable λ'
    portable.mkdir()
    recomputed = 'Recomputed from embedded prescriptions'
    selection = 'Field 4   6°   ·   F'
    for folder, kind in [(both, 'pair'), (single, 'single')]:
        record = (folder / 'study.json').rename(portable / f'{kind}.json')
        original[record] = snapshot(record)
        w.path('ctrl+alt+o', record)
        if folder == both:
            pair('study-reopen-pair', 3, 0, 200, 512, *six_f, recomputed, selection)
            # At +6° the crown F spot extends farther above the axis. Check
            # the marks in the upper strip of each chart to catch swapped roles.
            left, right = [w.fingerprint('study-reopen-pair', f'88x44+{x}+385')[0]
                           for x in (175, 797)]
            check(left > right + 0.02, 'Expected the wider crown F spot on the left')
            w.key('ctrl+shift+d')
            verify_labels(recomputed, selection, *six_f_chiefs)
            fan_folder = Path.cwd() / 'Ray fan pair'
            w.path('ctrl+shift+e', fan_folder)
            await_label('Study exported')
            runpy.run_path(str(HERE.parents[1] / 'tools/desktop_pair.py'))['verify_pair'](fan_folder)
            fan = (fan_folder / 'study.json').rename(portable / 'fan.json')
            original[fan] = snapshot(fan)
            expected = dict(json.loads(record.read_bytes()),
                            format='meridian-study-2', diagram='ray_fan')
            check(json.loads(fan.read_bytes()) == expected,
                  'Switching to Ray fan changed the study inputs or lost the diagram')
            # Each record must replace the previous diagram, even with identical optics.
            w.key('Return', 'ctrl+shift+d', 'ctrl+shift+r', 'ctrl+Left', 'ctrl+Down')
            verify_labels('Pin reference', 'Geometric spot', 'd  587.5618 nm')
            w.path('ctrl+alt+o', fan)
            await_label(six_f_chiefs[0])
            w.capture('study-reopen-fan')
            verify_labels(recomputed, selection, 'Unpin', *six_f_chiefs,
                          absent=('±200 µm on both axes',))
            w.path('ctrl+alt+o', record)
            await_label('±200 µm on both axes')
            verify_labels(recomputed, selection, *six_f, absent=six_f_chiefs)
            w.capture('study-reopen-spot')
            for x in (129, 751):
                region = f'180x180+{x}+432'
                spot = w.fingerprint('study-reopen-pair', region)
                curve = w.fingerprint('study-reopen-fan', region)
                check(curve[0] < 0.45 and curve != spot == w.fingerprint('study-reopen-spot', region),
                      'Expected Spot → Ray fan → Spot on both reopened plots')
        else:
            study('study-reopen-single', recomputed, selection, 'Pin reference',
                  'Cemented achromat · 100 mm', '56.981 µm', '±150 µm on both axes')
        # Check field, wavelength and roles independently of accessibility.
        w.key('ctrl+shift+e')
        export(Path('Recomputed ' + kind), folder == both, 'study-reexport')
        if folder == both:
            w.key('ctrl+Left', 'ctrl+Up')  # The single must replace the selection and pin.

    for key in ('reference', 'line'):
        damaged = json.loads((portable / 'pair.json').read_bytes())
        if key == 'reference':
            damaged['inputs']['reference']['schema']['minor'] = 0
            reason = 'inputs.reference: expected a version 1.1 imaging project'
        else:
            damaged['line'] = 3
            reason = 'line: selected wavelength is outside the study'
        path = portable / f'Bad {key}.json'
        path.write_text(json.dumps(damaged))
        original[path] = snapshot(path)
        w.path('ctrl+alt+o', path)
        check(sample('study-invalid-' + key)[0] > 0.85, f'Bad {key} left a stale plot')
        verify_labels('Study unavailable', 'Retry', 'Could not open the study. ' + reason,
                      absent=(recomputed,))

    w.path('ctrl+alt+o', external.name)
    study('study-file', model['name'], '35.1026 µm', '27.557 µm', absent=(recomputed,))
    wait_for(lambda: any(journal.glob('meridian-*.draft')),
             'Study lost the recovery checkpoint of the unsaved lens')
    w.key('ctrl+shift+r')
    w.path('ctrl+alt+o', mismatch.name)
    study('study-mismatch', 'Unpin', 'Different sampling',
          'Showing one study. The stop sampling patterns differ.', '768 of 768 hits shown')
    w.key('ctrl+shift+r')

    # Equal area hits can conceal a clipped rim. Only the pinned role clips.
    narrow = Path.cwd() / 'Clipped rim.json'
    clear = Path.cwd() / 'Clear rim.json'
    clipped = json.loads(external.read_bytes())
    clipped['name'] = 'Crown with 8 mm rear semi-diameter'
    clear.write_text(json.dumps(clipped))
    original[clear] = snapshot(clear)
    clipped['name'] = 'Crown with 4.925 mm rear semi-diameter'
    clipped['surfaces'][2]['semi_diameter'] = 4.925
    narrow.write_text(json.dumps(clipped))
    original[narrow] = snapshot(narrow)
    warning = '6 blocked fan probes · refine pupil sampling'
    paired_warning = 'Reference · ' + warning
    w.path('ctrl+alt+o', narrow)
    await_label('27.34 µm')
    verify_labels('97.46%', absent=(warning,))
    w.key('ctrl+Right')  # On axis every area sample passes.
    w.capture('study-rim')
    verify_labels('20.856 µm', 'Sampled flux', '100.00%', warning, '1536 of 1536 hits shown')
    w.key('ctrl+shift+p')
    await_label('Focus a study copy')
    verify_labels('Some rays are blocked or unresolved. Refine pupil sampling before relying on this focus.')
    w.key('Escape', 'ctrl+shift+r')
    await_label('Unpin')
    w.path('ctrl+alt+o', clear)
    await_label('Shared scale')
    w.key('ctrl+Right')
    w.capture('study-rim-pair')
    verify_labels('20.856 µm', 'Sampled flux', '100.00%', paired_warning,
                  absent=(warning, 'Current · ' + warning))
    w.key('ctrl+Down')
    verify_labels('Reference · 2 blocked fan probes · refine pupil sampling',
                  '512 of 512 hits shown', absent=(paired_warning,))
    w.key('ctrl+shift+r')
    verify_labels('Pin reference', absent=(paired_warning, warning,
                  'Reference · 2 blocked fan probes · refine pupil sampling'))

    # A common-focus copy has the same name and prescription except for
    # the last gap. The two plots must identify their own physical planes.
    at_focus = Path.cwd() / 'Weighted detector.json'
    saved = HERE.parents[1] / 'examples/achromat.json'
    focused = json.loads(saved.read_bytes())
    focused['surfaces'][-1]['gap'] = 94.93885960995  # I24 independent projection
    at_focus.write_text(json.dumps(focused))
    original[at_focus] = snapshot(at_focus)
    w.path('ctrl+alt+o', saved)
    await_label('27.6723 µm')
    w.key('ctrl+shift+r')
    await_label('Unpin')
    w.path('ctrl+alt+o', at_focus)
    await_label('Shared scale')
    w.key('ctrl+Right')
    planes = ('Detector z  103.39 mm', 'Detector z  102.93886 mm')
    verify_labels('1.026 µm', '16.172 µm', *planes)
    w.key('ctrl+Right', 'ctrl+Right', 'ctrl+shift+d')
    w.capture('study-focus-fan')
    verify_labels('Ray fan', '63 departures', 'Δy ±200 µm', *planes)
    w.key('ctrl+shift+d', 'ctrl+shift+r')
    await_label('Pin reference')

    field_trial(w, original, snapshot)
    spectrum_trial(w, original, snapshot)
    focus_trial(w, original, snapshot)
    unavailable_focus(w, original, snapshot)
    w.key('ctrl+s', 'ctrl+z')  # Editing shortcuts must not reach the lens.
    w.path('ctrl+alt+o', malformed)
    check(sample('study-malformed')[0] > 0.85, 'Malformed file left a stale plot')
    verify_labels('Study unavailable', 'Retry', str(malformed))
    w.path('ctrl+alt+o', lens)
    check(sample('study-version')[0] > 0.85, 'Version 1.0 left a stale plot')
    verify_labels('Study unavailable', 'Choose a version 1.1 imaging project. '
                  'Open version 1.0 in the prescription editor.')
    w.key('Escape')
    w.capture('study-return')
    w.expect('51.125')
    verify_labels(lens.name, 'Unsaved')
    for path, state in original.items():
        check(snapshot(path) == state, f'Study changed {path.name}')

    # Only this explicit save should update the originally opened path.
    expected = json.loads(original[lens][0])
    expected['surfaces'][0]['shape']['radius'] = 51.125
    w.key('ctrl+s')
    wait_for(lambda: json.loads(lens.read_bytes()) == expected,
             'Save did not preserve the edited prescription and original path')
    wait_for(lambda: not any(journal.glob('meridian-*.draft')),
             'Lens save left a pending recovery checkpoint')
    for path, state in original.items():
        if path != lens:
            check(snapshot(path) == state, f'Lens Save changed {path.name}')
    print('Read-only study left the edited lens and all study files intact', flush=True)


def await_label(label):
    if AT_SPI_PYTHON:
        wait_for(lambda: label in accessibility_snapshot()[0], f'Did not see {label!r}')
    else:
        time.sleep(0.5)


def glass_trial_session(w):
    """Cancel and compare a catalog glass without touching the working lens."""
    check(Path(os.environ['HOME']) == Path.cwd() / 'HOME',
          'Glass trial requires the disposable profile')
    journal = Path.cwd() / 'XDG_DATA_HOME/meridian-optics/recovery-v1'
    lens = Path.cwd() / 'Glass trial lens.json'
    export = Path.cwd() / 'Glass trial export'
    w.path('ctrl+alt+s', lens)
    wait_for(lens.is_file, 'Could not save the glass trial lens')
    w.click(*RADIUS_CELL)
    w.key('Return')
    w.paste('51.125')
    w.key('Return')
    w.expect('51.125')
    saved = json.loads(lens.read_bytes())
    title = 'Crown singlet · 100 mm'
    reference, current = (f'S2 {material} · {title}' for material in ('N-BK7', 'N-F2'))

    w.key('ctrl+shift+i')
    await_label(title)

    w.key('ctrl+shift+g')
    verify_labels('Try another glass', 'Choose the glass immediately after one surface.',
                  'S2   N-BK7 → N-F2   ·   front', 'Pin & compare', 'Cancel')
    w.capture('glass-choice')
    w.key('Escape')
    verify_labels('Read-only', 'Crown singlet · 100 mm', 'Pin reference')

    w.key('ctrl+shift+g')
    verify_labels('Try another glass', 'S2   N-BK7 → N-F2   ·   front')
    w.key('Return')
    await_label(current)
    w.capture('glass-comparison')
    all_lines = (
        'Read-only', 'Unpin', reference, current,
        '20.856 µm', '714.137 µm',
        chart_label('Reference', reference, 1, None, '20.856 µm', 1250, 1536),
        chart_label('Current', current, 1, None, '714.137 µm', 1250, 1536),
    )
    verify_labels(*all_lines)
    w.key('ctrl+shift+e')
    verify_labels('Export imaging study', f'Reference   ·   {reference}',
                  f'Current   ·   {current}')
    w.submit_path(export)
    wait_for(lambda: (export / 'study.json').is_file(), 'Glass trial export did not finish')
    await_label('Study exported')
    w.capture('glass-export')
    verify_labels('Study exported', 'Done')
    manifest = json.loads((export / 'study.json').read_bytes())
    original = json.loads((HERE.parents[1] / 'examples/crown.json').read_bytes())
    changed = json.loads((export / 'current/prescription.json').read_bytes())
    baseline = json.loads((export / 'reference/prescription.json').read_bytes())
    check(baseline == original, 'Pinned glass trial reference differs from Crown')
    catalog = json.loads((HERE.parents[1] / 'examples/achromat.json').read_bytes())
    expected = json.loads(json.dumps(original))
    expected['surfaces'][1]['medium'] = catalog['surfaces'][2]['medium']
    check(manifest['inputs']['reference'] == original, 'Wrong embedded original')
    check(manifest['inputs']['current'] == expected, 'Wrong embedded trial')
    check(changed == expected, 'Glass trial changed fields beyond the selected glass')
    check(manifest['reference'] == 'reference/summary.json'
          and manifest['current'] == 'current/summary.json', 'Glass trial export is not a pair')
    w.key('Escape')
    verify_labels(*all_lines)
    w.key('ctrl+shift+r')
    live = f'Trial · {current}'
    live_all = chart_label('Geometric spot', live, 1, None, '714.137 µm', 1250, 1536)
    live_f = chart_label('Geometric spot', live, 1, 0, '782.604 µm', 1250, 512)
    verify_labels('Pin reference', 'Trial · S2 N-F2', title, '714.137 µm', live_all,
                  absent=('Unpin', *all_lines[-2:]))
    w.capture('glass-unpinned')
    w.key('ctrl+Down')
    verify_labels('Trial · S2 N-F2', 'F  486.1327 nm', '782.604 µm', live_f,
                  absent=('Unpin', live_all))
    w.capture('glass-unpinned-f')
    w.key('ctrl+shift+e')
    verify_labels('Export imaging study', f'Current   ·   {current}',
                  absent=(f'Reference   ·   {reference}',))
    single = Path.cwd() / 'Glass trial unpinned'
    w.submit_path(single)
    wait_for(lambda: (single / 'study.json').is_file(), 'Unpinned glass export did not finish')
    await_label('Study exported')
    verify_labels('Study exported', 'Done')
    record = json.loads((single / 'study.json').read_bytes())
    check(record['field'] == 1 and record['line'] == 0 and record['reference'] is None
          and record['inputs'] == {'current': expected, 'reference': None}
          and json.loads((single / 'current/prescription.json').read_bytes()) == expected
          and not (single / 'reference').exists(),
          'Unpinned export changed the selection, kept a reference or changed the glass')
    w.key('Return')
    w.key('ctrl+Up')
    verify_labels(live_all, absent=(live_f,))
    w.path('ctrl+alt+o', single / 'study.json')
    await_label('Recomputed from embedded prescriptions')
    reopened_f = chart_label('Geometric spot', current, 1, 0, '782.604 µm', 1250, 512)
    verify_labels('Pin reference', 'S2 N-F2', title, 'F  486.1327 nm', '782.604 µm', reopened_f,
                  absent=('Unpin', 'Trial · S2 N-F2', live_all, live_f, *all_lines[-2:]))
    w.capture('glass-unpinned-reopened')
    w.path('ctrl+alt+o', export / 'study.json')
    await_label(current)
    verify_labels('Recomputed from embedded prescriptions', absent=(reopened_f,))
    verify_labels(*all_lines)
    w.capture('glass-reopened')
    # Independent I17 trial radii in µm at the unchanged detector.
    for line, (tag, ref_rms, trial) in enumerate([
        ('F  486.1327 nm', '37.431 µm', 782.603758452867),
        ('d  587.5618 nm', '3.381 µm', 700.929958566625),
        ('C  656.2725 nm', '17.773 µm', 667.000536909697),
    ]):
        w.key('ctrl+Down')
        trial_rms = f'{trial:.3f}'.rstrip('0').rstrip('.') + ' µm'
        verify_labels(
            'Read-only', 'Unpin', reference, current, tag, ref_rms, trial_rms,
            chart_label('Reference', reference, 1, line, ref_rms, 1250, 512),
            chart_label('Current', current, 1, line, trial_rms, 1250, 512),
        )
    w.key('ctrl+Down')  # Back to the combined spectrum.
    verify_labels(*all_lines)
    w.key('ctrl+shift+r')
    w.click(350, 67)  # Achromat
    await_label('Cemented achromat · 100 mm')
    verify_labels('Cemented achromat · 100 mm', 'S2 N-BK7 · S3 N-F2')
    w.click(451, 67)  # Glass…
    verify_labels('Try another glass', 'S3   N-F2 → N-BK7   ·   cement')
    w.capture('glass-achromat')
    w.key('Down')
    w.key('Return')
    await_label('S3 N-BK7 · Cemented achromat · 100 mm')
    verify_labels('S3 N-F2 · Cemented achromat · 100 mm',
                  'S3 N-BK7 · Cemented achromat · 100 mm', '1.026 µm', '783.004 µm')
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    w.capture('glass-compact', (510, 570))
    w.key('ctrl+shift+g')
    verify_labels('Unpin the reference before comparing a new glass.')
    w.key('Escape')
    # A line supported by the original crown lies outside the N-F2 band.
    w.key('ctrl+shift+r')
    ultraviolet = Path.cwd() / 'UV trial.json'
    uv = json.loads(json.dumps(original))
    uv['name'] = 'Ultraviolet test'
    uv['wavelengths'][0]['value'] = 350
    raw = json.dumps(uv).encode()
    ultraviolet.write_bytes(raw)
    w.path('ctrl+alt+o', ultraviolet)
    await_label(uv['name'])
    w.key('ctrl+shift+g')
    w.key('Return')
    await_label('Retry')
    verify_labels('Try another glass', 'Retry', 'Cancel',
                  'Could not prepare the glass trial. S2 N-F2 supports 365–2500 nm. Line 1 is 350 nm.')
    w.capture('glass-unsupported', (510, 570))
    w.key('Escape')
    verify_labels(uv['name'], 'S2 N-BK7', absent=('Unpin', 'Try another glass'))
    check(ultraviolet.read_bytes() == raw, 'Failed trial changed the source')
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    w.key('Escape')
    w.expect('51.125')
    verify_labels(lens.name, 'Unsaved')
    check(json.loads(lens.read_bytes()) == saved, 'Study changed the saved lens')
    saved['surfaces'][0]['shape']['radius'] = 51.125
    w.key('ctrl+s')
    wait_for(lambda: json.loads(lens.read_bytes()) == saved, 'Save lost the edited lens')
    wait_for(lambda: not any(journal.glob('meridian-*.draft')), 'Glass trial left a draft')
    print('Glass trial cancellation, comparison, export and reopen passed', flush=True)


def lens_study_session(w):
    """Export and reopen a verified study copy of the edited default lens."""
    check(Path(os.environ['HOME']) == Path.cwd() / 'HOME',
          'Study this lens requires the disposable profile')
    journal = Path.cwd() / 'XDG_DATA_HOME/meridian-optics/recovery-v1'
    lens = Path.cwd() / 'Lens study source.json'
    export = Path.cwd() / 'Lens study export'
    w.path('ctrl+alt+s', lens)
    wait_for(lens.is_file, 'Could not save the default lens')
    saved_bytes = lens.read_bytes()
    w.click(*RADIUS_CELL)
    w.key('Return')
    w.paste('51.125')
    w.key('Return')
    w.expect('51.125')
    verify_labels(lens.name, 'Unsaved')

    w.key('ctrl+alt+i')
    await_label('Checked copy of the edited lens')
    w.capture('lens-study')
    verify_labels(
        'Checked copy of the edited lens', 'Focus a singlet', '13.389 µm',
        '2048 of 2048 hits shown',
        'Geometric spot. Focus a singlet. Field 1, 0°. All (d 587.5618 nm). '
        'RMS radius 13.389 µm. ±25 µm on both axes. '
        '2048 marks from 2048 detector hits.',
    )

    region = '360x350+445+284'
    spot = w.fingerprint('lens-study', region)
    w.click(596, 67)  # Ray fan, beside Spot
    w.capture('lens-study-fan')
    fan = w.fingerprint('lens-study-fan', region)
    check(fan[0] < 0.45 and fan[1] != spot[1], 'The edited-lens fan did not appear')
    verify_labels('Checked copy of the edited lens', 'Focus a singlet', 'Ray fan',
                  'Stop y ±5 mm', 'Δy ±25 µm', '13.3892 µm', 'Inspect samples',
                  'Current ray fan. Focus a singlet. Field 1, 0°. All (d 587.5618 nm). '
                  'Stop y ±5 mm. Δy ±25 µm. 21 departures. Image-space chief angle 0°.',
                  absent=('Geometric spot',))
    w.click(342, 742)  # Inspect samples
    w.capture('lens-study-samples')
    verify_labels('Stop y (mm)', 'Δy (µm)', '+21.421748')
    w.key('ctrl+shift+d')
    w.capture('lens-study-spot-restored')
    check(w.fingerprint('lens-study-spot-restored', region) == spot,
          'The edited-lens spot did not return at the original scale')
    verify_labels('Geometric spot', '13.389 µm', '2048 of 2048 hits shown',
                  absent=('Δy ±25 µm',))

    w.key('ctrl+shift+e')
    verify_labels('Export imaging study', 'All fields and wavelengths',
                  'Current   ·   Focus a singlet')
    w.submit_path(export)
    manifest_path = export / 'study.json'
    wait_for(lambda: manifest_path.is_file() and manifest_path.stat().st_size,
             'Verified study export did not finish')
    verify_labels('Study exported', 'Done')
    source = json.loads(saved_bytes)
    expected = json.loads(json.dumps(source))
    expected['schema']['minor'] = 1
    expected['object']['kind'] = 'infinite_fields'
    expected['imaging'] = {'fields': [{'angle_deg': 0, 'weight': 1}], 'reference_line': 0}
    expected['surfaces'][0]['shape']['radius'] = 51.125
    manifest = json.loads(manifest_path.read_bytes())
    check(manifest['current'] == 'current/summary.json' and manifest['reference'] is None,
          'Expected one exported study')
    embedded = json.loads((export / 'current/prescription.json').read_bytes())
    check(embedded == manifest['inputs']['current'] == expected,
          'The exported prescription differs from the checked lens')
    check(lens.read_bytes() == saved_bytes, 'Study copy changed the saved source file')

    w.key('Return')  # Done closes the export modal.
    w.path('ctrl+alt+o', manifest_path)
    await_label('Recomputed from embedded prescriptions')
    verify_labels('Read-only', 'Focus a singlet', 'Recomputed from embedded prescriptions',
                  absent=('Checked copy of the edited lens',))
    w.capture('lens-study-reopened')
    w.key('Escape')
    w.expect('51.125')
    verify_labels(lens.name, 'Unsaved')
    check(lens.read_bytes() == saved_bytes, 'Reopening the study changed the source file')
    w.key('ctrl+z')
    w.expect('50')
    w.key('ctrl+shift+z')
    w.expect('51.125')
    expected_saved = json.loads(saved_bytes)
    expected_saved['surfaces'][0]['shape']['radius'] = 51.125
    w.key('ctrl+s')
    wait_for(lambda: json.loads(lens.read_bytes()) == expected_saved,
             'Saving after Undo/Redo did not preserve the edited radius')
    wait_for(lambda: not any(journal.glob('meridian-*.draft')),
             'Lens study session left a recovery draft')
    w.click(36, 70)  # File
    w.capture('lens-study-menu')
    verify_labels('Study this lens Ctrl+Alt+I')
    w.click(83, 205)
    await_label('Checked copy of the edited lens')
    verify_labels('Focus a singlet', '13.389 µm')
    w.key('Escape')
    w.expect('51.125')
    verify_labels(lens.name, 'Saved')

    # Enter from the narrow Plots tab with an unsaved rear-cell edit.
    # Both routes should reveal that cell, even after widening the window.
    saved = lens.read_bytes()
    w.key('Down')
    w.expect('-50')
    w.key('Return')
    w.paste('-51')
    w.key('Return')
    w.expect('-51')
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    time.sleep(0.5)
    for example in (False, True):
        w.click(*PLOTS_TAB_510)
        await_label('Optical layout')
        if example:
            w.click(36, 70)  # File
            w.capture('study-menu-compact', (510, 570))
            verify_labels('Crown and achromat examples Ctrl+Shift+I', 'Study this lens Ctrl+Alt+I')
            w.click(83, 170)
            await_label('Crown singlet · 100 mm')
            command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
            time.sleep(0.5)
            w.key('Escape')
        else:
            w.key('ctrl+alt+i')
            await_label('Checked copy of the edited lens')
            w.capture('study-editor-compact', (510, 570))
            verify_labels('Back to editor', 'Focus a singlet')
            w.click(444, 23)
        verify_labels('Prescription', 'Unsaved',
                      cell=('Surface 2 · rear · Radius mm', '-51. Press Enter to edit'))
        w.expect('-51')
        check(lens.read_bytes() == saved, 'Study return changed the saved lens')
    w.key('ctrl+z')
    w.expect('-50')
    verify_labels(lens.name, 'Saved')
    wait_for(lambda: not any(journal.glob('meridian-*.draft')),
             'Undo after study return left a recovery draft')

    # A rear stop would change the pupil. Retrying must not move it.
    rear = Path.cwd() / 'Rear stop.json'
    source['stop'] = 'rear'
    raw = json.dumps(source).encode()
    rear.write_bytes(raw)
    w.path('ctrl+alt+o', rear)
    await_label(rear.name)
    w.key('ctrl+alt+i')
    message = 'Comparison failed. The stop must be the first surface to preserve the launch disk.'
    await_label('Study unavailable')
    verify_labels(message, 'Retry', absent=('Checked copy of the edited lens',))
    w.click(53, 193)  # Retry uses the same committed rear-stop prescription.
    await_label('Study unavailable')
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    w.capture('lens-study-stop', (510, 570))
    verify_labels(message, 'Retry', absent=('Checked copy of the edited lens',))
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    w.key('Escape')
    verify_labels(rear.name, 'Saved')
    check(rear.read_bytes() == raw, 'A failed study changed the stop or source')
    check(not any(journal.glob('meridian-*.draft')), 'Study failure left a draft')
    print('Verified lens study export, reopen, history and stop rejection', flush=True)


def grazing_session(w):
    """Do not move the detector using just the survivors of an uncertain trace."""
    lens = Path.cwd() / 'Grazing.json'
    saved = (HERE.parents[1] / 'data/validation/grazing-lens.json').read_bytes()
    lens.write_bytes(saved)
    w.path('ctrl+alt+o', lens)
    error = 'Trace unresolved at rear (grazing). Check geometry and sampling.'
    await_label(error)
    verify_labels('Failed  ·  no plots', 'No result available', 'Retry')
    w.key('ctrl+shift+f', 'ctrl+shift+p', 'ctrl+shift+t')
    w.gap('15')
    w.click(*RADIUS_CELL)
    w.key('Right')
    w.expect('24.15625251722813')
    w.paste('24.156')
    w.key('Return')
    await_label('RMS 2035.208 µm')
    verify_labels('Revision 2', '8 / 24 rays', absent=(error, 'Retry'))
    w.key('ctrl+z')
    await_label(error)
    previous = ('Failed  ·  previous plots', 'Lens revision 3  ·  Plot revision 2',
                'Previous RMS · plot 2', 'Retry', 'Saved')
    verify_labels(*previous)
    w.capture('grazing-undo')
    w.key('ctrl+shift+f', 'ctrl+shift+p', 'ctrl+shift+t')
    w.click(*BEST_BUTTON)
    w.gap('15')
    verify_labels(*previous, absent=('Detector sweep', 'Unsaved'))
    w.key('ctrl+shift+z')
    await_label('Revision 4')
    verify_labels('RMS 2035.208 µm', absent=(error, 'Retry'))
    w.key('ctrl+shift+f')
    await_label('RMS 988.434 µm')
    w.gap(11.625001922)
    verify_labels('Revision 5', '8 / 24 rays', absent=('Previous RMS · plot 2',))
    w.capture('grazing-resolved')
    copy = Path.cwd() / 'Revised.json'
    w.path('ctrl+alt+s', copy)
    wait_for(copy.is_file, 'Could not save the revised lens')
    expected = json.loads(saved)
    expected['surfaces'][0]['gap'] = 24.156
    actual = json.loads(copy.read_bytes())
    gap = actual['surfaces'][1]['gap']
    check(isclose(gap, 11.625001922, abs_tol=1e-9, rel_tol=0), 'Wrong saved focus')
    expected['surfaces'][1]['gap'] = gap
    check(actual == expected and lens.read_bytes() == saved, 'Unexpected change to a lens')
    journal = Path.cwd() / 'XDG_DATA_HOME/meridian-optics/recovery-v1'
    wait_for(lambda: not any(journal.glob('meridian-*.draft')),
             'Save after grazing did not clear its checkpoint')


def precision_session(w):
    """Two indices that previously painted the same digits in the Medium cell."""
    lens = Path.cwd() / 'Critical.json'
    saved = (HERE.parents[1] / 'data/validation/critical-angle.json').read_bytes()
    lens.write_bytes(saved)
    w.path('ctrl+alt+o', lens)
    error = 'Trace unresolved at rear (critical angle). Check geometry and sampling.'
    await_label(error)
    w.click(*RADIUS_CELL)
    w.key('Right', 'Right')
    w.expect('1.5')

    sampling = 'Only one sampled radius contributes. Increase the ring count to check focus.'

    def medium(index, rms, counts, name):
        await_label(rms)
        w.expect(index)
        verify_labels(counts, rms, absent=(error, 'Retry'),
                      cell=('Surface 1 · front · Stop · Medium', f'{index}. Press Enter to edit'))
        w.capture(name)
        return w.fingerprint(name, '76x30+311+214')

    w.paste('1.49999999')
    w.key('Return')
    below = medium('1.49999999', 'RMS 7871.197 µm', '32 / 96 rays', 'critical-below')
    verify_labels(absent=(sampling,))
    w.paste('1.50000001')
    w.key('Return')
    above = medium('1.50000001', 'RMS 482.374 µm', '16 / 96 rays', 'critical-above')
    check(above != below, 'The Medium cell looks identical across the critical angle')
    verify_labels(sampling)
    w.key('ctrl+shift+t')
    await_label('Detector sweep')
    verify_labels(sampling)
    w.key('Escape')
    w.key('ctrl+z')
    restored = medium('1.49999999', 'RMS 7871.197 µm', '32 / 96 rays', 'critical-undo')
    check(restored == below, 'Undo did not restore the Medium cell')
    verify_labels(absent=(sampling,))
    w.key('ctrl+z')
    await_label(error)
    w.expect('1.5')
    verify_labels('Failed  ·  previous plots', 'Retry', 'Saved', absent=(sampling,))
    check(lens.read_bytes() == saved, 'The critical lens changed on disk')


def refine_session(w):
    """Hold the gap found on the coarsest grid while doubling pupil rings."""
    source = Path.cwd() / 'One ring.json'
    saved = Path.cwd() / 'Refined pupil.json'
    lens = json.loads((HERE.parents[1] / 'examples/singlet.json').read_bytes())
    lens['analysis']['rings'] = 1
    source.write_text(json.dumps(lens))
    original = source.read_bytes()
    w.path('ctrl+alt+o', source)
    sampling = 'Only one sampled radius contributes. Increase the ring count to check focus.'
    await_label(sampling)
    verify_labels('Double pupil rings', '16 / 16 rays')
    w.key('ctrl+shift+f')
    await_label('Revision 2')
    gap = w.gap(48.759503063471434)
    w.capture('one-ring-focus')

    # Independent fixed-gap radii from the disk check in docs/spot.md.
    for rings, rms in [(2, '13.907'), (4, '15.607'), (8, '16.008'), (16, '16.107')]:
        w.key('ctrl+alt+r')
        await_label(f'RMS {rms} µm')
        verify_labels(f'{16 * rings} / {16 * rings} rays', absent=(sampling,))
        w.gap(gap)
    verify_labels('Through focus', '16 rings × 16 azimuths   ·   Detector unchanged')
    w.capture('refined-focus')
    w.key('ctrl+z')
    await_label('RMS 16.008 µm')
    verify_labels('128 / 128 rays')
    w.key('ctrl+shift+z')
    await_label('RMS 16.107 µm')
    w.gap(gap)
    w.path('ctrl+alt+s', saved)
    wait_for(saved.is_file, 'Could not save the refined pupil')
    lens['analysis']['rings'] = 16
    lens['surfaces'][-1]['gap'] = float(gap)
    check(json.loads(saved.read_bytes()) == lens, 'Save As changed the optical model')
    w.path('ctrl+alt+o', saved)
    await_label('Revision 1')
    verify_labels(saved.name, '256 / 256 rays', 'RMS 16.107 µm', absent=(sampling,))
    check(source.read_bytes() == original, 'Refinement changed the source file')
    verify_labels('Through focus')

    # Only one radius still passes after the first doubling at 2 mm.
    clipped = Path.cwd() / 'Clipped ring.json'
    lens['analysis']['rings'] = 4
    lens['surfaces'][0]['semi_diameter'] = 2
    clipped.write_text(json.dumps(lens))
    w.path('ctrl+alt+o', clipped)
    await_label('16 / 64 rays')
    w.key('ctrl+shift+f')
    await_label('Revision 2')
    gap = w.gap(49.05478076353024)
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    w.capture('four-rings', (510, 570))
    w.click(394, 69)  # 2× rings
    await_label('RMS 1.204 µm')
    verify_labels(sampling, '16 / 128 rays', '8 rings × 16 azimuths   ·   Detector unchanged')
    w.capture('eight-rings', (510, 570))
    w.click(394, 69)
    await_label('RMS 1.014 µm')
    verify_labels('48 / 256 rays', absent=(sampling,))
    w.capture('sixteen-rings', (510, 570))
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    w.gap(gap)
    w.key('ctrl+z', 'ctrl+z', 'ctrl+z')
    await_label('Saved')
    verify_labels('16 / 64 rays')
    print('Verified radial refinement at a fixed detector, history and reopen', flush=True)


def sweep_session(w):
    """Inspect both sides of focus without submitting the detector."""
    lens = Path.cwd() / 'Before sweep.json'
    w.path('ctrl+alt+s', lens)
    wait_for(lens.is_file, 'Could not save the sweep fixture')
    saved = lens.read_bytes()
    w.click(*RADIUS_CELL)
    w.key('Down')
    w.expect('-50')
    w.click(264, 390)  # Sweep, next to Paraxial
    await_label('Detector sweep')
    current = 'Current   49.152542 mm   ·   39.263 µm'
    best = 'Best   48.625408 mm   ·   13.108 µm'
    above = current + '   ·   above range'
    below = best + '   ·   below range'
    verify_labels('On axis   ·   587.5618 nm   ·   2048 transmitted rays',
                  'Near gap (mm)', 'Far gap (mm)', current, best, 'Done',
                  'Automatic range', entry=('Near gap (mm)', ''))

    def enter(near, far):
        w.key('ctrl+a')
        w.paste(near)
        w.key('Tab')
        w.key('ctrl+a')
        w.paste(far)

    enter('48.5', '48.8')
    readings = ('RMS radius  15.791 µm', 'RMS radius  17.947 µm', above, best)
    verify_labels(*readings, entry=('Far gap (mm)', ''))
    w.click(638, 418)  # The sweep plot is read only.
    w.key('ctrl+shift+f', 'ctrl+shift+p')
    w.capture('sweep-wide')
    verify_labels(*readings)
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    w.capture('sweep-narrow', (510, 570))
    verify_labels(*readings, 'Automatic range')
    w.click(359, 171)
    w.key('ctrl+a')
    w.paste('47')
    w.capture('sweep-invalid', (510, 570))
    verify_labels('The far gap must exceed the near gap.', absent=readings)
    w.click(91, 481)  # Automatic range
    verify_labels(current, best, absent=(above, below))
    w.key('Escape')
    w.expect('-50')
    verify_labels('Saved', 'RMS 39.263 µm', absent=('Detector sweep',))

    w.key('ctrl+alt+d', 'ctrl+shift+t')
    await_label('Detector sweep')
    enter('49.1', '49.2')
    w.capture('sweep-dark', (510, 570))
    verify_labels('RMS radius  35.807 µm', 'RMS radius  42.418 µm', current, below,
                  absent=(above, best))
    w.click(453, 91)  # Done
    w.expect('-50')
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    await_label('Revision 1')
    verify_labels('Revision 1', 'RMS 39.263 µm', lens.name, 'Saved',
                  absent=('Detector sweep',))
    check(lens.read_bytes() == saved, 'Exploring through focus changed the saved project')
    print('Verified read-only detector sweep, invalid range, reset and both exits', flush=True)


def wheel_session(w):
    """Zoom each plot over a fixed-scale before/after comparison."""
    def crop(name, region):
        source = f'{w.shots / name}.png[{region}]'
        return subprocess.run(['convert', source, '-depth', '8', 'RGB:-'],
                              check=True, stdout=subprocess.PIPE, timeout=8).stdout

    def roll(x, y, button):
        command('xdotool', 'mousemove', '--window', w.id, str(x), str(y))
        time.sleep(0.1)
        command('xdotool', 'click', '--repeat', '2', '--delay', '140', str(button))
        time.sleep(0.2)
        w.park()

    whole = ('Detector spot. Plot revision 2. Locked y ±80.0 µm. '
             'Shown 2048 hits, 0 outside. Pinned revision 1, 2048 hits, 0 outside.')
    cropped = ('Detector spot. Plot revision 2. Locked y ±20.0 µm. '
               'Shown 2048 hits, 46 outside. Pinned revision 1, 2048 hits, 944 outside.')

    def capture(name, *, magnified=False, button=None):
        w.capture(name)
        verify_labels('Locked', 'Unpin', '2048 / 2048 rays', 'RMS 13.108 µm',
                      'Pinned 1 · 39.263 µm', 'Revision 2',
                      cropped if magnified else whole, button=button,
                      absent=(whole if magnified else cropped,))
        return crop(name, '720x210+520+155'), crop(name, '500x290+512+471')

    w.click(1152, 446)
    await_label('Unpin')
    w.click(1034, 446)
    await_label('Locked')
    w.key('ctrl+shift+f')
    await_label('RMS 13.108 µm')
    original = Path.cwd() / 'Before wheel.json'
    w.path('ctrl+alt+s', original)
    before = original.read_bytes()
    layout, spot = capture('wheel-before')
    roll(721, 255, 4)
    enlarged, other = capture('wheel-layout')
    def changed(a, b):
        return len(a) == len(b) and sum(x != y for x, y in zip(a, b)) > 3000

    check(changed(enlarged, layout) and other == spot, 'Wheel must zoom only the layout')
    w.click(1240, 126)
    roll(765, 616, 4)
    fitted, close = capture('wheel-spot', magnified=True)
    check(fitted == layout and changed(close, spot), 'Layout Fit or spot zoom failed')
    if AT_SPI_PYTHON:
        labels, _ = accessibility_snapshot()
        check(any(re.fullmatch(r'Pinned · [1-9][0-9]* outside', label) for label in labels),
              'Magnifying the locked spot did not report the cropped baseline')
    roll(765, 616, 5)
    check(capture('wheel-back') == (layout, spot), 'Reverse wheel did not restore both plots')
    roll(765, 616, 4)
    w.click(1107, 431)
    check(capture('wheel-fit') == (layout, spot), 'Fit both did not restore the locked scale')
    if AT_SPI_PYTHON:
        command(AT_SPI_PYTHON, '-c', WORKER, SCRIPT, 'focus_accessible', 'Zoom in on spot',
                timeout=15)
        verify_labels(button=('Zoom in on spot', 'Locked y ±80.0 µm'))
        for _ in range(4):
            w.key('Return')
        keyboard_in = capture('wheel-keyboard-in', magnified=True,
                              button=('Zoom in on spot', 'Locked y ±20.0 µm'))
        check(keyboard_in == (layout, close),
              'Four keyboard zoom-ins differ from wheel zoom at ±20.0 µm')
        w.key('Tab')
        verify_labels(button=('Zoom out of spot', 'Locked y ±20.0 µm'))
        for _ in range(4):
            w.key('space')
        keyboard_back = capture('wheel-keyboard-back',
                                button=('Zoom out of spot', 'Locked y ±80.0 µm'))
        check(keyboard_back == (layout, spot),
              'Four keyboard zoom-outs did not restore the fitted locked scale')
        print('Verified keyboard zoom, scale descriptions and matching crops', flush=True)
    after = Path.cwd() / 'After wheel.json'
    w.path('ctrl+alt+s', after)
    check(original.read_bytes() == after.read_bytes() == before, 'Wheel changed the prescription')
    w.key('ctrl+z')
    await_label('RMS 39.263 µm')
    # The next window shares this isolated profile. An interrupted, dirty
    # Undo can open recovery there and consume its first prescription click.
    journal = Path.cwd() / 'XDG_DATA_HOME/meridian-optics/recovery-v1'
    wait_for(lambda: any(journal.glob('meridian-*.draft')), 'Undo did not checkpoint')
    w.key('ctrl+shift+z')
    await_label('RMS 13.108 µm')
    verify_labels('Saved', after.name, absent=('Unsaved',))
    wait_for(lambda: not any(journal.glob('meridian-*.draft')),
             'Wheel Redo did not clear its checkpoint')
    check(original.read_bytes() == after.read_bytes() == before, 'History changed a saved lens')
    print('Verified wheel zoom, locked comparison, Fit, saved bytes and focus history', flush=True)


def dense_pair_session(w):
    """Repeat the pre-U85 serial fixture on a private 1× X11 display."""
    lens = Path.cwd() / 'Dense.json'
    data = json.loads((HERE.parents[1] / 'examples/singlet.json').read_bytes())
    data['analysis'].update(rings=1024, azimuths=1024)
    raw = json.dumps(data).encode()
    lens.write_bytes(raw)
    w.path('ctrl+alt+o', lens)
    await_label(lens.name)
    rays = '1048576 / 1048576 rays'
    await_label(rays)
    # Lock the narrow best-focus range before pinning the original trace.
    w.key('ctrl+shift+f')
    await_label('RMS 13.108 µm')
    w.click(1020, 446)
    await_label('Locked')
    w.key('ctrl+z')
    await_label('RMS 39.263 µm')
    w.click(1152, 446)
    await_label('Unpin')
    w.click(278, 270)
    w.expect(INITIAL)
    w.key('Return')
    w.paste('49.375')
    w.key('Return')
    w.expect('49.375')
    await_label('RMS 54.237 µm')

    # Captured separately in Trace details on the original U85 build.
    for i, (width, height, shown, pinned) in enumerate([
        (1280, 820, 507276, 327150), (1298, 820, 501004, 320838),
        (1140, 780, 531334, 351448), (1280, 820, 507276, 327150),
    ]):
        command('xdotool', 'windowsize', '--sync', w.id, str(width), str(height))
        label = f'Shown · {shown} outside'
        await_label(label)
        verify_labels('Unpin', 'Locked', rays, 'Revision 4', 'Pinned 3 · 39.263 µm',
                      'RMS 54.237 µm', 'Δ RMS  +14.974 µm', label,
                      f'Pinned · {pinned} outside', absent=(f'{shown+pinned} outside view',))
        w.capture(f'dense-pair-{i}', (width, height))
    w.click(757, 618)
    await_label('Ray 4110')
    verify_labels('Ray 4110', 'x   -1.4672 µm', 'y   -0.1263 µm')
    w.capture('dense-pair-pick')

    # The old combined label exceeded the number of received rays.
    w.click(278, 270)
    w.key('Return')
    w.paste('52')
    w.key('Return')
    w.expect('52')
    shown = 'Shown · 1019578 outside'
    pinned = 'Pinned · 327150 outside'
    await_label(shown)
    verify_labels(rays, shown, pinned, absent=('1346728 outside view',))
    w.capture('dense-pair-counts')
    command('xdotool', 'windowsize', '--sync', w.id, '510', '570')
    time.sleep(0.5)
    w.click(*PLOTS_TAB_510)
    await_label('Shown · 1022234 outside')
    verify_labels('Unpin', 'Locked', rays, 'Pinned · 344578 outside',
                  'Shown · 1022234 outside', absent=(shown, pinned))
    w.capture('dense-pair-compact', (510, 570))
    command('xdotool', 'windowsize', '--sync', w.id, '1280', '820')
    await_label(shown)
    w.click(1170, 446)
    await_label('1019578 outside view')
    verify_labels('1019578 outside view', absent=(shown, pinned))
    w.capture('dense-unpinned')
    check(lens.read_bytes() == raw, 'The original dense lens changed')


@contextmanager
def portal_service(executable, name):
    """Reject D-Bus activation of a different backend with the same name."""
    with (Path.cwd() / (executable.name + '.log')).open('w') as log:
        process = subprocess.Popen([executable], stdout=log, stderr=subprocess.STDOUT)
        try:
            command('gdbus', 'wait', '--session', name, '--timeout', '6')
            owner = command('gdbus', 'call', '--session', '--dest', 'org.freedesktop.DBus',
                            '--object-path', '/org/freedesktop/DBus', '--method',
                            'org.freedesktop.DBus.GetConnectionUnixProcessID', name)
            check(process.poll() is None and owner == f'(uint32 {process.pid},)',
                  f'Unexpected D-Bus owner for {name}: {owner}')
            yield process
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=4)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()


def gtk_choice(w, gtk, action, capture, path=None):
    save = action == 'save'
    title = 'Save project as' if save else 'Open project'

    def windows():
        check(gtk.poll() is None, 'GTK backend stopped')
        result = subprocess.run(['xdotool', 'search', '--onlyvisible', '--all',
                                 '--pid', str(gtk.pid), '--name', f'^{title}$'],
                                capture_output=True, text=True, timeout=4)
        check(result.returncode in (0, 1) and not result.stderr,
              f'GTK window search failed: {result.stderr}')
        return result.stdout.splitlines()

    def focused():
        check(windows() == [window] and command('xdotool', 'getwindowfocus') == window,
              f'Lost focus on {title}')

    w.key('ctrl+shift+s' if save else 'ctrl+o')
    window, = wait_for(windows, f'Missing native GTK chooser: {title}')
    command('xdotool', 'windowfocus', '--sync', window)
    time.sleep(0.25)
    focused()
    if path is not None:
        if not save:
            w.key('ctrl+l')
        w.key('ctrl+a')
        w.paste(str(path))
        time.sleep(0.45)
    command('import', '-window', window, 'PNG24:' + str(w.shots / (capture + '.png')))
    focused()
    w.key('Return' if path is not None else 'Escape')
    wait_for(lambda: not windows(), f'Chooser did not close: {title}')
    command('xdotool', 'windowfocus', '--sync', w.id)
    time.sleep(0.5)
    print(capture, flush=True)


def gtk_workflow(w, gtk):
    source = Path.cwd() / 'Reference lens.json'
    copy = Path.cwd() / 'Optique été 1.json'
    raw = (HERE.parents[1] / 'examples/singlet.json').read_bytes()
    source.write_bytes(raw)
    w.gap(INITIAL)
    w.key('ctrl+shift+f')
    best = w.gap(BEST)

    def check_history():
        # gap() selects the cell and checks its full clipboard value.
        w.gap(best)
        w.key('ctrl+z')
        w.gap(INITIAL)
        w.key('ctrl+shift+z')
        w.gap(best)

    cancelled = 'No file selected. You can also enter a path in the File menu.'
    gtk_choice(w, gtk, 'save', 'gtk-cancel-save')
    verify_labels('Singlet example', 'Unsaved', cancelled)
    check_history()
    check(set(Path.cwd().rglob('*.json')) == {source}, 'Cancel saved an unexpected project')
    gtk_choice(w, gtk, 'save', 'gtk-save', copy)
    wait_for(copy.is_file, 'GTK Save As did not publish a project')
    saved = copy.read_bytes()
    expected = json.loads(raw)
    expected['surfaces'][1]['gap'] = float(best)
    check(json.loads(saved) == expected, 'Wrong lens or lost precision after GTK Save As')
    verify_labels(copy.name, 'Saved', 'RMS 13.108 µm')
    w.capture('gtk-saved')
    gtk_choice(w, gtk, 'open', 'gtk-cancel-open')
    verify_labels(copy.name, 'Saved', cancelled)
    check_history()
    gtk_choice(w, gtk, 'open', 'gtk-source', source)
    verify_labels(source.name, 'Saved', 'RMS 39.263 µm', absent=(copy.name,))
    w.gap(INITIAL)
    w.key('ctrl+z')
    w.gap(INITIAL)
    gtk_choice(w, gtk, 'open', 'gtk-copy', copy)
    verify_labels(copy.name, 'Saved', 'RMS 13.108 µm', absent=(source.name,))
    w.gap(best)
    w.capture('gtk-reopened')
    check(copy.read_bytes() == saved and source.read_bytes() == raw, 'GTK changed a project')
    journal = Path(os.environ['XDG_DATA_HOME']) / 'meridian-optics/recovery-v1'
    wait_for(lambda: journal.is_dir() and not any(journal.glob('*.draft')),
             'Recovery directory missing or a draft survived GTK Save As')
    print(f'GTK cancellations, history, Save As and both opens passed at {best} mm')


def gtk_session(binary, shots):
    check(Path(os.environ['HOME']) == Path.cwd() / 'HOME'
          and Path(os.environ['XDG_RUNTIME_DIR']) == Path.cwd() / 'XDG_RUNTIME_DIR',
          'GTK test requires the private X11 profile')
    root = Path(os.environ['MERIDIAN_PORTAL_ROOT']) / 'usr'
    folder = Path(os.environ['XDG_CONFIG_HOME']) / 'xdg-desktop-portal'
    folder.mkdir()
    (folder / 'portals.conf').write_text('[preferred]\ndefault=gtk\n')
    os.environ.update(DBUS_SYSTEM_BUS_ADDRESS=os.environ['DBUS_SESSION_BUS_ADDRESS'],
                      XDG_CURRENT_DESKTOP='XFCE', XDG_DATA_DIRS='/usr/share',
                      XDG_DESKTOP_PORTAL_DIR=str(root / 'share/xdg-desktop-portal/portals'))
    with ExitStack() as services:
        def start(file, name):
            return services.enter_context(portal_service(root / 'libexec' / file,
                                                         'org.freedesktop.' + name))

        start('xdg-permission-store', 'impl.portal.PermissionStore')
        gtk = start('xdg-desktop-portal-gtk', 'impl.portal.desktop.gtk')
        start('xdg-desktop-portal', 'portal.Desktop')
        interfaces = command('gdbus', 'introspect', '--session', '-d',
                             'org.freedesktop.portal.Desktop', '-o', '/org/freedesktop/portal/desktop')
        check('interface org.freedesktop.portal.FileChooser' in interfaces,
              'GTK FileChooser is unavailable')
        with session(binary, shots) as window:
            gtk_workflow(window, gtk)


def desktop_session(window):
    """U05 and U03 from source. Only the final file-version trial uses the mouse."""
    trials = runpy.run_path(str(HERE / 'clean_debian.py'))
    focused_gap = trials['installed_singlet'](window, capture=window.capture)
    original = Path.cwd() / 'installed singlet.json'
    before = trials['project_snapshot'](original)
    focused = Path.cwd() / 'Best focus · étude.json'
    check(not os.path.lexists(focused), 'Expected a new focused copy')
    window.key('ctrl+shift+f')
    await_label('RMS 13.108 µm')
    window.path('ctrl+alt+s', focused)
    await_label(focused.name)
    verify_labels('Saved', 'RMS 13.108 µm')
    saved = trials['project_snapshot'](focused)
    expected = json.loads(before[-1])
    expected['surfaces'][1]['gap'] = focused_gap
    check(json.loads(saved[-1]) == expected, 'Unexpected focused model')
    window.key('ctrl+n')
    await_label('Afocal')
    for path, rms in ((focused, 'RMS 13.108 µm'), (original, 'RMS 39.263 µm')):
        window.path('ctrl+alt+o', path)
        await_label(rms)
        verify_labels(path.name, 'Saved', 'Revision 1', '2048 / 2048 rays', rms)
        print('U05 keyboard reopened', path.name, rms, hashlib.sha256(path.read_bytes()).hexdigest(), flush=True)
    # The existing study check exports and verifies 1.1, then exercises
    # refused Open, colliding Save As, guarded replacement and both reopens.
    trials['installed_study'](window, rollback=False, source_build=True)
    check(trials['project_snapshot'](original) == before
          and trials['project_snapshot'](focused) == saved, 'Study changed a keyboard copy')


def studio_session(w):
    """P01–P06. Exercise the native editor, linked views and new-only files."""
    check(Path(os.environ['HOME']) == Path.cwd() / 'HOME',
          'Studio trial requires the disposable profile')
    original = Path.cwd() / 'Triplet.json'
    focused = Path.cwd() / 'Refocused.json'
    zmx = Path.cwd() / 'Review.zmx'
    report = Path.cwd() / 'Review.txt'
    w.key('ctrl+shift+d')
    await_label('Cooke triplet')
    w.click(128, 14)
    w.click(147, 107)
    w.key('ctrl+a')
    w.paste('Cooke triplet')
    w.click(79, 400)
    w.click(72, 468)
    w.paste('0 1 5 AIR\n22.394 4 8 N-BK7\n-217.812 10.463 8 AIR\n'
            '-31.175 2 8 N-F2\n20.858 15 8 AIR\n87.881 4 11 N-BK7\n-30.832 79 11 AIR')
    w.click(62, 574)
    w.click(152, 63)
    w.click(44, 175)
    w.click(131, 175)
    await_label('Weighted RMS  20.051 µm')
    w.path('ctrl+s', original)
    check(json.loads(original.read_text()) == json.loads(
        (HERE.parents[1] / 'examples/studio/triplet.json').read_text()),
        'Prescription from blank differs from the Cooke fixture')
    w.click(240, 64)
    w.click(144, 106)
    w.click(430, 805)
    await_label('Weighted RMS  2.615 µm')
    w.capture('studio-spots')
    w.path('ctrl+s', focused)
    data = json.loads(focused.read_text())['document']
    check((data['field'], data['line']) == (2, 1)
          and isclose(data['lens']['rows'][-1]['gap'], 78.435892538294,
                      rel_tol=0, abs_tol=1e-9), 'Lost selection or wrong focus')
    w.click(317, 64)
    w.capture('studio-layout')
    w.click(412, 64)
    if AT_SPI_PYTHON:
        await_label('Strehl 0.90316')
    else:
        time.sleep(3)
    w.capture('studio-diffraction')
    w.click(770, 64)
    w.click(50, 286)
    w.submit_path(zmx)
    wait_for(zmx.exists, 'No ZMX exchange')
    w.click(54, 355)
    w.submit_path(report)
    wait_for(report.exists, 'No manufacturing report')
    check('Element S06–S07' in report.read_text(), 'Missing rear lens')
    for index, file in enumerate([zmx, focused]):
        w.click(212, 14)
        w.path('ctrl+o', file)
        await_label('Weighted RMS  2.615 µm')
        saved = Path.cwd() / f'Reopened-{index}.json'
        w.path('ctrl+s', saved)
        restored = json.loads(saved.read_text())['document']
        check((restored['field'], restored['line']) == (2, 1), 'Selection changed')
        if file == focused:
            check(saved.read_bytes() == focused.read_bytes(), 'Studio replay changed')
    w.click(315, 14)
    w.click(323, 62)
    w.capture('studio-fold')
    w.path('ctrl+o', focused)
    w.click(620, 62)
    w.click(110, 152)
    w.click(152, 186)
    w.capture('studio-coating')
    coated = Path.cwd() / 'Coated.json'
    w.path('ctrl+s', coated)
    added = json.loads(coated.read_text())['document']['lens']['rows'][1]['layers']
    check(len(added) == 1 and added[0]['index'] == 1.38, 'Missing quarter wave coating')
    w.key('ctrl+z')
    w.click(520, 64)
    await_label('Run optimization')
    print('Studio triplet, focus, exports, replay and coatings verified', flush=True)



def exercise(binary, shots, mode, ime, peer=''):
    # This entry point runs only inside xvfb-run and dbus-run-session.
    if AT_SPI_PYTHON:
        command('gdbus', 'call', '--session', '--dest', 'org.a11y.Bus',
                '--object-path', '/org/a11y/bus', '--method',
                'org.freedesktop.DBus.Properties.Set', 'org.a11y.Status', 'IsEnabled', '<true>')
    if mode in ('all', 'studio'):
        with session(binary, shots) as window:
            studio_session(window)
    if mode == 'gtk-portal':
        gtk_session(binary, shots)
    if mode == 'desktop':
        digest = executable_digest(binary)
        with session(binary, shots) as window:
            check(Path(f'/proc/{window.process.pid}/exe').samefile(binary), 'Wrong workbench process')
            desktop_session(window)
        check(executable_digest(binary) == digest, 'Workbench changed during desktop check')
        print('U05 source executable SHA-256', digest, flush=True)
    if mode in ('all', 'sweep'):
        with session(binary, shots) as window:
            sweep_session(window)
        with session(binary, shots) as window:
            grazing_session(window)
        with session(binary, shots) as window:
            precision_session(window)
        with session(binary, shots) as window:
            refine_session(window)
    if mode in ('all', 'wheel'):
        with session(binary, shots) as window:
            wheel_session(window)
    if mode == 'dense-pair':
        with session(binary, shots) as window:
            dense_pair_session(window)
    if mode == 'all':
        with session(binary, shots) as window:
            walkthrough(window)
    if mode in ('all', 'rapid'):
        with session(binary, shots) as window:
            rapid_entry(window)
        with session(binary, shots) as window:
            mixed_unit_paste(window)
    if mode in ('all', 'rapid', 'reorder'):
        with session(binary, shots) as window:
            reorder_history(window)
        if AT_SPI_PYTHON and mode != 'reorder':
            with session(binary, shots) as window:
                accessible_entry(window)
                repeated_errors(window)
            with session(binary, shots) as window:
                unsaved_changes(window)
            with session(binary, shots) as window:
                resume_after_open(window)
    if mode == 'recovery-sync':
        with session(binary, shots, sync_failure='recovery') as window:
            recovery_sync_session(window)
    if mode in ('all', 'blank'):
        with session(binary, shots) as window:
            build_singlet(window)
    if mode in ('all', 'study', 'role', 'record'):
        fault = mode if mode in ('role', 'record') else None
        with session(binary, shots, sync_failure=fault) as window:
            study_session(window, sync_failure=fault)
    if mode in ('all', 'glass'):
        with session(binary, shots) as window:
            glass_trial_session(window)
    if mode in ('all', 'lens-study'):
        with session(binary, shots) as window:
            lens_study_session(window)
    if peer:
        check(mode == 'recovery' and AT_SPI_PYTHON, 'Both recovery directions require AT-SPI')
        digests = {path: executable_digest(path) for path in (binary, peer)}
        check(digests[binary] != digests[peer], 'Expected two distinct recovery builds')
        print('Current SHA-256', digests[binary], 'Peer SHA-256', digests[peer], flush=True)
        forward = interrupted_session(peer, shots, reader=binary, digests=digests)
        reverse = interrupted_session(binary, shots, compact=True, reader=peer, digests=digests)
        check(forward == reverse, 'Recovered project bytes differ between builds')
        print('Both builds saved the same project SHA-256', hashlib.sha256(forward).hexdigest())
    elif mode in ('all', 'recovery'):
        interrupted_session(binary, shots)
        if AT_SPI_PYTHON:
            interrupted_session(binary, shots, compact=True)
    if mode in ('all', 'paths', 'beam'):
        with pinyin_session(ime == 'yes'):
            if mode in ('all', 'paths'):
                with session(binary, shots) as window:
                    path_session(window, ime == 'yes')
            if mode in ('all', 'beam'):
                beam_session(binary, shots, ime == 'yes')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path,
                        default=HERE / 'target/debug/meridian-workbench')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--desktop-only', dest='mode', action='store_const', const='desktop',
                      help='Build and reopen a singlet by keyboard, then verify 1.0 and 1.1 files')
    mode.add_argument('--gtk-portal-only', dest='mode', action='store_const', const='gtk-portal',
                      help='Exercise native GTK Open and Save As in a private session')
    parser.add_argument('--portal-root', type=Path,
                        help='Use Debian portal packages unpacked under this directory')
    mode.add_argument('--dense-pair-only', dest='mode', action='store_const', const='dense-pair',
                      help='Resize and pick a clipped million-ray pair in a release build')
    mode.add_argument('--wheel-only', dest='mode', action='store_const', const='wheel',
                      help='Zoom both plots and restore the locked comparison')
    mode.add_argument('--sweep-only', dest='mode', action='store_const', const='sweep',
                      help='Inspect a range of gaps without moving the detector')
    mode.add_argument('--reorder-only', dest='mode', action='store_const', const='reorder',
                      help='Move surfaces by button and drag, then undo, save and reopen')
    mode.add_argument('--rapid-only', dest='mode', action='store_const', const='rapid',
                      help='Enter multiple cells rapidly and verify the saved history')
    mode.add_argument('--paths-only', dest='mode', action='store_const', const='paths',
                      help='Only exercise typed Open and Save As paths')
    mode.add_argument('--recovery-only', dest='mode', action='store_const', const='recovery',
                      help='Only exercise the interrupted grid session')
    mode.add_argument('--recovery-sync-failure', dest='mode', action='store_const',
                      const='recovery-sync', help='Fail two directory syncs after a project save')
    parser.add_argument('--recovery-peer', type=Path,
                        help='An older workbench for bidirectional --recovery-only with AT-SPI')
    mode.add_argument('--blank-only', dest='mode', action='store_const', const='blank',
                      help='Build the singlet from one plane and navigate the 200-row lens')
    mode.add_argument('--studio-only', dest='mode', action='store_const', const='studio',
                      help='Build a Cooke triplet, refocus, exchange, reopen and add a film')
    mode.add_argument('--study-only', dest='mode', action='store_const', const='study',
                      help='Inspect, export and reopen imaging studies alongside an edited lens')
    mode.add_argument('--study-sync-failure', dest='mode', choices=('role', 'record'),
                      help='Inject one directory sync failure and retry the same study path')
    mode.add_argument('--glass-only', dest='mode', action='store_const', const='glass',
                      help='Cancel, compare, export and reopen a glass substitution')
    mode.add_argument('--lens-study-only', dest='mode', action='store_const', const='lens-study',
                      help='Inspect and export an unsaved lens as a checked study')
    mode.add_argument('--beam-only', dest='mode', action='store_const', const='beam',
                      help='Only exercise beam editing and beam draft recovery')
    parser.add_argument('--ime', action='store_true', help='Include the Fcitx 5 Pinyin check')
    args = parser.parse_args()
    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        parser.error(f'Build the workbench first. Missing executable {binary}')
    peer = args.recovery_peer.resolve() if args.recovery_peer else None
    if peer:
        if args.mode != 'recovery' or not AT_SPI_PYTHON:
            parser.error('--recovery-peer requires --recovery-only and AT_SPI_PYTHON')
        if not peer.is_file() or not os.access(peer, os.X_OK):
            parser.error(f'Missing recovery executable {peer}')
    required = ['xvfb-run', 'Xvfb', 'xauth', 'xdotool', 'xclip', 'dbus-run-session',
                'import', 'identify']
    if args.mode in ('role', 'record', 'recovery-sync'):
        if not AT_SPI_PYTHON or args.ime:
            parser.error('Sync failure checks require AT_SPI_PYTHON and a run without --ime')
        required.append('strace')
    if args.mode in ('all', 'blank', 'wheel'):
        required.append('convert')
    if args.portal_root and args.mode != 'gtk-portal':
        parser.error('--portal-root requires --gtk-portal-only')
    if args.mode == 'gtk-portal':
        if not AT_SPI_PYTHON or args.ime:
            parser.error('--gtk-portal-only requires AT_SPI_PYTHON and a separate run without --ime')
        required.append('gdbus')
        root = (args.portal_root or Path('/')).resolve()
        for name in ('xdg-desktop-portal', 'xdg-desktop-portal-gtk', 'xdg-permission-store'):
            tool = root / 'usr/libexec' / name
            if not tool.is_file() or not os.access(tool, os.X_OK):
                parser.error(f'Missing GTK portal executable {tool}')
    if args.mode == 'dense-pair' and not AT_SPI_PYTHON:
        parser.error('--dense-pair-only requires AT_SPI_PYTHON for the clipping and selection checks')
    if args.mode == 'desktop':
        if AT_SPI_PYTHON != '/usr/bin/python3' or args.ime:
            parser.error('--desktop-only requires AT_SPI_PYTHON=/usr/bin/python3 without --ime')
        required.append('gdbus')
    if args.ime:
        if args.mode in ('dense-pair', 'recovery', 'blank', 'study', 'glass', 'lens-study', 'rapid', 'reorder', 'wheel', 'sweep'):
            parser.error('--ime requires the beam or path workflow')
        required.extend(['fcitx5', 'fcitx5-remote', 'gdbus', 'xprop'])
    for exe in required:
        if not shutil.which(exe):
            parser.error(f'Install {exe} before running the X11 test')
    shots = tempfile.mkdtemp(prefix='meridian-workbench-x11-')
    print(f'PNG evidence in {shots}', flush=True)
    with tempfile.TemporaryDirectory(prefix='meridian-test-') as temporary:
        env = os.environ.copy()
        if args.mode == 'gtk-portal':
            env = {k: env[k] for k in ('PATH', 'LD_LIBRARY_PATH', 'GI_TYPELIB_PATH',
                                      'AT_SPI_PYTHON', 'LP_NUM_THREADS') if k in env}
            env['MERIDIAN_PORTAL_ROOT'] = str(root)
        for key in ['DISPLAY', 'WAYLAND_DISPLAY', 'WAYLAND_SOCKET', 'XAUTHORITY',
                    'DBUS_SESSION_BUS_ADDRESS', 'AT_SPI_BUS_ADDRESS', 'XMODIFIERS',
                    'FCITX_CONFIG_HOME', 'FCITX_DATA_HOME', 'FCITX_CACHE_HOME']:
            env.pop(key, None)
        for key in ['HOME', 'XDG_CACHE_HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME',
                    'XDG_STATE_HOME', 'XDG_RUNTIME_DIR', 'TMPDIR']:
            folder = Path(temporary) / key
            folder.mkdir(mode=0o700)
            env[key] = str(folder)
        env.update(GSETTINGS_BACKEND='memory', LIBGL_ALWAYS_SOFTWARE='1',
                   WINIT_X11_SCALE_FACTOR='1', XDG_SESSION_TYPE='x11', LC_ALL='C.UTF-8')
        # Every synthetic keystroke is explicit. Under load X11 auto-repeat
        # can otherwise inject text as xdotool releases shortcut modifiers.
        child = subprocess.run([
            'xvfb-run', '-a', '-s', '-screen 0 1560x980x24 -nolisten tcp -r',
            'dbus-run-session', '--', sys.executable, '-c', WORKER,
            SCRIPT, 'exercise', binary, shots, args.mode or 'all', 'yes' if args.ime else 'no',
            str(peer) if peer else '',
        ], cwd=temporary, env=env)
        if child.returncode:
            raise SystemExit(child.returncode)
    print('Native X11 workbench checks passed')


if __name__ == '__main__':
    main()
