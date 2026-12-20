#!/usr/bin/env python3
"""Measure visible workbench responses in private Linux X11 sessions.

Build prototypes/workbench with cargo build --release --locked. Run this
script with --quick for a short functional trial, --during-trace for
three palette round trips while inserting or --rapid-history for overlapping
edits. No system display, existing project or user profile is used. See the foreground measurement notes for
the sampling method, limitations and how to interpret the captured images.
"""

import argparse
from contextlib import suppress
import ctypes as c
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
from statistics import median
import subprocess
import sys
import tempfile
from time import perf_counter, sleep
import zlib


SCRIPT = Path(__file__).resolve()
ROOT = SCRIPT.parent
POPULATIONS = {65536: 256, 1048576: 1024}
FRAME = (0, 0, 1280, 820)
ROW = (25, 249, 275, 40)
FOOTER = (0, 785, 1280, 35)
PRIVATE_DIRS = ('HOME', 'XDG_CACHE_HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME',
                'XDG_STATE_HOME', 'XDG_RUNTIME_DIR', 'TMPDIR')


def require(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def elapsed(start):
    return round((perf_counter() - start) * 1000, 2)


def write_json(path, data):
    with path.open('x', encoding='utf-8') as stream:
        json.dump(data, stream, indent=2)
        stream.write('\n')


class XImage(c.Structure):
    """Xlib's public XImage prefix through bits_per_pixel."""
    _fields_ = [
        ('width', c.c_int), ('height', c.c_int), ('xoffset', c.c_int),
        ('format', c.c_int), ('data', c.c_void_p), ('byte_order', c.c_int),
        ('unit', c.c_int), ('bit_order', c.c_int), ('pad', c.c_int),
        ('depth', c.c_int), ('stride', c.c_int), ('bpp', c.c_int),
    ]


def bind(lib, symbol, result, *args):
    function = getattr(lib, symbol)
    function.argtypes = args
    function.restype = result
    return function


class Window:
    """Poll small regions without spawning a command for each sample."""

    def __init__(self, app):
        def xd(*args):
            return subprocess.check_output(['xdotool', *args], text=True, timeout=20).strip()

        wid = xd('search', '--sync', '--onlyvisible', '--all', '--pid', str(app.pid),
                 '--name', '^Meridian Optics$').splitlines()[0]
        geometry = dict(line.split('=', 1) for line in
                        xd('getwindowgeometry', '--shell', wid).splitlines() if '=' in line)
        require(int(xd('getwindowpid', wid)) == app.pid and
                tuple(int(geometry[k]) for k in ('X', 'Y', 'WIDTH', 'HEIGHT')) == FRAME,
                'Expected the test child at (0,0) with a 1280 × 820 window')
        xd('windowfocus', '--sync', wid)
        self.window = int(wid)
        x11 = c.CDLL('libX11.so.6')
        test = c.CDLL('libXtst.so.6')
        ptr, integer, uint, ulong = c.c_void_p, c.c_int, c.c_uint, c.c_ulong
        image = c.POINTER(XImage)
        self.get = bind(x11, 'XGetImage', image, ptr, ulong, integer, integer,
                        uint, uint, ulong, integer)
        self.destroy = bind(x11, 'XDestroyImage', integer, image)
        self.close = bind(x11, 'XCloseDisplay', integer, ptr)
        self.flush = bind(x11, 'XFlush', integer, ptr)
        self.keyboard = bind(test, 'XTestFakeKeyEvent', integer, ptr, uint, integer, ulong)
        self.motion = bind(test, 'XTestFakeMotionEvent', integer, ptr, integer,
                           integer, integer, ulong)
        self.button = bind(test, 'XTestFakeButtonEvent', integer, ptr, uint, integer, ulong)
        symbol = bind(x11, 'XStringToKeysym', ulong, c.c_char_p)
        keycode = bind(x11, 'XKeysymToKeycode', c.c_ubyte, ptr, ulong)
        self.display = bind(x11, 'XOpenDisplay', ptr, c.c_char_p)(None)
        require(self.display, 'Cannot open the private X server')
        self.keys = {key: keycode(self.display, symbol(key.encode('ascii')))
                     for key in 'Return Control_L Alt_L Shift_L o d f z'.split()}
        require(all(self.keys.values()), 'Incomplete X11 keyboard mapping')

    def key(self, *keys):
        start = perf_counter()
        for key in keys:
            self.keyboard(self.display, self.keys[key], 1, 0)
        for key in reversed(keys):
            self.keyboard(self.display, self.keys[key], 0, 0)
        self.flush(self.display)
        return start

    def click(self, x, y):
        start = perf_counter()
        self.motion(self.display, 0, x, y, 0)
        self.button(self.display, 1, 1, 0)
        self.button(self.display, 1, 0, 10)
        self.flush(self.display)
        return start

    def park(self):
        self.motion(self.display, 0, 1480, 960, 0)
        self.flush(self.display)

    def read(self, rect):
        # AllPlanes and ZPixmap, with the Xvfb 24-bit visual in BGRX storage.
        image = self.get(self.display, self.window, *rect, c.c_ulong(-1).value, 2)
        require(image, f'XGetImage failed at {rect}')
        try:
            p = image.contents
            require(p.bpp == 32 and p.depth == 24 and p.byte_order == 0 and
                    p.stride == rect[2] * 4 and p.height == rect[3] and p.data,
                    'Expected a little-endian Xvfb BGRX image')
            return c.string_at(p.data, p.stride * p.height)
        finally:
            self.destroy(image)


def footer(data):
    # Keep the status and result regions separate. Ignore button hover changes.
    stride = FOOTER[2] * 4

    def fingerprint(left, right):
        pixels = b''.join(data[i + 4*left:i + 4*right] for i in range(0, len(data), stride))
        return f'{zlib.crc32(pixels):08x}'

    return fingerprint(0, 85), fingerprint(850, FOOTER[2])


def crop(frame, rect):
    x, y, width, height = rect
    stride = FRAME[2] * 4
    return b''.join(frame[i:i+width*4] for i in range(y*stride+x*4, (y+height)*stride+x*4, stride))


class Trial:
    def __init__(self, window, output):
        self.window = window
        self.output = output
        self.png = runpy.run_path(str(ROOT.parent / 'grid/macos/smoke.py'))['png']
        self.actions = []
        self.samples = {}
        self.mismatches = {}
        self.ready = None

    def capture(self, name, rect=FRAME, pixels=None):
        if pixels is None:
            pixels = self.window.read(rect)
        rgb = bytearray(rect[2] * rect[3] * 3)
        rgb[0::3], rgb[1::3], rgb[2::3] = pixels[2::4], pixels[1::4], pixels[0::4]
        with (self.output / f'{name}.png').open('xb') as stream:
            stream.write(self.png(bytes(rgb), *rect[2:]))

    def finish(self):
        # Keep encoding and evidence I/O out of the polling loop.
        write_json(self.output / 'timings.json', self.actions)
        for (left, right), data in self.samples.items():
            self.capture(f'footer-{left}-{right}', FOOTER, data)
        for name, (before, after, data) in self.mismatches.items():
            self.capture(f'mismatch-{name}-before', ROW, before)
            self.capture(f'mismatch-{name}-after', ROW, after)
            self.capture(f'mismatch-{name}-footer', FOOTER, data)

    def calibrate(self):
        self.window.park()
        sleep(0.72)
        # Wait for the initial example's teal CPU status. Use this session's
        # glyph pixels instead of a checksum tied to one machine or font.
        start = perf_counter()
        while elapsed(start) < 12000:
            data = self.window.read(FOOTER)
            for i in range(0, len(data), FOOTER[2] * 4):
                strip = data[i:i + 85*4]
                if any(g > r + 50 and b > r + 40
                       for b, g, r in zip(strip[0::4], strip[1::4], strip[2::4])):
                    self.ready, first = footer(data)
                    self.samples[self.ready, first] = data
                    return first
            sleep(0.05)
        raise RuntimeError('Initial CPU footer did not appear')

    def trace(self, name, prior, trigger, cancel_on=None, check_row=True):
        original = self.window.read(ROW) if check_row else None
        events, stale = [], []
        last = cancel = None
        state = 'timeout'
        start = trigger()
        while elapsed(start) < 55000:
            row = self.window.read(ROW) if check_row else None
            data = self.window.read(FOOTER)
            left, right = footer(data)
            at = elapsed(start)
            if row != original and left == self.ready and right == prior:
                stale.append(at)
                self.mismatches.setdefault(name, (original, row, data))
            if (left, right) != last:
                events.append([at, left, right])
                last = left, right
                self.samples.setdefault(last, data)
            if left == self.ready and right != prior:
                state = 'presented'
                break
            if cancel_on and cancel is None and left == cancel_on:
                cancel = elapsed(start)
                self.window.click(200, 803)
            if (cancel is not None and at - cancel > 12 and right == prior
                    and left not in (self.ready, cancel_on)):
                state = 'cancelled'
                break
            sleep(0.003)
        record = dict(name=name, state=state, ms=at, events=events, cancel_ms=cancel,
                      stale_prior_ms=[stale[0], stale[-1], len(stale)] if stale else [])
        self.actions.append(record)
        print(f'{name}: {state} at {at:.2f} ms', flush=True)
        require(state != 'timeout', f'Timed out observing {name}')
        return right

    def theme(self, steps):
        dark = (2, 166, 1, 1)
        color = self.window.read(dark)
        times = []
        for _ in range(steps):
            sleep(0.32)
            start = self.window.key('Control_L', 'Alt_L', 'd')
            while (new := self.window.read(dark)) == color:
                require(elapsed(start) < 20000, 'Theme change timed out')
                sleep(0.003)
            times.append(elapsed(start))
            color = new
        self.actions.append(dict(name='theme', times_ms=times))
        print(f'Theme median {median(times):.2f} ms', flush=True)

    def during_trace(self, prior):
        # The first Insert follows the front surface. Later ones follow
        # the selected rear surface. Calibrate the expected metrics anew.
        w = self.window
        cpu, tracing = {}, {}
        start_y = FOOTER[1] * FRAME[2] * 4

        def switch():
            return w.key('Control_L', 'Alt_L', 'd')

        def insert():
            return w.click(54, 161)

        def undo():
            return w.key('Control_L', 'z')

        def metrics(data):
            # Exclude the revision, which advances even on Undo.
            line = FOOTER[2] * 4
            return b''.join(data[i + 1000*4:i + line] for i in range(0, len(data), line))

        initial = w.read(FOOTER)
        require(footer(initial) == (self.ready, prior), 'Open has not settled')
        # Observe Insert in each theme. The stable CPU and tracing labels
        # must be distinct. Inspect the retained footer images with the run.
        for palette in ('dark', 'light'):
            switch()
            sleep(0.48)
            stable = w.read(FOOTER)
            self.ready, previous = footer(stable)
            cpu[palette] = self.ready
            current = self.trace('calibrate-' + palette, previous, insert)
            expected = metrics(w.read(FOOTER))
            require(expected != metrics(stable), 'Insert did not change the displayed metrics')
            busy = {left for _, left, right in self.actions[-1]['events']
                    if left != self.ready and right == previous}
            if not busy:
                self.actions.append(dict(name='during-trace', state='no calibration interval'))
                return
            require(len(busy) == 1, 'Ambiguous tracing label')
            tracing[palette] = busy.pop()
            w.park()
            sleep(0.32)
            prior = self.trace('restore-' + palette, current, undo)
            sleep(0.32)
            require(metrics(w.read(FOOTER)) == metrics(stable), 'Undo changed initial metrics')
        require(len(set(cpu.values()) | set(tracing.values())) == 4,
                'The two palettes did not produce distinct status labels')

        for index in range(3):
            previous = {}
            for palette in ('dark', 'light'):
                switch()
                sleep(0.32)
                label, previous[palette] = footer(w.read(FOOTER))
                require(label == cpu[palette], 'Unexpected status before Insert')
            require(previous['light'] == prior, 'Unexpected revision before Insert')
            record = dict(name='during-trace', trial=index, state='incomplete',
                          previous=previous, cpu=cpu, tracing=tracing, observations=[])
            self.actions.append(record)
            frames = []
            start = insert()
            for step, palette in enumerate(('light', 'dark', 'light')):
                if step:
                    start = switch()
                target = tracing[palette], previous[palette]
                while True:
                    data = w.read(FOOTER)
                    key = footer(data)
                    self.samples.setdefault(key, data)
                    if key == target:
                        frame = w.read(FRAME)
                        # Check the palette independently of the status, in
                        # the same XGetImage frame. This is the background
                        # pixel (2,166) also monitored by the idle trial.
                        offset = (166 * FRAME[2] + 2) * 4
                        pixel = frame[offset:offset+3]
                        correct = max(pixel) < 64 if palette == 'dark' else min(pixel) > 220
                        if correct and footer(frame[start_y:]) == target:
                            at = elapsed(start)
                            frames.append(frame)
                            record['observations'].append(dict(palette=palette, ms=at, footer=key))
                            break
                    if key[0] in cpu.values() and key[1] not in previous.values():
                        record['state'] = 'result arrived before all three frames'
                        self.capture('early-result')
                        return
                    require(elapsed(start) < 55000, f'No confirmed {palette} tracing frame')
                    sleep(0.003)
            # All timing and full-frame sampling precede PNG compression.
            require(frames[0][start_y:] == frames[2][start_y:],
                    'Return to light changed the tracing footer')
            while True:
                data = w.read(FOOTER)
                label, current = footer(data)
                if label == cpu['light'] and current != prior:
                    require(metrics(data) == expected, 'Unexpected inserted metrics')
                    break
                require(elapsed(start) < 55000, 'Insert did not present a current result')
                sleep(0.003)
            self.samples[label, current] = data
            for step, frame in enumerate(frames):
                self.capture(f'busy-{index}-{step}', pixels=frame)
            self.capture(f'current-{index}')
            w.park()
            sleep(0.32)
            prior = self.trace(f'undo-busy-{index}', current, undo)
            sleep(0.32)
            require(metrics(w.read(FOOTER)) == metrics(initial), 'Undo failed to restore metrics')
            record['state'] = 'verified'
            self.capture(f'restored-{index}')

    def open_dense(self, name, prior):
        self.window.key('Control_L', 'Alt_L', 'o')
        sleep(0.40)
        subprocess.run(['xdotool', 'type', '--delay', '6', 'dense.json'],
                       timeout=6, check=True)
        sleep(0.30)
        prior = self.trace(name, prior, lambda: self.window.key('Return'), check_row=False)
        sleep(0.70)
        return prior

    def rapid_history(self, prior):
        w = self.window
        steps = [('insert', lambda: w.click(54, 161)),
                 ('undo', lambda: w.key('Control_L', 'z')),
                 ('redo', lambda: w.key('Control_L', 'Shift_L', 'z')),
                 ('restore', lambda: w.key('Control_L', 'z'))]
        start_y = FOOTER[1] * FRAME[2] * 4
        initial = w.read(FOOTER)
        controls = []
        record = dict(name='rapid-history', state='incomplete', observations=[])
        self.actions.append(record)
        # First let every action reach the CPU footer.
        for name, action in steps:
            previous = prior
            prior = self.trace('control-' + name, prior, action)
            busy = {left for _, left, right in self.actions[-1]['events']
                    if left != self.ready and right == previous}
            if not busy:
                record['state'] = 'no calibration interval'
                return
            require(len(busy) == 1, 'Ambiguous tracing label')
            tracing = self.samples[busy.pop(), previous]
            w.park()
            sleep(0.32)
            frame = w.read(FRAME)
            controls.append((crop(frame, ROW), tracing, frame[start_y:]))
            self.capture('control-' + name, pixels=frame)
        # Insert selects the plane. Redo keeps the rear surface selected.
        # Both Undos must restore the same selected row and metrics.
        rows = [row for row, _, _ in controls]
        require(rows[0] != rows[1] and rows[2] != rows[1] and rows[1] == rows[3],
                'Unexpected control rows')
        metrics = [crop(data, (990, 0, 290, 35)) for _, _, data in controls]
        require(metrics[0] != metrics[1] and metrics[:2] == metrics[2:] and
                metrics[1] == crop(initial, (990, 0, 290, 35)), 'Unexpected control metrics')
        # Split in the blank space between the lens and plot revisions.
        # Each target uses its own lens revision and the original plot.

        def lens(data):
            return crop(data, (0, 0, 342, 35))

        def plot(data):
            return crop(data, (342, 0, 938, 35))

        require(len({lens(t) for _, t, _ in controls}) == 4, 'Repeated lens revision')
        original = plot(controls[0][1])
        final = w.read(FRAME)
        prior = self.open_dense('reopen', prior)
        require(w.read(FOOTER) == initial, 'Reopen did not restore the initial result')
        frames = []
        for (name, action), (expected, target, _) in zip(steps, controls):
            start = action()
            if name == 'insert':
                w.park()
            while True:
                frame = w.read(FRAME)
                data = frame[start_y:]
                _, right = footer(data)
                if right != prior:
                    record['state'] = 'result arrived during history'
                    self.capture('early-result', pixels=frame)
                    return
                if lens(data) == lens(target) and crop(frame, ROW) == expected:
                    require(plot(data) == original, 'Displayed plot revision or metrics changed')
                    frames.append(frame)
                    record['observations'].append(dict(action=name, ms=elapsed(start)))
                    break
                require(elapsed(start) < 55000, f'Timed out waiting for {name}')
                sleep(0.003)
        while True:
            data = w.read(FOOTER)
            if footer(data)[0] == self.ready:
                require(data == final[start_y:], 'Final revision or result differs from control')
                break
            require(elapsed(start) < 55000, 'Final Undo did not complete')
            sleep(0.003)
        sleep(0.50)
        result = w.read(FRAME)
        self.capture('restored-history', pixels=result)
        for (name, _), frame in zip(steps, frames):
            self.capture('pending-' + name, pixels=frame)
        require(result == final, 'Restored frame differs from settled control')
        record['state'] = 'verified'

    def run(self, mode):
        quick = mode == 'quick'
        w = self.window
        prior = self.open_dense('open', self.calibrate())
        self.capture('loaded')
        if mode == 'history':
            return self.rapid_history(prior)
        if mode == 'during':
            return self.during_trace(prior)
        self.theme(2 if quick else 10)
        sleep(0.48)
        self.capture('warm')
        for i in range(1 if quick else 3):
            sleep(0.28)
            prior = self.trace(f'best-{i}', prior, lambda: w.key('Control_L', 'Shift_L', 'f'))
            sleep(0.28)
            prior = self.trace(f'undo-{i}', prior, lambda: w.key('Control_L', 'z'))

        def insert():
            return w.click(54, 161)

        sleep(0.48)
        prior = self.trace('insert', prior, insert)
        busy = next((label for _, label, _ in self.actions[-1]['events']
                     if label != self.ready), None)
        sleep(0.55)
        self.capture('inserted')
        w.park()
        sleep(0.48)
        prior = self.trace('undo-insert', prior, lambda: w.key('Control_L', 'z'))
        sleep(0.55)
        if busy:
            # Target only the tracing status actually seen on the first Insert.
            current = self.trace('insert-then-cancel', prior, insert, cancel_on=busy)
            sleep(0.25)
            self.capture('cancel-attempt')
            if current == prior:
                w.park()
                sleep(0.30)
                status = footer(w.read(FOOTER))
                require(status[0] not in (busy, self.ready) and status[1] == prior,
                        'Cancellation did not retain the previous result')
                w.key('Control_L', 'Shift_L', 'f')
                sleep(0.45)
                require(footer(w.read(FOOTER)) == status, 'Best changed cancelled results')
                self.trace('retry', prior, lambda: w.click(213, 803))
            else:
                print('Result arrived before cancellation took effect', flush=True)
        else:
            print('No visible tracing interval on Insert, skipping Cancel', flush=True)
        sleep(0.30)
        self.capture('end')


def peak_rss(pid):
    with suppress(OSError):
        for line in Path(f'/proc/{pid}/status').read_text().splitlines():
            if line.startswith('VmHWM:'):
                return int(line.split()[1])


def exercise(binary, folder, mode):
    # This function runs only under xvfb-run, never as a CLI entry point.
    private = Path.cwd()
    require(all(Path(os.environ[k]) == private / k for k in PRIVATE_DIRS) and
            os.environ.get('DISPLAY', '').startswith(':') and
            Path(os.environ['XAUTHORITY']) == private / 'TMPDIR/Xauthority',
            'Expected a fresh private Xvfb session')
    output = Path(folder)
    shutil.copyfile(output / 'dense.json', private / 'dense.json')
    with (output / 'workbench.log').open('xb') as log:
        app = subprocess.Popen([binary], stdout=log, stderr=log)
        try:
            window = Window(app)
            trial = Trial(window, output)
            try:
                trial.run(mode)
                require(app.poll() is None, 'Workbench exited unexpectedly')
                write_json(output / 'memory.json', dict(peak_kib=peak_rss(app.pid)))
            except Exception:
                if app.poll() is None:
                    with suppress(Exception):
                        trial.capture('failure')
                raise
            finally:
                window.close(window.display)
                trial.finish()
        finally:
            if app.poll() is None:
                app.terminate()
                try:
                    app.wait(timeout=4)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait()


def measure(binary, folder, n, mode):
    quick = mode == 'quick'
    folder.mkdir(mode=0o700)
    model = json.loads((ROOT.parents[1] / 'examples/singlet.json').read_text(encoding='utf-8'))
    model['analysis'].update(rings=POPULATIONS[n], azimuths=POPULATIONS[n])
    write_json(folder / 'dense.json', model)
    with tempfile.TemporaryDirectory(prefix='meridian-foreground-') as tmp:
        env = os.environ.copy()
        for key in ('DISPLAY', 'WAYLAND_DISPLAY', 'WAYLAND_SOCKET', 'XAUTHORITY',
                    'DBUS_SESSION_BUS_ADDRESS', 'AT_SPI_BUS_ADDRESS'):
            env.pop(key, None)
        for key in PRIVATE_DIRS:
            path = Path(tmp).resolve() / key
            path.mkdir(mode=0o700)
            env[key] = str(path)
        env.update(GSETTINGS_BACKEND='memory', LIBGL_ALWAYS_SOFTWARE='1',
                   WINIT_X11_SCALE_FACTOR='1', XDG_SESSION_TYPE='x11')
        worker = "import runpy,sys;runpy.run_path(sys.argv[1])['exercise'](*sys.argv[2:])"
        auth = Path(env['TMPDIR']) / 'Xauthority'
        auth.touch(mode=0o600, exist_ok=False)
        subprocess.run(['xvfb-run', '-a', '-f', auth, '-s', '-screen 0 1560x980x24 -nolisten tcp',
                        'dbus-run-session', '--', sys.executable, '-c', worker, SCRIPT,
                        binary, folder, mode],
                       cwd=tmp, env=env, check=True)

    actions = json.loads((folder / 'timings.json').read_text(encoding='utf-8'))
    by_name = {r['name']: r for r in actions}
    result = json.loads((folder / 'memory.json').read_text(encoding='utf-8'))
    stale = [r['stale_prior_ms'] for r in actions if r.get('stale_prior_ms')]
    result.update(rays=n, actions_with_stale_samples=len(stale),
                  longest_observed_stale_ms=round(max((b-a for a, b, _ in stale), default=0), 2))
    for name in ('open', 'insert', 'undo-insert', 'retry'):
        if name in by_name:
            result[name.replace('-', '_') + '_ms'] = by_name[name]['ms']
    if mode == 'history':
        result.update(by_name['rapid-history'])
        print(json.dumps(result, indent=2), flush=True)
        return result
    if mode == 'during':
        trials = [r for r in actions if r['name'] == 'during-trace']
        require(trials, 'No attempt to observe a live trace')
        result['state'] = trials[-1]['state']
        result['verified_pairs_ms'] = [[o['ms'] for o in r['observations'][1:]]
                                       for r in trials if r['state'] == 'verified']
        print(json.dumps(result, indent=2), flush=True)
        return result
    for name in ('theme', 'best', 'undo'):
        samples = (by_name['theme']['times_ms'] if name == 'theme' else
                   [by_name[f'{name}-{i}']['ms'] for i in range(1 if quick else 3)])
        result[f'{name}_ms'] = dict(median=round(median(samples), 2),
                                    minimum=min(samples), maximum=max(samples))
    cancel = by_name.get('insert-then-cancel')
    result['cancel'] = 'no visible opportunity'
    if cancel and cancel['cancel_ms'] is not None:
        result['cancel'] = cancel['state']
        result['after_cancel_click_ms'] = round(cancel['ms'] - cancel['cancel_ms'], 2)
    print(json.dumps(result, indent=2), flush=True)
    return result


def load_counters():
    counters = {}
    with suppress(OSError):
        for line in Path('/sys/fs/cgroup/cpu.stat').read_text().splitlines():
            name, value = line.split()
            counters[name] = int(value)
    return counters


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target'))
    parser.add_argument('--binary', type=Path, default=target / 'release/meridian-workbench',
                        help='built executable, defaults to the release profile')
    parser.add_argument('--out', type=Path, help='new evidence directory, defaults to a fresh tempdir')
    parser.add_argument('--rays', type=int, choices=POPULATIONS, help='one workload, defaults to both')
    modes = parser.add_mutually_exclusive_group()
    parser.set_defaults(mode='full')
    modes.add_argument('--quick', dest='mode', action='store_const', const='quick',
                       help='two toggles and one Best/Undo pair')
    modes.add_argument('--during-trace', dest='mode', action='store_const', const='during',
                       help='observe three theme round trips during million-ray traces')
    modes.add_argument('--rapid-history', dest='mode', action='store_const', const='history',
                       help='repeat Insert, Undo, Redo and Undo while tracing')
    args = parser.parse_args()
    if args.mode in ('during', 'history'):
        if args.rays not in (None, 1048576):
            parser.error('The tracing experiment requires the full 1048576-ray workload')
        args.rays = 1048576
    if sys.platform != 'linux':
        parser.error('This optional X11 measurement requires Linux')
    for command in ('xvfb-run', 'Xvfb', 'xauth', 'xdotool', 'dbus-run-session'):
        if shutil.which(command) is None:
            parser.error(f'Missing {command}')
    binary = args.binary.resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        parser.error(f'Build the release executable first. Missing {binary}')
    os.umask(0o077)  # Evidence and temporary profiles are private to this run.
    if args.out:
        try:
            args.out.mkdir(mode=0o700)
        except OSError as err:
            parser.error(f'Choose a new directory under an existing parent. {err}')
        output = args.out.resolve()
    else:
        output = Path(tempfile.mkdtemp(prefix='meridian-foreground-results-')).resolve()
    print(f'Evidence in {output}', flush=True)
    digest = hashlib.sha256()
    with binary.open('rb') as source:
        for block in iter(lambda: source.read(1024 * 1024), b''):
            digest.update(block)
    report = dict(started_utc=datetime.now(timezone.utc).isoformat(), quick=args.mode == 'quick',
                  mode=args.mode,
                  binary_sha256=digest.hexdigest(), machine=platform.machine(),
                  kernel=platform.release(), python=platform.python_version(),
                  cpu_before=load_counters(), cases=[])
    for key in ('cpu.max', 'memory.max'):
        with suppress(OSError):
            report[key] = (Path('/sys/fs/cgroup') / key).read_text().strip()
    try:
        for n in ([args.rays] if args.rays else POPULATIONS):
            print(f'Measuring {n:,} rays', flush=True)
            report['cases'].append(measure(binary, output / str(n), n, args.mode))
    finally:
        report.update(cpu_after=load_counters(), finished_utc=datetime.now(timezone.utc).isoformat())
        write_json(output / 'summary.json', report)


if __name__ == '__main__':
    main()
