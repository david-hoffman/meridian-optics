"""U146 to U148. Exercise the verified installed launcher inside the offline Debian pilot."""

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


def rendered(frame, *, scale=1):
    """Check the full RGB frame, including a dark navy masthead and light editor."""
    width, height = WIDTH * scale, HEIGHT * scale
    magic, size, limit, pixels = frame.split(b'\n', 3)
    if ((magic, size, limit) != (b'P6', f'{width} {height}'.encode(), b'255')
            or len(pixels) != 3 * width * height):
        raise RuntimeError('Unexpected Wayland frame format or size')
    header = pixels[:3 * width * 40 * scale]
    dark = sum(r < 60 and g < 90 and b < 120 and b > r + 20
               for r, g, b in zip(header[0::3], header[1::3], header[2::3], strict=True))
    light = sum(r > 210 for r in pixels[::3])
    if dark < width * 10 * scale or light < width * height // 4:
        raise RuntimeError(f'Missing Wayland editor, {dark} header and {light} light pixels')
    return pixels


def check_spot(pixels, *, focused, scale=1):
    """Measure the white RMS dashes against the bar at the fixed pilot viewport."""
    # The plot fits vertically with 126.5 px from the center to either limit.
    # Check the ruler independently, then use its measured end-to-end span.
    limit, bar, rms = (30, 20, 13.108) if focused else (80, 50, 39.263)
    width = WIDTH * scale
    spans = []
    for y in range(750 * scale, 763 * scale):
        row = pixels[3 * (width * y + 510 * scale):3 * (width * y + 620 * scale):3]
        spans.extend(len(m[0]) - 1 for m in re.finditer(rb'[\x60-\xff]{60,}', row))
    # Measure the stroke's outer endpoints. At 2× the white stroke
    # covers three scanlines including its antialiased edges.
    if len(spans) != 2 * scale - 1 or any(abs(span / scale - 126.5 * bar / limit) > 1
                                          for span in spans):
        raise RuntimeError(f'Unexpected {bar} µm scale bar in the Wayland frame')
    expected = rms * median(spans) / bar
    quadrants = [[], [], [], []]
    for y in range(500 * scale, 735 * scale):
        for x in range(650 * scale, 876 * scale):
            i = 3 * (width * y + x)
            rgb = pixels[i:i + 3]
            if min(rgb) > 180 and max(rgb) - min(rgb) < 22:
                dx, dy = (x + 0.5) - 763 * scale, (y + 0.5) - 617.5 * scale
                if (radius := hypot(dx, dy)) > 7 * scale:  # omit the centroid marker
                    quadrants[(dx > 0) + 2 * (dy > 0)].append(radius)
    if any(len(q) < 30 or abs(median(q) - expected) > 1.5 * scale for q in quadrants):
        raise RuntimeError(f'Missing or displaced {rms} µm RMS circle in the Wayland frame')
    print(f'U146 {rms} µm RMS, measured radius {median(sum(quadrants, [])):.3f} px, '
          f'{bar} µm bar spans {median(spans)} px', flush=True)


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


def clipboard_matches(value):
    try:
        return subprocess.check_output(['wl-paste', '-n'], timeout=3) == value.encode()
    except subprocess.CalledProcessError:
        return False  # no current offer during a change of ownership


