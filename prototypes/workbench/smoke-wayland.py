#!/usr/bin/env python3
"""Exercise a real Pinyin candidate window on an isolated Wayland desktop."""

import argparse
from contextlib import ExitStack
import importlib.util
import json
import os
import re
from pathlib import Path
import socket
import struct
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent


def helpers(name, script):
    spec = importlib.util.spec_from_file_location(name, script)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def confirm_popup(log, preedit):
    # Fcitx may also create a brief status surface when switching engines.
    # Require a live popup with a buffer during this specific preedit.
    events = log.read_text(errors='replace').rsplit('.get_input_popup_surface(', 1)
    popup = re.match(r'new id (zwp_input_popup_surface_v2#\d+), (wl_surface#\d+)\)', events[-1])
    if len(events) != 2 or popup is None:
        raise RuntimeError('No native input-method popup')
    role, surface = popup.groups()
    tail = events[-1]
    if (f'.set_preedit_string("{preedit}",' not in tail
            or f'{role}.text_input_rectangle(' not in tail or f'{role}.destroy()' in tail
            or f'{surface}.attach(wl_buffer#' not in tail or f'{surface}.commit()' not in tail
            or f'{surface}.attach(nil,' in tail):
        raise RuntimeError(f'Expected a live candidate surface for {preedit!r}')
    return surface


def moved_frame(log, offset, surface, scale, *, popup=False):
    """Check one transition, using only the object IDs on this connection."""
    data = log.read_bytes()
    before = data[:offset].decode(errors='replace')
    events = data[offset:].decode(errors='replace')
    outputs = dict(re.findall(r'(wl_output#\d+)\.scale\((\d+)\)', before))
    scales = re.findall(r'get_fractional_scale\(new id (wp_fractional_scale_v1#\d+), '
                        + surface + r'\)', before)
    # Sway can send enter and leave in either order. The two connections
    # use different IDs for the very same displays.
    def moved(action, density):
        return any(f'{surface}.{action}({out})' in events for out, value in outputs.items()
                   if int(value) == density)

    if (not scales or not moved('leave', 3 - scale) or not moved('enter', scale)
            or f'{surface}.destroy()' in events
            or (popup and '.get_input_popup_surface(' in events)):
        raise RuntimeError(f'Expected the same {surface} to move to the {scale}× display')

    # A screenshot alone could contain the old frame scaled by Sway.
    # Require the new density, a fresh software buffer and a submitted frame.
    _, _, redraw = events.partition(f'{scales[-1]}.preferred_scale({120 * scale})')
    for match in re.finditer(r'\.create_buffer\(new id (wl_buffer#\d+), \d+, (\d+), (\d+),', redraw):
        buffer, w, h = match.groups()
        size = int(w), int(h)
        if min(size) < 1 or (not popup and size != (1280 * scale, 820 * scale)):
            continue
        _, _, attached = redraw[match.end():].partition(f'{surface}.attach({buffer},')
        pending, committed, _ = attached.partition(f'{surface}.commit()')
        if committed and f'{surface}.attach(' not in pending:
            return size
    raise RuntimeError(f'Missing fresh {scale}× frame on {surface}')


def read_radius():
    # Use the system Python for GI, just like bench.read_labels. Read text
    # and description together so a candidate label cannot stand in for text.
    import gi
    gi.require_version('Atspi', '2.0')
    from gi.repository import Atspi

    def visit(node):
        if node is None:
            raise SystemExit(os.EX_TEMPFAIL)
        labels.append(node.get_name())
        if (node.get_role() == Atspi.Role.ENTRY
                and node.get_state_set().contains(Atspi.StateType.FOCUSED)):
            entries.append([node.get_name(), Atspi.Text.get_text(node, 0, -1), node.get_description()])
        for i in range(node.get_child_count()):
            visit(node.get_child_at_index(i))

    Atspi.init()
    labels, entries = [], []
    visit(Atspi.get_desktop(0))
    print(json.dumps([labels, entries]))


def check_trace(events, target):
    if not ('zwp_text_input_v3#' in events and '.preedit_string("ni hao",' in events
            and '.preedit_string("guang xue",' in events and '.commit_string("光学")' in events):
        raise RuntimeError(f'Expected native text-input-v3 preedit and selection for {target}')
    positions = set(re.findall(r'zwp_text_input_v3#\d+\.set_cursor_rectangle\(([^)]+)\)', events))
    if len(positions) != 1:
        raise RuntimeError(f'Expected one stable {target} rectangle, saw {positions}')
    print(target, 'input rectangle in logical pixels', positions.pop())


