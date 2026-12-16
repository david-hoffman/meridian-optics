#!/usr/bin/env python3
"""Measure native workbench process CPU in an isolated Linux X11 session.

Keep this script beside measure-x11.py, or supply --harness PATH.
Run against a release build. Use --caret blink for an earlier blinking build.
"""

import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import sys
import tempfile
import time


def measure(app, h, output, seconds, focus_control, theme, caret):
    check, window = h['require'], h['Window'](app)
    trial = h['Trial'](window, output)
    proc = Path('/proc') / str(app.pid)
    clock = ctypes.c_int()
    rc = ctypes.CDLL(None).clock_getcpuclockid(app.pid, ctypes.byref(clock))
    if rc:
        raise OSError(rc, os.strerror(rc))
    hz = os.sysconf('SC_CLK_TCK')
    samples = []

    def focused(expected=None):
        check(app.poll() is None, 'Application exited')
        wid = subprocess.check_output(['xdotool', 'getwindowfocus', '-f'], timeout=5)
        check(int(wid) == (window.window if expected is None else expected), 'Wrong focus')

    def point():
        # /proc/PID/stat fields 14 and 15. The comm field can contain spaces.
        stat = (proc / 'stat').read_text().rsplit(')', 1)[1].split()
        return time.monotonic_ns(), time.clock_gettime_ns(clock.value), int(stat[11]) + int(stat[12])

    def sample(name, action):
        before = point()
        action()
        after = point()
        wall, cpu, ticks = (b - a for a, b in zip(before, after))
        check(wall > 0 and cpu >= 0 and ticks >= 0, 'Invalid CPU accounting')
        percent = round(100 * cpu / wall, 6)
        samples.append(dict(phase=name, wall_ns=wall, cpu_ns=cpu, ticks=ticks, percent=percent))
        print(name, f'{wall / 1e9:.3f} s, {cpu / 1e6:.3f} ms CPU, {percent:.4f}%', flush=True)

    def observe(name, expected=None):
        time.sleep(2)  # Wait out input, worker completion and checkpoint scheduling.
        focused(expected)
        before = window.read(h['FRAME'])
        trial.capture(name, pixels=before)
        for _ in range(3):
            sample(name, lambda: time.sleep(seconds))
        focused(expected)
        if name != 'path-caret' or caret == 'steady':
            check(before == window.read(h['FRAME']), f'Frame changed during {name}')

    def caret_evidence():
        # Check the actual insertion point outside CPU samples. A missing
        # caret and a steady one otherwise look equally quiet.
        rect = (404, 390, 170, 40)
        ink = bytes((125, 83, 0) if theme == 'light' else (255, 222, 192))

        def position(data):
            # Xvfb BGRX, scale 1. Require two adjacent columns of caret ink.
            columns = [x for x in range(rect[2]) if
                       sum(data[i:i+3] == ink for i in range(4*x, len(data), 4*rect[2])) >= 14]
            if not columns:
                return None
            check(len(columns) == 2 and columns[1] == columns[0]+1, 'Unexpected caret shape')
            return columns[0]

        images = {}
        for _ in range(15):
            frame = window.read(rect)
            images[position(frame)] = frame
            time.sleep(0.1)
        visible = [x for x in images if x is not None]
        check(len(visible) == 1, 'Missing or moving insertion point')
        check((None in images) == (caret == 'blink'), f'Expected a {caret} caret')
        end = visible[0]
        trial.capture('caret-visible', rect, images[end])
        if None in images:
            trial.capture('caret-hidden', rect, images[None])
        for key in ('Home', 'End'):
            focused()
            subprocess.run(['xdotool', 'key', key], check=True, timeout=4)
            deadline = time.monotonic() + 4
            while time.monotonic() < deadline:
                frame = window.read(rect)
                x = position(frame)
                if x is not None and (x < end-10 if key == 'Home' else x == end):
                    trial.capture(f'caret-{key.lower()}', rect, frame)
                    break
                time.sleep(0.04)
            else:
                raise RuntimeError(f'Caret did not move after {key}')

    try:
        prior = trial.calibrate()
        if theme == 'dark':
            focused()
            window.key('Control_L', 'Alt_L', 'd')
            prior = trial.calibrate()
        start_counts = h['load_counters']()
        observe('unchanged')
        result = trial.trace('wake-best', prior, lambda: window.key('Control_L', 'Shift_L', 'f'))
        observe('after-best')
        subprocess.run(['xdotool', 'key', 'ctrl+alt+s'], check=True, timeout=4)
        time.sleep(0.6)
        focused()
        path = Path('private.json')
        subprocess.run(['xdotool', 'type', path.name], check=True, timeout=4)
        observe('path-caret')
        caret_evidence()
        if focus_control:
            # No keyboard events while focus is on the private display root.
            get_root = h['bind'](ctypes.CDLL('libX11.so.6'), 'XDefaultRootWindow',
                                 ctypes.c_ulong, ctypes.c_void_p)
            root = get_root(window.display)
            check(root and root != window.window, 'Missing X11 root')
            subprocess.run(['xdotool', 'windowfocus', '--sync', str(root)],
                           timeout=4, check=True)
            observe('path-unfocused', root)
            subprocess.run(['xdotool', 'windowfocus', '--sync', str(window.window)],
                           timeout=4, check=True)
            time.sleep(0.6)
        focused()
        window.key('Return')
        deadline = time.monotonic() + 10
        while not path.exists() and time.monotonic() < deadline:
            time.sleep(0.05)
        check(path.is_file(), 'No project file after saving')
        observe('after-save')
        check(h['footer'](window.read(h['FOOTER'])) == (trial.ready, result),
              'Saved view did not retain the Best result')
        shutil.copyfile(path, output / path.name)
        sample('active-control', lambda: trial.theme(6))
        focused()
        check(samples[-1]['ticks'] > 0 and samples[-1]['cpu_ns'] > 0,
              'No measured CPU in the visible theme changes')
        h['write_json'](output / 'samples.json', dict(
            theme=theme, caret=caret, samples=samples,
            ticks_per_second=hz, clock_resolution_s=time.clock_getres(clock.value),
            cgroup_before=start_counts, cgroup_after=h['load_counters'](),
            platform=platform.platform(), python=platform.python_version(),
            sha256=hashlib.sha256(Path(app.args[0]).read_bytes()).hexdigest()))
    finally:
        window.close(window.display)
        trial.finish()


