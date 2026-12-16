#!/usr/bin/env python3
"""Exercise a built workbench under a private X server and retain PNG evidence.

Run cargo build --locked in prototypes/workbench, then python3 smoke-x11.py.
Requires Linux, Xvfb, xauth, xdotool, xclip, dbus-run-session, ImageMagick
and software OpenGL. No input goes to an existing display or clipboard.
Set AT_SPI_PYTHON to a Python executable with gi.repository.Atspi installed
to also validate screen-reader output (requires gdbus and at-spi2-core).
"""
import argparse
from contextlib import suppress
import json
from math import isclose
import os
from pathlib import Path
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
    from gi.repository import Atspi

    def labels(node):
        yield node.get_name()
        for i in range(node.get_child_count()):
            yield from labels(node.get_child_at_index(i))

    Atspi.init()
    print(json.dumps(list(labels(Atspi.get_desktop(0)))))


def verify_labels(*expected):
    if AT_SPI_PYTHON:
        labels = json.loads(command(AT_SPI_PYTHON, '-c', WORKER, SCRIPT, 'read_labels'))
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

    def click(self, x, y):
        command('xdotool', 'mousemove', '--window', self.id, str(x), str(y))
        time.sleep(0.1)
        command('xdotool', 'click', '1')
        self.park()
        time.sleep(0.18)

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

    def expect(self, expected):
        # A leftover paste must never satisfy a failed Copy.
        self.clipboard('waiting for Copy')
        self.key('ctrl+c')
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
        self.paste(str(file))
        self.key('Return')
        time.sleep(0.4)


def walkthrough(w):
    light = w.capture('initial')
    verify_labels('2048 / 2048 rays', 'RMS 39.263 µm', 'Revision 1')
    # Merely displaying a slider must preserve the stored detector bits.
    w.gap(INITIAL)
    w.click(*RADIUS_CELL)
    w.expect('50')
    w.key('Return', '0', 'Return')
    w.capture('invalid-radius')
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
    command('xdotool', 'windowsize', '--sync', w.id, '770', '680')
    w.capture('narrow', (770, 680))
    w.click(355, 69)  # Plots
    w.capture('narrow-plots', (770, 680))
    verify_labels('Optical layout', 'Detector spot')


def exercise(binary, shots):
    # This entry point runs only inside xvfb-run and dbus-run-session.
    if AT_SPI_PYTHON:
        command('gdbus', 'call', '--session', '--dest', 'org.a11y.Bus',
                '--object-path', '/org/a11y/bus', '--method',
                'org.freedesktop.DBus.Properties.Set', 'org.a11y.Status', 'IsEnabled', '<true>')
    app = subprocess.Popen([binary])
    try:
        window = Window(app, Path(shots))
        try:
            walkthrough(window)
        except Exception:
            with suppress(Exception):
                window.capture('failure', None)
            raise
    finally:
        app.terminate()
        try:
            app.wait(timeout=4)
        except subprocess.TimeoutExpired:
            app.kill()
            app.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path,
                        default=HERE / 'target/debug/meridian-workbench')
    binary = parser.parse_args().binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        parser.error(f'Build the workbench first. Missing executable {binary}')
    for exe in ['xvfb-run', 'Xvfb', 'xauth', 'xdotool', 'xclip', 'dbus-run-session',
                'import', 'identify']:
        if not shutil.which(exe):
            parser.error(f'Install {exe} before running the X11 test')
    shots = tempfile.mkdtemp(prefix='meridian-workbench-x11-')
    print(f'PNG evidence in {shots}', flush=True)
    with tempfile.TemporaryDirectory(prefix='meridian-test-') as temporary:
        env = os.environ.copy()
        for key in ['DISPLAY', 'WAYLAND_DISPLAY', 'WAYLAND_SOCKET', 'XAUTHORITY',
                    'DBUS_SESSION_BUS_ADDRESS', 'AT_SPI_BUS_ADDRESS']:
            env.pop(key, None)
        for key in ['HOME', 'XDG_CACHE_HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME',
                    'XDG_STATE_HOME', 'XDG_RUNTIME_DIR', 'TMPDIR']:
            folder = Path(temporary) / key
            folder.mkdir(mode=0o700)
            env[key] = str(folder)
        env.update(GSETTINGS_BACKEND='memory', LIBGL_ALWAYS_SOFTWARE='1',
                   WINIT_X11_SCALE_FACTOR='1', XDG_SESSION_TYPE='x11')
        child = subprocess.run([
            'xvfb-run', '-a', '-s', '-screen 0 1560x980x24 -nolisten tcp',
            'dbus-run-session', '--', sys.executable, '-c', WORKER,
            SCRIPT, 'exercise', binary, shots,
        ], cwd=temporary, env=env)
        if child.returncode:
            raise SystemExit(child.returncode)
    print('Native X11 workbench checks passed')


if __name__ == '__main__':
    main()