def clipboard(bench, value):
    subprocess.run(['wl-copy'], input=value.encode(), check=True, timeout=4,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    bench.wait_for(lambda: clipboard_matches(value), 'Wayland clipboard offer failed')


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

    bench.await_label('128 / 128 rays')
    bench.focus_accessible('Surface 1 · air001 · Radius mm')
    keys('-k', 'End', '-s', '120', '-k', 'Right')
    expected = initial if stage == 'fresh' else edited
    expect_gap(expected)
    if stage == 'upgrade':  # the earlier build can predate the viewport fix
        check_grid(capture())
    clipboard(bench, 'waiting for row 200 Copy')
    keys('-M', 'ctrl', '-k', 'c', '-m', 'ctrl')
    bench.wait_for(lambda: clipboard_matches(expected), 'Row 200 Copy lost precision')
    if stage != 'rollback':
        # On upgrade exercise the candidate's editor too. Temporarily
        # paste the initial value and undo back to the imported model.
        other = edited if stage == 'fresh' else initial
        keys('-k', 'Return')
        clipboard(bench, other + ' mm')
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


def exercise_scaled(bench, keys, path_dialog, capture, tab_to, check_singlet, path):
    """U148. Observe AT-SPI focus but use only the keyboard to construct and move rows."""
    check, labels, wait = bench.check, bench.verify_labels, bench.await_label
    check(not os.path.lexists(path), 'Expected a new 2× singlet destination')
    rays = '2048 / 2048 rays'
    rear = 'Surface 2 · s2 · Radius mm'
    moved = 'Surface 1 · s2 · Radius mm'
    redo = ('-M', 'ctrl', '-M', 'shift', '-k', 'z', '-m', 'shift', '-m', 'ctrl')

    def ctrl(key):
        keys('-M', 'ctrl', '-k', key, '-m', 'ctrl')

    def activate(name):
        tab_to(SimpleNamespace(key=lambda key: keys('-k', key)),
               bench.accessibility_snapshot, 'button', name)
        keys('-k', 'space')

    def paste(value):
        clipboard(bench, value)
        ctrl('v')
        keys('-k', 'Return')

    def save():
        ctrl('s')
        wait('Saved')
        return path.read_bytes()

    ctrl('n')
    wait('Afocal')
    activate('+ Insert')
    labels(cell=(rear, 'Plane. Press Enter to edit'))
    keys('-k', 'Home')
    labels(cell=('Surface 1 · s1 · Stop · Radius mm', 'Plane. Press Enter to edit'))
    block = '0.05 m\t5000 µm\t1.5\t10 mm\r\n−50 mm\t0.049152542372881356 m\tAir\t'
    error = 'row 2, Clear semi-diameter — expected a finite length in m, mm or µm'
    paste(block + '1 cm')
    labels('Revision 2', 'Afocal', 'No cells changed', error,
           entry=('Row 1   ·   Radius', f'{error}. No cells changed.'))
    ctrl('a')
    paste(block + '10 mm')
    wait('RMS 39.263 µm')
    labels('Revision 3', rays, absent=('No cells changed', 'Afocal', error))
    check_spot(capture(scale=2), focused=False, scale=2)
    path_dialog('s', 'Save project as', path)
    wait('Saved')
    original = path.read_bytes()
    check_singlet(original)
    # One Undo must recover both unedited planes, including every cell
    # preceding the bad unit in the first attempt.
    ctrl('z')
    wait('Afocal')
    planes = json.loads((bench.HERE.parents[1] / 'examples/blank.json').read_bytes())
    planes['surfaces'].append(planes['surfaces'][0] | {'id': 's2'})
    check(json.loads(save()) == planes, 'Partial paste or incorrect history before the singlet')
    keys(*redo)
    wait('RMS 39.263 µm')
    check(save() == original, 'Redo changed the constructed singlet')

    keys('-k', 'End')
    labels(cell=(rear, '-50. Press Enter to edit'))
    # Shift+Tab would first select a different row. Leave the grid
    # without changing the selected surface, then traverse the toolbar.
    keys('-k', 'Escape')
    activate('Move up')
    diagnostic = 'object.launch_z: launch before the clear edge of row 1'
    labels(diagnostic, 'Saved', 'Revision 5', cell=(rear, '-50. Press Enter to edit'))
    check(path.read_bytes() == original and save() == original, 'Rejected move changed the file')
    paste('−51 mm')
    wait('RMS 13.004 µm')
    labels('Revision 6', rays, cell=(rear, '-51. Press Enter to edit'), absent=(diagnostic,))
    corrected = save()
    check_singlet(corrected, corrected=True)
    keys('-k', 'Escape')
    activate('Move up')
    wait('RMS 3421.323 µm')
    labels('Revision 7', rays, 'Surface 2 · s1 · Stop', cell=(moved, '-51. Press Enter to edit'))
    final = save()
    check_singlet(final, moved=True)
    ctrl('z')
    wait('RMS 13.004 µm')
    labels('Revision 8', cell=(rear, '-51. Press Enter to edit'))
    check(save() == corrected, 'Undo changed the corrected lens')
    keys(*redo)
    wait('RMS 3421.323 µm')
    labels('Revision 9', cell=(moved, '-51. Press Enter to edit'))
    check(save() == final, 'Redo changed the reordered lens')
    print('U148 2× paste, rejection, correction and move verified with Undo and Redo', flush=True)


def close_client(pid, window, run, wait):
    # Sway sends xdg_toplevel.close. Observe a clean exit before the
    # registered_child context reaps the process or performs cleanup.
    run('swaymsg', f'[con_id={window}]', 'kill')
    status = wait(lambda: os.waitid(os.P_PID, pid, os.WEXITED | os.WNOHANG | os.WNOWAIT),
                  'No normal exit after Wayland close')
    if status.si_code != os.CLD_EXITED or status.si_status != 0:
        raise RuntimeError('Abnormal workbench exit')


def exercise(pilot, stage, name, *, tab_to, check_singlet):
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

        def capture(*, scale=1):
            return rendered(subprocess.check_output(['grim', '-t', 'ppm', '-'], timeout=5), scale=scale)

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
        lens = Path.cwd() / '2x lens.json'
        if stage == 'upgrade':
            run('swaymsg', f'output HEADLESS-1 mode {2 * WIDTH}x{2 * HEIGHT} scale 2')
            wait(lambda: any(o['name'] == 'HEADLESS-1' and o['scale'] == 2
                             and (o['rect']['width'], o['rect']['height']) == (WIDTH, HEIGHT)
                             for o in sway('get_outputs')), 'Missing 2× output')
            exercise_scaled(bench, keys, path_dialog, capture, tab_to, check_singlet, lens)
        elif stage == 'rollback':
            check_singlet(lens.read_bytes(), moved=True)
            path_dialog('o', 'Open project', lens)
            bench.await_label('RMS 3421.323 µm')
            bench.verify_labels('Surface 2 · s1 · Stop', 'Surface 1 · s2', 'Saved',
                                '2048 / 2048 rays', 'RMS 3421.323 µm')
            print('U148 rollback reopened reordered copy at 3421.323 µm', flush=True)
        check(surface(sway('get_tree'), pid) == window, 'Unexpected window before close')
        close_client(pid, window, run, wait)
        print('U146', stage, 'xdg_shell', changed, 'changed RGB channels, gap', gap, 'mm',
              pilot['digest'](saved.read_bytes()), flush=True)
