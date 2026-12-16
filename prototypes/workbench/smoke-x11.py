#!/usr/bin/env python3
"""Exercise a built workbench under a private X server and retain PNG evidence.

Run cargo build --locked in prototypes/workbench, then python3 smoke-x11.py.
Requires Linux, Xvfb, xauth, xdotool, xclip, dbus-run-session, ImageMagick
and software OpenGL. No input goes to an existing display or clipboard.
The interruption check kills one disposable child only after its checkpoint
has published. Pass --recovery-only to skip the general editing walkthrough.
Set AT_SPI_PYTHON to a Python executable with gi.repository.Atspi installed
to also validate screen-reader output (requires gdbus and at-spi2-core).
"""
import argparse
from contextlib import contextmanager, suppress
import json
from math import isclose
import os
from pathlib import Path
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


def wait_for(probe, reason):
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        result = probe()
        if result:
            return result
        time.sleep(0.08)
    raise RuntimeError(reason)


def interrupted_session(binary, shots):
    # Only use the private profile prepared by main. Every project, user data
    # file, selection and process manipulated by this check belongs to it.
    data = Path(os.environ['XDG_DATA_HOME'])
    check(data == Path.cwd() / 'XDG_DATA_HOME'
          and Path(os.environ['HOME']) == Path.cwd() / 'HOME',
          'Recovery test requires the disposable profile')
    journal = data / 'meridian-optics/recovery-v1'
    source = Path.cwd() / 'source project.json'
    copy = Path.cwd() / 'recovered project.json'
    raw = '−8.125 mm\t42.8e+ µm'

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

    with session(binary, shots) as w:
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
        w.capture('recovery-before-interruption')
        # Intentionally bypass all normal exit handlers on this test child only.
        w.process.kill()
        check(w.process.wait(timeout=6) == -signal.SIGKILL, 'Child exited unexpectedly')

    # The source path is a byte array in the v1 JSON header. Only the
    # interrupted edit should be associated with a named project.
    interrupted = crashed.read_bytes()
    check(header(crashed)['source'] == list(os.fsencode(source)),
          'Interrupted session does not identify its source')
    with session(binary, shots) as w:
        w.capture('recovery-prompt')
        verify_labels('Recover a session', 'Open a copy')
        w.click(415, 455)  # Open a copy, without consuming the interrupted session.
        restored = wait_for(lambda: with_draft(checkpoints() - {crashed}),
                            'Restored draft did not get its own checkpoint')
        check(header(restored)['source'] is None,
              'Restored copy must be untitled')
        w.capture('recovery-restored-draft')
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
        w.capture('recovery-saved')

    # A fresh launch must still offer the interrupted edit. Discard is a
    # two-step operation, with no deletion until the explicit confirmation.
    with session(binary, shots) as w:
        w.click(510, 455)  # Discard…
        time.sleep(0.65)  # The confirmation has a 600 ms double-click guard.
        w.capture('recovery-confirm-discard')
        verify_labels('Permanently delete this copy', 'Keep')
        check(crashed.read_bytes() == interrupted, 'Unconfirmed discard deleted the copy')
        w.click(445, 472)  # Permanently delete this copy
        wait_for(lambda: not any(journal.iterdir()), 'Discard left recovery entries')
        w.capture('recovery-empty')
        verify_labels('No interrupted sessions found.')

    final = source.stat()
    check(source.read_bytes() == original and os.path.samestat(initial, final)
          and initial.st_mtime_ns == final.st_mtime_ns,
          'Recovery changed the original project')
    check(not any(journal.iterdir()), 'Session shutdown left a recovery file')
    print('Recovery preserved the source, invalid draft and full-precision edit', flush=True)


@contextmanager
def session(binary, shots):
    app = subprocess.Popen([binary])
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


def exercise(binary, shots, mode):
    # This entry point runs only inside xvfb-run and dbus-run-session.
    if AT_SPI_PYTHON:
        command('gdbus', 'call', '--session', '--dest', 'org.a11y.Bus',
                '--object-path', '/org/a11y/bus', '--method',
                'org.freedesktop.DBus.Properties.Set', 'org.a11y.Status', 'IsEnabled', '<true>')
    if mode == 'all':
        with session(binary, shots) as window:
            walkthrough(window)
    interrupted_session(binary, shots)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path,
                        default=HERE / 'target/debug/meridian-workbench')
    parser.add_argument('--recovery-only', action='store_true',
                        help='Only exercise the interrupted-session workflow')
    args = parser.parse_args()
    binary = args.binary.resolve()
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
            SCRIPT, 'exercise', binary, shots, 'recovery' if args.recovery_only else 'all',
        ], cwd=temporary, env=env)
        if child.returncode:
            raise SystemExit(child.returncode)
    print('Native X11 workbench checks passed')


if __name__ == '__main__':
    main()