def exercise(harness, binary, folder, seconds, focus_control, theme, caret):
    h = runpy.run_path(harness)
    private = Path.cwd()
    h['require'](all(Path(os.environ[k]) == private / k for k in h['PRIVATE_DIRS']) and
                 os.environ.get('DISPLAY', '').startswith(':') and
                 Path(os.environ['XAUTHORITY']) == private / 'TMPDIR/Xauthority',
                 'Expected a private Xvfb session')
    output = Path(folder)
    with (output / 'workbench.log').open('xb') as log:
        app = subprocess.Popen([binary], stdout=log, stderr=log)
        try:
            measure(app, h, output, int(seconds), focus_control == 'on', theme, caret)
        finally:
            if app.poll() is None:
                app.terminate()
                try:
                    app.wait(timeout=4)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait()


def main():
    script = Path(__file__).resolve()
    target = Path(os.environ.get('CARGO_TARGET_DIR', script.parent / 'target'))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--harness', type=Path, default=script.with_name('measure-x11.py'))
    parser.add_argument('--binary', type=Path, default=target / 'release/meridian-workbench')
    parser.add_argument('--out', type=Path, help='new directory, defaults to a fresh tempdir')
    parser.add_argument('--seconds', type=int, default=8, help='seconds per sample, three per phase')
    parser.add_argument('--focus-control', action='store_true',
                        help='also measure the same text field with the window unfocused')
    parser.add_argument('--theme', choices=['light', 'dark'], default='light')
    parser.add_argument('--caret', choices=['steady', 'blink'], default='steady',
                        help='expected insertion point behavior, use blink for the U35 baseline')
    args = parser.parse_args()
    if sys.platform != 'linux' or args.seconds < 1:
        parser.error('Linux and a positive sample duration required')
    harness = args.harness.resolve(strict=True)
    binary = args.binary.resolve(strict=True)
    os.umask(0o077)
    if args.out:
        args.out.mkdir()
        output = args.out.resolve()
    else:
        output = Path(tempfile.mkdtemp(prefix='meridian-idle-output-')).resolve()
    print(f'Evidence in {output}', flush=True)
    with tempfile.TemporaryDirectory(prefix='meridian-idle-') as tmp:
        private = Path(tmp).resolve()
        env = {k: os.environ[k] for k in ('PATH', 'LD_LIBRARY_PATH') if k in os.environ}
        for key in runpy.run_path(str(harness))['PRIVATE_DIRS']:
            (private / key).mkdir()
            env[key] = str(private / key)
        env.update(LANG='C.UTF-8', GSETTINGS_BACKEND='memory', LIBGL_ALWAYS_SOFTWARE='1',
                   WINIT_X11_SCALE_FACTOR='1', XDG_SESSION_TYPE='x11')
        auth = private / 'TMPDIR/Xauthority'
        auth.touch(exist_ok=False)
        worker = "import runpy,sys;runpy.run_path(sys.argv[1])['exercise'](*sys.argv[2:])"
        subprocess.run(['xvfb-run', '-a', '-f', auth, '-s', '-screen 0 1560x980x24 -nolisten tcp',
                        'dbus-run-session', '--', sys.executable, '-I', '-B', '-c', worker,
                        script, harness, binary, output, str(args.seconds),
                        'on' if args.focus_control else 'off', args.theme, args.caret],
                       env=env, cwd=private, check=True)


if __name__ == '__main__':
    main()
