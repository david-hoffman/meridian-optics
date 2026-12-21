"""U146 and U147. Exercise the verified installed launcher inside the offline Debian pilot."""

from contextlib import ExitStack
import json
from math import hypot
import os
from pathlib import Path
import re
import runpy
from statistics import median
import subprocess
from tempfile import TemporaryDirectory
from types import SimpleNamespace

WIDTH, HEIGHT = 1280, 820


def surface(tree, pid):
    """Accept only a native, focused client at the tested size."""
    pending = [tree]
    while pending:
        node = pending.pop()
        if node.get('pid') == pid and node.get('focused') and node.get('shell') == 'xdg_shell':
            if (node['rect']['width'], node['rect']['height']) == (WIDTH, HEIGHT):
                return node['id']
        pending.extend(node.get('nodes', ()))
        pending.extend(node.get('floating_nodes', ()))
    return None


def rendered(frame):
    """Check the full RGB frame, including a dark navy masthead and light editor."""
    magic, size, limit, pixels = frame.split(b'\n', 3)
    if ((magic, size, limit) != (b'P6', f'{WIDTH} {HEIGHT}'.encode(), b'255')
            or len(pixels) != 3 * WIDTH * HEIGHT):
        raise RuntimeError('Unexpected Wayland frame format or size')
    header = pixels[:3 * WIDTH * 40]
    dark = sum(r < 60 and g < 90 and b < 120 and b > r + 20
               for r, g, b in zip(header[0::3], header[1::3], header[2::3], strict=True))
    light = sum(r > 210 for r in pixels[::3])
    if dark < WIDTH * 10 or light < WIDTH * HEIGHT // 4:
        raise RuntimeError(f'Missing Wayland editor, {dark} header and {light} light pixels')
    return pixels


def check_spot(pixels, *, focused):
    """Measure the white RMS dashes against the bar at the fixed pilot viewport."""
    # The plot fits vertically with 126.5 px from the center to either limit.
    # Check the ruler independently, then use its measured end-to-end span.
    limit, bar, rms = (30, 20, 13.108) if focused else (80, 50, 39.263)
    spans = []
    for y in range(750, 763):
        row = pixels[3 * (WIDTH * y + 510):3 * (WIDTH * y + 620):3]
        spans.extend(len(m[0]) - 1 for m in re.finditer(rb'[\x60-\xff]{60,}', row))
    if len(spans) != 1 or abs(spans[0] - 126.5 * bar / limit) > 1:
        raise RuntimeError(f'Unexpected {bar} µm scale bar in the Wayland frame')
    expected = rms * spans[0] / bar
    quadrants = [[], [], [], []]
    for y in range(500, 735):
        for x in range(650, 876):
            i = 3 * (WIDTH * y + x)
            rgb = pixels[i:i + 3]
            if min(rgb) > 180 and max(rgb) - min(rgb) < 22:
                dx, dy = x - 762.5, y - 617
                if (radius := hypot(dx, dy)) > 7:  # omit the centroid marker
                    quadrants[(dx > 0) + 2 * (dy > 0)].append(radius)
    if any(len(q) < 30 or abs(median(q) - expected) > 1.5 for q in quadrants):
        raise RuntimeError(f'Missing or displaced {rms} µm RMS circle in the Wayland frame')
    print(f'U146 {rms} µm RMS, measured radius {median(sum(quadrants, [])):.3f} px, '
          f'{bar} µm bar spans {spans[0]} px', flush=True)


def check_grid(pixels):
    """At 1× the last three heading lines just above row 194 stay plain grey."""
    def red(y):
        return pixels[3 * (WIDTH * y + 29):3 * (WIDTH * y + 454):3]

    if any(len(red(y)) != 425 or min(red(y)) < 220 or max(red(y)) > 245
           for y in (206, 207, 208)):
        raise RuntimeError('Missing or overpainted prescription heading')
    # Require text on both sides of the tested strip. Blank frames, a
    # shifted heading and entirely hidden rows are not positive controls.
    for rows in (range(188, 202), range(236, 252)):
        if sum(r < 180 for y in rows for r in red(y)) < 100:
            raise RuntimeError('Missing column captions or visible surface values')