def private(binary, shots, scale, move):
    # Only the child of a new dbus-run-session enters this function.
    home = Path.cwd()
    if (str(home) != os.environ['HOME'] or str(home) != os.environ['XDG_RUNTIME_DIR']
            or any(k in os.environ for k in ('DISPLAY', 'SWAYSOCK', 'WAYLAND_DISPLAY',
                                              'WAYLAND_SOCKET', 'AT_SPI_BUS_ADDRESS'))):
        raise RuntimeError('Expected an isolated test desktop')
    os.environ['DBUS_SYSTEM_BUS_ADDRESS'] = os.environ['DBUS_SESSION_BUS_ADDRESS']
    grid = helpers('grid', HERE.parent / 'grid/smoke-wayland.py')
    grid.SHOTS = Path(shots)
    bench = helpers('bench', HERE / 'smoke-x11.py')
    run, wait, keys = grid.run, grid.wait_for, grid.keys
    check = bench.check
    scale = int(scale)
    width, height = 1280 * scale, 820 * scale
    output = 'HEADLESS-1'

    def sway(item):
        return json.loads(run('swaymsg', '-rt', item))

    def change_output(raw, label, preedit, popup):
        nonlocal output, scale, width, height
        scale = 3 - scale
        output = 'HEADLESS-2' if output == 'HEADLESS-1' else 'HEADLESS-1'
        width, height = 1280 * scale, 820 * scale
        ime_log = grid.SHOTS / 'ime.log'
        app, = re.findall(r'\.get_xdg_surface\(new id xdg_surface#\d+, (wl_surface#\d+)\)',
                          trace.read_text(errors='replace'))
        offset = trace.stat().st_size
        ime_offset = ime_log.stat().st_size
        run('swaymsg', 'move workspace to output ' + output)
        wait(lambda: any(o['name'] == output and o['focused'] and o['scale'] == scale
                         for o in sway('get_outputs')), f'focus on {output}')
        def redrawn():
            # A preferred-scale event can precede the corresponding
            # frame by several compositor cycles on a busy machine.
            try:
                return (moved_frame(trace, offset, app, scale),
                        moved_frame(ime_log, ime_offset, popup, scale, popup=True))
            except RuntimeError:
                return False

        frame, candidate = wait(redrawn, f'workbench and candidate redraw on {output}')
        check(confirm_popup(ime_log, preedit) == popup, 'Lost candidate during move')
        capture(raw + '-moved', 'Project path', label)
        check(confirm_popup(ime_log, preedit) == popup and redrawn(),
              'Lost candidate during capture')
        print(f'{preedit} on {output} at {scale}×, workbench {frame}, candidate {candidate}')

    def focused():
        nodes = [sway('get_tree')]
        while nodes:
            node = nodes.pop()
            if node.get('pid') == client.pid and node.get('focused') and node.get('visible'):
                return (node.get('shell') == 'xdg_shell' and
                        (node['rect']['width'], node['rect']['height']) == (1280, 820))
            nodes.extend(node['nodes'] + node['floating_nodes'])
        return False

    def capture(name, *labels, absent=(), editing=True):
        check(focused(), 'Lost native workbench focus')

        def settled():
            try:
                bench.verify_labels(*labels, entry=('Project path', '') if editing else None,
                                    absent=absent)
            except RuntimeError:
                return False
            return True


        # Software rendering at 2× can leave the previous preedit visible
        # after the last wtype key. Observe the actual update before capture.
        wait(settled, f'{name} focus and labels {labels}')
        if move:
            time.sleep(0.3)
            path = grid.SHOTS / (name + '.png')
            run('grim', '-o', output, '-s', str(scale), path)
            with path.open('rb') as png:
                check(struct.unpack_from('>II', png.read(24), 16) == (width, height),
                      f'Wrong resolution for {name}')
        else:
            grid.capture(name, width, height)
        check(focused() and settled(), f'Focus or content changed during {name}')

    def text_commits():
        return len(re.findall(rb'zwp_text_input_v3#\d+\.commit\(\)', trace.read_bytes()))

    def input_ready(previous):
        # This private seat has one client and one input method. Let Fcitx
        # receive the new cursor state before injecting the next key. A
        # preedit sent with the preceding serial can be dropped by Sway.
        sent = text_commits()
        received = re.findall(rb'zwp_input_method_v2#\d+\.done\(\)',
                              (grid.SHOTS / 'ime.log').read_bytes())
        return sent > previous and sent == len(received)

    def readback(value):
        keys('-M', 'ctrl', '-k', 'a', '-m', 'ctrl')
        grid.expect_copy(value)
        previous = text_commits()
        keys('-k', 'End')
        wait(lambda: input_ready(previous), 'input method update after End')

    with ExitStack() as stack:
        def launch(log, *args, trace=False):
            stream = stack.enter_context((grid.SHOTS / (log + '.log')).open('w'))
            env = dict(os.environ, WAYLAND_DEBUG='client') if trace else os.environ
            proc = subprocess.Popen(args, stdout=stream, stderr=stream, env=env)
            stack.callback(grid.stop, proc)
            return proc

        run('gdbus', 'call', '--session', '--dest', 'org.a11y.Bus', '--object-path',
            '/org/a11y/bus', '--method', 'org.freedesktop.DBus.Properties.Set',
            'org.a11y.Status', 'IsEnabled', '<true>')
        config = home / 'sway.conf'
        config.write_text('xwayland disable\nswaybg_command -\ndefault_border none\n'
                          f'output * mode {width}x{height} scale {scale}\n')
        launch('sway', 'sway', '-c', config)

        def display(pattern):
            return wait(lambda: next((p for p in home.glob(pattern) if p.is_socket()), None),
                        pattern)

        os.environ['SWAYSOCK'] = str(display('sway-ipc.*.sock'))
        path = display('wayland-*')
        os.environ['WAYLAND_DISPLAY'] = path.name
        check('xwayland disable' in sway('get_config')['config'], 'Unexpected compositor config')
        print(f"Sway {sway('get_version')['human_readable']} · scale {scale}")
        launch('keyboard', 'wtype', '-s', '120000', '-k', 'F5')
        pointer = stack.enter_context(socket.socket(socket.AF_UNIX))
        pointer.settimeout(3)
        pointer.connect(str(path))
        double_click = grid.pointer(pointer)
        wait(lambda: {'pointer', 'keyboard'} <= {n['type'] for n in sway('get_inputs')}, 'seat')

        profile = home / 'config/fcitx5/profile'
        profile.parent.mkdir(parents=True, exist_ok=True)
        profile.write_text(
            '[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=pinyin\n\n'
            '[Groups/0/Items/0]\nName=keyboard-us\nLayout=\n\n'
            '[Groups/0/Items/1]\nName=pinyin\nLayout=\n\n[GroupOrder]\n0=Default\n')
        ime = launch('ime', 'fcitx5', '-D', '--ui', 'classicui', '--disable', 'all', '--enable',
                     'keyboard,pinyin,wayland,waylandim,classicui,punctuation,dbus,dbusfrontend',
                     trace=True)
        run('gdbus', 'wait', '--session', 'org.fcitx.Fcitx5', '--timeout', '4')
        time.sleep(0.8)
        client = launch('client', binary, trace=True)
        wait(focused, 'native xdg_shell client')
        time.sleep(0.7)
        capture('initial', 'Revision 1', 'RMS 39.263 µm', '2048 / 2048 rays', editing=False)

        # A candidate must never replace a selected, already journaled radius.
        radius = 'Row 1   ·   Radius'
        error = 'row 1, Radius — expected a finite length in m, mm or µm'
        journal = home / 'data/meridian-optics/recovery-v1'
        trace = grid.SHOTS / 'client.log'
        original = json.loads((HERE.parents[1] / 'examples/singlet.json').read_bytes())

        def pending():
            files = list(journal.glob('meridian-*.draft'))
            if not files:
                return None
            check(len(files) == 1, 'Expected one isolated recovery file')
            try:
                magic, header, body = files[0].read_bytes().split(b'\n', 2)
            except FileNotFoundError:  # Cancellation can remove it after glob.
                return None
            meta = json.loads(header)
            text = body[meta['model_len']:-8]
            check(json.loads(body[:meta['model_len']]) == original, 'Recovery model changed')
            check(magic == b'MERIDIAN-RECOVERY-1' and meta['draft'] == [0, 0, len(text)],
                  'Unexpected recovery format or draft cell')
            return text.decode()

        def draft(expected, diagnostic='', preview=''):
            def settled():
                try:
                    labels, entries = json.loads(run(bench.AT_SPI_PYTHON, '-c', bench.WORKER,
                                                    Path(__file__).resolve(), 'read_radius'))
                except subprocess.CalledProcessError as exc:
                    if exc.returncode == os.EX_TEMPFAIL:
                        return False
                    raise
                stored = pending()
                composing = [s for s in labels if s and s.startswith('Composing  ')]
                print(f'Radius AX {entries!r}, recovery {stored!r}, composing {composing!r}')
                if preview:
                    check(stored == expected, f'Preedit changed recovered radius to {stored!r}')
                return (focused() and 'Revision 1' in labels and 'Unsaved' in labels
                        and entries == [[radius, expected, diagnostic]] and stored == expected
                        and (error in labels) == bool(diagnostic)
                        and composing == (['Composing  ' + preview] if preview else []))

            wait(settled, f'focused radius {expected!r}, preview {preview!r}, error {diagnostic!r}')

        def preedit_seen(text):
            return f'.preedit_string("{text}",' in trace.read_text(errors='replace')

        cell = ['Surface 1 · front · Stop · Radius mm', '50. Press Enter to edit']

        def radius_focus():
            _, focus = bench.accessibility_snapshot()
            if focus['entry'] == [[radius, '']]:
                return 'editing'
            if focus['cell'] == [cell]:
                return 'selected'

        double_click(*bench.RADIUS_CELL, 1280, 820)
        # A coalesced double click can select without opening the editor.
        # Start composition only after the entry itself reports focus.
        if wait(radius_focus, 'front radius selection') == 'selected':
            keys('-k', 'F2')
        wait(lambda: radius_focus() == 'editing' and input_ready(0), 'front radius editor')
        bench.choose_ime('keyboard-us')
        keys('-M', 'ctrl', '-k', 'a', '-m', 'ctrl', '-s', '150', '-d', '100', '51')
        keys('-M', 'ctrl', '-k', 'a', '-m', 'ctrl')
        grid.expect_copy('51')
        draft('51')
        for raw, preedit, key, expected in [('nihao', 'ni hao', 'Escape', '51'),
                                            ('guangxue', 'guang xue', '1', '光学')]:
            bench.choose_ime('pinyin')
            keys('-k', raw[0])
            wait(lambda: preedit_seen(raw[0]), 'initial radius preedit')
            keys(*(arg for ch in raw[1:] for arg in ('-k', ch, '-s', '130')))
            wait(lambda: preedit_seen(preedit), 'full radius preedit')
            time.sleep(1.35)  # More than two recovery debounce intervals.
            grid.capture('radius-' + raw, width, height)
            draft('51', preview=preedit)
            confirm_popup(grid.SHOTS / 'ime.log', preedit)
            keys('-k', key)
            bench.choose_ime('keyboard-us')
            draft(expected)
            if key == 'Escape':
                grid.expect_copy('51')  # No reselect after cancellation.

        keys('-k', 'Return')
        draft('光学', error)
        grid.capture('radius-invalid', width, height)
        # Selection changes themselves can add undo points in egui.
        keys('-M', 'ctrl', '-s', '80', '-k', 'z', '-m', 'ctrl')
        draft('51')
        keys('-k', 'Escape')
        wait(lambda: pending() is None, 'cancelled radius cleared recovery')
        grid.expect_copy('50')
        bench.verify_labels('Revision 1', absent=('Unsaved', radius, error),
                            cell=cell)
        boundary = trace.stat().st_size
        check_trace(trace.read_bytes()[:boundary].decode(errors='replace'), 'Radius')

        if move:
            other = 3 - scale
            run('swaymsg', 'output HEADLESS-1 pos 0 0')
            run('swaymsg', 'create_output')
            run('swaymsg', f'output HEADLESS-2 mode {1280*other}x{820*other} scale {other} pos 1280 0')
            check({o['name']: o['scale'] for o in sway('get_outputs')} ==
                  {'HEADLESS-1': scale, 'HEADLESS-2': other}, 'Wrong display configuration')
            wait(focused, 'focus after adding the second display')

        keys('-M', 'ctrl', '-M', 'alt', '-s', '80', '-k', 's', '-m', 'alt', '-m', 'ctrl')
        capture('path', 'Save project as', 'Project path')
        previous = text_commits()
        keys('-d', '100', 'lens')
        wait(lambda: input_ready(previous), 'input method update after entering lens')
        for raw, preedit, key, expected in [('nihao', 'ni hao', 'Escape', 'lens'),
                                            ('guangxue', 'guang xue', '1', 'lens光学')]:
            bench.choose_ime('pinyin')
            # Let the compositor acknowledge the first preedit and the
            # position of the text input rectangle before typing the rest.
            keys('-k', raw[0])
            capture(raw + '-first', 'Project path', 'Composing  ' + raw[0])
            keys(*(arg for ch in raw[1:] for arg in ('-k', ch, '-s', '130')))
            label = 'Composing  ' + preedit
            capture(raw, 'Project path', label)
            popup = confirm_popup(grid.SHOTS / 'ime.log', preedit)
            if move:
                change_output(raw, label, preedit, popup)
            keys('-k', key)
            capture('after-' + raw, 'Project path', absent=(label,))
            bench.choose_ime('keyboard-us')
            readback(expected)
        keys('-d', '100', '.json')
        saved = home / 'lens光学.json'
        readback(saved.name)
        check(not any(home.glob('lens*')), 'A candidate or edit wrote a project')
        keys('-k', 'Return')
        wait(saved.is_file, 'explicit Save As')
        check(json.loads(saved.read_bytes()) == original,
              'Saved project differs from the initial lens')
        capture('saved', saved.name, 'Revision 1', 'RMS 39.263 µm', editing=False)
        run('fcitx5-remote', '-e')
        check(ime.wait(timeout=5) == 0, 'Input method failed to exit')
        run('swaymsg', f'[pid={client.pid}]', 'kill')
        check(client.wait(timeout=5) == 0, 'Workbench failed to exit')

    check_trace(trace.read_bytes()[boundary:].decode(errors='replace'), 'Project path')
    check('zwp_input_method_v2#' in (grid.SHOTS / 'ime.log').read_text(errors='replace'),
          'Expected native input-method-v2')
    print('Native Wayland cancellation, selection, exact copy and saved singlet passed')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=HERE / 'target/debug/meridian-workbench')
    parser.add_argument('--scale', default='1', choices=('1', '2'))
    parser.add_argument('--move', action='store_true',
                        help='move between 1× and 2× displays while selecting candidates')
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    shots = tempfile.mkdtemp(prefix='meridian-wayland-')
    print(f'Private test logs and PNG files in {shots}', flush=True)
    with tempfile.TemporaryDirectory(prefix='meridian-profile-') as tmp:
        env = os.environ.copy()
        for name in ('DISPLAY', 'XAUTHORITY', 'WAYLAND_DISPLAY', 'WAYLAND_SOCKET', 'SWAYSOCK',
                     'DBUS_SYSTEM_BUS_ADDRESS', 'DBUS_SESSION_BUS_ADDRESS', 'AT_SPI_BUS_ADDRESS',
                     'XMODIFIERS', 'WAYLAND_DEBUG', 'FCITX_CONFIG_HOME', 'FCITX_DATA_HOME',
                     'FCITX_CACHE_HOME'):
            env.pop(name, None)
        env.update(HOME=tmp, XDG_RUNTIME_DIR=tmp, XDG_CONFIG_HOME=tmp+'/config',
                   XDG_CACHE_HOME=tmp+'/cache', XDG_DATA_HOME=tmp+'/data', XDG_STATE_HOME=tmp+'/state',
                   TMPDIR=tmp, GSETTINGS_BACKEND='memory', LIBGL_ALWAYS_SOFTWARE='1',
                   WLR_BACKENDS='headless', WLR_RENDERER='pixman', XDG_SESSION_TYPE='wayland',
                   GDK_BACKEND='wayland', LC_ALL='C.UTF-8')
        env['AT_SPI_PYTHON'] = env.get('AT_SPI_PYTHON') or sys.executable
        child = "import runpy,sys; runpy.run_path(sys.argv[1])['private'](*sys.argv[2:])"
        subprocess.run(['dbus-run-session', '--', sys.executable, '-u', '-c', child,
                        Path(__file__).resolve(), binary, shots, args.scale, 'move' if args.move else ''],
                       env=env, cwd=tmp, check=True)


if __name__ == '__main__':
    main()