def exercise_long(stage, bench, keys, path_dialog, capture):
    """Repeat the public 200-row edit, then reopen each preceding copy."""
    fixture = runpy.run_path(str(bench.HERE.parents[1] / 'tools/long_prescription.py'))
    public = Path.cwd() / 'public long.json'
    if stage == 'fresh':
        with public.open('xb') as stream:
            stream.write(fixture['fixture'](fixture['INITIAL']))
        source = public
    else:
        source = Path.cwd() / ('fresh long.json' if stage == 'upgrade' else 'upgrade long.json')
        fixture['verify_edited_bytes'](source.read_bytes())
    before = source.read_bytes()
    path_dialog('o', 'Open project', source)
    initial, edited = str(fixture['INITIAL']), str(fixture['EDITED'])

    def expect_gap(value):
        rms = 'RMS 2.463 µm' if value == initial else 'RMS 3.769 µm'
        bench.await_label(rms)
        bench.verify_labels('128 / 128 rays', rms,
                            cell=('Surface 200 · rear · Gap mm', f'{value}. Press Enter to edit'))

    def clipboard_matches(value):
        try:
            return subprocess.check_output(['wl-paste', '-n'], timeout=3) == value.encode()
        except subprocess.CalledProcessError:
            return False  # no current offer during a change of ownership

    def clipboard(value):
        subprocess.run(['wl-copy'], input=value.encode(), check=True, timeout=4,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        bench.wait_for(lambda: clipboard_matches(value), 'Wayland clipboard offer failed')

    bench.await_label('128 / 128 rays')
    bench.focus_accessible('Surface 1 · air001 · Radius mm')
    keys('-k', 'End', '-s', '120', '-k', 'Right')
    expected = initial if stage == 'fresh' else edited
    expect_gap(expected)
    if stage == 'upgrade':  # the earlier build can predate the viewport fix
        check_grid(capture())
    clipboard('waiting for row 200 Copy')
    keys('-M', 'ctrl', '-k', 'c', '-m', 'ctrl')
    bench.wait_for(lambda: clipboard_matches(expected), 'Row 200 Copy lost precision')
    if stage != 'rollback':
        # On upgrade exercise the candidate's editor too. Temporarily
        # paste the initial value and undo back to the imported model.
        other = edited if stage == 'fresh' else initial
        keys('-k', 'Return')
        clipboard(other + ' mm')
        keys('-M', 'ctrl', '-k', 'a', '-m', 'ctrl')
        keys('-M', 'ctrl', '-k', 'v', '-m', 'ctrl')
        keys('-k', 'Return')
        expect_gap(other)
        undo = ('-M', 'ctrl', '-k', 'z', '-m', 'ctrl')
        keys(*undo)
        expect_gap(expected)
        keys('-M', 'ctrl', '-M', 'shift', '-k', 'z', '-m', 'shift', '-m', 'ctrl')
        expect_gap(other)
        if stage == 'upgrade':
            keys(*undo)
            expect_gap(edited)
    saved = Path.cwd() / f'{stage} long.json'
    path_dialog('s', 'Save project as', saved)
    bench.await_label('Saved')
    raw = saved.read_bytes()
    fixture['verify_edited_bytes'](raw)
    bench.check(source.read_bytes() == before and (stage == 'fresh' or raw == before),
                'Row 200 Save As changed its source or lost precision')
    print('U147', stage, 'saved', len(raw), 'bytes at', edited, 'mm', flush=True)


def close_client(pid, window, run, wait):
    # Sway sends xdg_toplevel.close. Observe a clean exit before the
    # registered_child context reaps the process or performs cleanup.
    run('swaymsg', f'[con_id={window}]', 'kill')
    status = wait(lambda: os.waitid(os.P_PID, pid, os.WEXITED | os.WNOHANG | os.WNOWAIT),
                  'No normal exit after Wayland close')
    if status.si_code != os.CLD_EXITED or status.si_status != 0:
        raise RuntimeError('Abnormal workbench exit')


def exercise(pilot, stage, name):
    check = pilot['check']
    check(stage in ('fresh', 'upgrade', 'rollback') and os.getuid() == os.geteuid() != 0
          and Path.cwd() == Path('/home/tester/User files') and Path('/etc/meridian-u60').is_file(),
          'Expected a disposable unprivileged Debian session')
    check(not any(k in os.environ for k in ('DISPLAY', 'WAYLAND_DISPLAY', 'WAYLAND_SOCKET', 'SWAYSOCK')),
          'Inherited an existing display')
    os.environ.update(WLR_BACKENDS='headless', WLR_RENDERER='pixman', XDG_CURRENT_DESKTOP='sway',
                      AT_SPI_PYTHON='/usr/bin/python3')
    bench = SimpleNamespace(**runpy.run_path(str(pilot['HERE'] / 'smoke-x11.py')))
    run, wait = bench.command, bench.wait_for

    def stop(process):
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=3)

    with ExitStack() as stack:
        temp = stack.enter_context(TemporaryDirectory(dir=os.environ['XDG_RUNTIME_DIR']))
        os.environ['XDG_RUNTIME_DIR'] = temp
        home = Path(temp)
        config = home / 'sway.conf'
        config.write_text('xwayland disable\nswaybg_command -\ndefault_border none\n'
                          f'output * mode {WIDTH}x{HEIGHT}\n')
        server = subprocess.Popen(['sway', '-c', config])
        stack.callback(stop, server)

        def display(pattern):
            if server.poll() is not None:
                raise RuntimeError(f'Sway exited with status {server.returncode}')
            return next((p for p in home.glob(pattern) if p.is_socket()), None)

        def sway(command):
            return json.loads(run('swaymsg', '-rt', command))

        os.environ['SWAYSOCK'] = str(wait(lambda: display('sway-ipc.*.sock'), 'Missing Sway IPC'))
        os.environ['WAYLAND_DISPLAY'] = wait(lambda: display('wayland-*'), 'Missing Wayland display').name
        check('xwayland disable' in sway('get_config')['config'], 'Unexpected compositor config')
        print('U146', stage, 'Sway', sway('get_version')['human_readable'], flush=True)
        keyboard = subprocess.Popen(['wtype', '-s', '120000', '-k', 'F5'])
        stack.callback(stop, keyboard)
        wait(lambda: any(n['type'] == 'keyboard' for n in sway('get_inputs')), 'No virtual keyboard')
        run('gdbus', 'call', '--session', '--dest', 'org.a11y.Bus', '--object-path',
            '/org/a11y/bus', '--method', 'org.freedesktop.DBus.Properties.Set',
            'org.a11y.Status', 'IsEnabled', '<true>')
        pid = stack.enter_context(pilot['registered_child']('/', stage, name))
        window = wait(lambda: surface(sway('get_tree'), pid), 'No focused native workbench')
        proc = Path('/proc') / str(pid)
        check((proc / 'exe').samefile(Path('/') / pilot['EXE']) and proc.stat().st_uid == os.getuid(),
              'Launcher did not start the installed workbench as tester')

        def keys(*sequence):
            check(surface(sway('get_tree'), pid) == window, 'Wayland client lost focus')
            run('wtype', '-s', '80', *sequence, '-s', '120')

        def path_dialog(shortcut, title, path):
            keys('-M', 'ctrl', '-M', 'alt', '-k', shortcut, '-m', 'alt', '-m', 'ctrl')
            bench.await_label(title)
            keys('-M', 'ctrl', '-k', 'a', '-m', 'ctrl')
            keys('-d', '35', str(path))
            keys('-k', 'Return')
            bench.await_label(path.name)

        def capture():
            return rendered(subprocess.check_output(['grim', '-t', 'ppm', '-'], timeout=5))

        bench.await_label('RMS 39.263 µm')
        bench.verify_labels('2048 / 2048 rays', 'Min RMS 13.108 µm at 48.625408 mm')
        before = capture()
        check_spot(before, focused=False)
        if stage == 'fresh':
            keys('-M', 'ctrl', '-M', 'shift', '-k', 'f', '-m', 'shift', '-m', 'ctrl')
        else:
            prior = Path.cwd() / ('fresh focus.json' if stage == 'upgrade' else 'upgrade focus.json')
            path_dialog('o', 'Open project', prior)
        bench.await_label('RMS 13.108 µm')
        bench.verify_labels('2048 / 2048 rays', 'Unsaved' if stage == 'fresh' else 'Saved')
        after = capture()
        check_spot(after, focused=True)
        changed = sum(a != b for a, b in zip(before, after, strict=True))
        check(changed > 1000, 'Wayland display did not update after focus')
        saved = Path.cwd() / f'{stage} focus.json'
        path_dialog('s', 'Save project as', saved)
        bench.await_label('Saved')
        model = json.loads(saved.read_bytes())
        expected = json.loads((pilot['HERE'].parents[1] / 'examples/singlet.json').read_bytes())
        gap = model['surfaces'][1]['gap']
        check(abs(gap - 48.62540776710226) < 1e-9, f'Unexpected focus gap {gap} mm')
        expected['surfaces'][1]['gap'] = gap
        check(model == expected, 'Saved model differs beyond the detector gap')
        if stage != 'fresh':
            check(saved.read_bytes() == prior.read_bytes(), 'Changed prescription after reopen')

        exercise_long(stage, bench, keys, path_dialog, capture)
        check(surface(sway('get_tree'), pid) == window, 'Unexpected window before close')
        close_client(pid, window, run, wait)
        print('U146', stage, 'xdg_shell', changed, 'changed RGB channels, gap', gap, 'mm',
              pilot['digest'](saved.read_bytes()), flush=True)
