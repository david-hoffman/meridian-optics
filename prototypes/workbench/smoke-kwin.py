#!/usr/bin/env python3
"""U145. Compare stock and audited U65 releases in two private nested KWin sessions."""

import argparse
from contextlib import ExitStack, suppress
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
bench = SimpleNamespace(**runpy.run_path(str(HERE / 'smoke-x11.py')))
check, command, wait_for = bench.check, bench.command, bench.wait_for
BLUR = 'org_kde_kwin_blur_manager'
LEGACY = 'org_kde_kwin_server_decoration_manager'
STANDARD = 'zxdg_decoration_manager_v1'


def check_registry(text, reduced):
    # Match the complete interface name. KWin also advertises a palette manager.
    registry = r'wl_registry#(\d+)\.'
    offers = set(re.findall(registry + r'global\((\d+), "([^"]+)"', text))
    bound = {}
    for reg, number, name, obj in re.findall(
            registry + r'bind\((\d+), "([^"]+)", \d+, new id \S+#(\d+)\)', text):
        if name in (LEGACY, STANDARD, BLUR):
            check((reg, number, name) in offers, f'Unannounced {name} binding')
            bound[name] = obj
    names = {name for _, _, name in offers}
    check(LEGACY in names and LEGACY not in bound, 'Expected unused KDE decoration manager')
    check(STANDARD in bound, 'Missing xdg-decoration manager')
    decor = re.search(STANDARD + '#' + bound[STANDARD] + r'\.get_toplevel_decoration\(new id '
                      r'(zxdg_toplevel_decoration_v1#\d+), xdg_toplevel#\d+\)', text)
    check(decor and f'{decor[1]}.configure(2)' in text[decor.end():],
          'No server-side decoration via xdg-decoration')
    offered = BLUR in names
    check((BLUR in bound) == (offered and not reduced), 'Unexpected KWin blur binding')
    return offered, BLUR in bound


def resized(text, width, height, start=0):
    """Require a new software buffer on the original toplevel after the resize."""
    surface = re.search(r'\.get_xdg_surface\(new id (xdg_surface#\d+), (wl_surface#\d+)\)', text)
    if not surface:
        return False
    xdg, wl = surface.groups()
    top = re.search(xdg + r'\.get_toplevel\(new id (xdg_toplevel#\d+)\)', text)
    if not top:
        return False
    _, sep, tail = text[start:].partition(f'{top[1]}.configure({width}, {height},')
    if not sep:
        return False
    for match in re.finditer(r'wl_shm_pool#\d+\.create_buffer\(new id (wl_buffer#\d+), '
                             rf'0, {width}, {height}, ', tail):
        _, attached, rest = tail[match.end():].partition(f'{wl}.attach({match[1]}, 0, 0)')
        if attached and f'{wl}.commit()' in rest.partition(f'{wl}.attach(')[0]:
            return True
    return False


def exercise(window, folder, log):
    # 1460 × 940 output, 1280 × 820 centered client with Breeze decorations.
    key, wait = bench.Window.key, bench.await_label

    def capture(name):
        time.sleep(0.4)
        path = folder / (name + '.png')
        command('import', '-window', window, '-depth', '8', 'PNG24:' + str(path))
        print('Captured', name, flush=True)

    def click(x, y, count=1):
        command('xdotool', 'mousemove', '--window', window, str(x), str(y))
        time.sleep(0.15)
        command('xdotool', 'click', '--repeat', str(count), '--delay', '125', '1')
        time.sleep(0.25)
        command('xdotool', 'mousemove', '--window', window, '1430', '925')

    def path(shortcut, title):
        key(shortcut)
        wait(title)
        key('ctrl+a')
        command('xdotool', 'type', '--delay', '95', 'focused.json')
        time.sleep(0.2)
        key('Return')

    try:
        wait('RMS 39.263 µm')
        bench.verify_labels('2048 / 2048 rays', 'Min RMS 13.108 µm at 48.625408 mm')
        capture('initial')
        click(516, 467)  # Best RMS
        wait('RMS 13.108 µm')
        bench.verify_labels('Revision 2', 'Unsaved')
        capture('focused')
        for name, y, width, height in [('maximized', 58, 1460, 904), ('restored', 14, 1280, 820)]:
            start = len(log.read_text())
            click(730, y, 2)  # Double-click KWin's title bar.
            wait_for(lambda: resized(log.read_text(), width, height, start),
                     f'No new {width} × {height} frame')
            bench.verify_labels('RMS 13.108 µm', '2048 / 2048 rays')
            capture(name)
        key('ctrl+z')
        wait('RMS 39.263 µm')
        key('ctrl+shift+f')
        wait('RMS 13.108 µm')
        path('ctrl+alt+s', 'Save project as')
        wait('Saved')
        saved = Path('focused.json')
        raw = saved.read_bytes()
        expected = json.loads((HERE.parents[1] / 'examples/singlet.json').read_bytes())
        gap = json.loads(raw)['surfaces'][-1]['gap']
        check(abs(gap - 48.625407767) < 1e-9, 'Wrong minimum for the 128 × 16 pupil')
        expected['surfaces'][-1]['gap'] = gap
        check(json.loads(raw) == expected, 'Focus changed more than the detector gap')
        print('Saved gap (mm)', gap, flush=True)
        key('ctrl+n')
        wait('RMS 3535.534 µm')
        path('ctrl+alt+o', 'Open project')
        wait('RMS 13.108 µm')
        bench.verify_labels('Saved', '2048 / 2048 rays', saved.name, 'Revision 1')
        capture('reopened')
        check(raw == saved.read_bytes(), 'Open modified the saved file')
        (folder / saved.name).write_bytes(raw)
    except Exception:
        with suppress(Exception):
            capture('failure')
        raise


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=4)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def private(binary, directory):
    # Only called inside dbus-run-session and xvfb-run, never the user's display.
    home, folder = Path.cwd(), Path(directory)
    check(str(home) == os.environ['HOME'] == os.environ['XDG_RUNTIME_DIR']
          and not os.environ.get('WAYLAND_DISPLAY'), 'Expected a disposable profile')
    command('gdbus', 'call', '--session', '--dest', 'org.a11y.Bus', '--object-path',
            '/org/a11y/bus', '--method', 'org.freedesktop.DBus.Properties.Set',
            'org.a11y.Status', 'IsEnabled', '<true>')
    with ExitStack() as stack:
        def launch(args, log, env):
            stream = stack.enter_context(log.open('w'))
            p = subprocess.Popen(args, stdout=stream, stderr=stream, env=env)
            stack.callback(stop, p)
            return p

        socket = 'wayland-meridian'
        server = launch(['kwin_wayland', '--socket', socket, '--width', '1460', '--height', '940',
                         '--no-kactivities', '--no-global-shortcuts', '--no-lockscreen',
                         '--x11-display', os.environ['DISPLAY']], folder / 'kwin.log', os.environ)
        wait_for((home / socket).is_socket, 'No KWin socket')
        match = wait_for(lambda: re.search(r'(0x[0-9a-f]+) "KDE Wayland Compositor.*1460x940',
                                           command('xwininfo', '-root', '-tree')),
                         'No nested KWin window')
        command('gdbus', 'wait', '--session', '--timeout', '6', 'org.kde.KWin')
        support = command('gdbus', 'call', '--session', '--dest', 'org.kde.KWin',
                          '--object-path', '/KWin', '--method', 'org.kde.KWin.supportInformation')
        (folder / 'compositor.log').write_text(support)
        command('xdotool', 'windowfocus', '--sync', match[1], 'mousemove', '700', '500')
        env = dict(os.environ, WAYLAND_DISPLAY=socket, WAYLAND_DEBUG='client')
        del env['DISPLAY']
        log = folder / 'wayland.log'
        app = launch([binary], log, env)
        exercise(match[1], folder, log)
        check(server.poll() is None and app.poll() is None, 'Unexpected process exit')


def run(binary, folder):
    folder.mkdir()
    with tempfile.TemporaryDirectory(prefix='meridian-kwin-') as tmp:
        env = os.environ.copy()
        for name in ('DISPLAY', 'XAUTHORITY', 'WAYLAND_DISPLAY', 'WAYLAND_SOCKET', 'SWAYSOCK',
                     'DBUS_SESSION_BUS_ADDRESS', 'AT_SPI_BUS_ADDRESS', 'WAYLAND_DEBUG', 'XMODIFIERS'):
            env.pop(name, None)
        env.update(HOME=tmp, TMPDIR=tmp, XDG_RUNTIME_DIR=tmp, XDG_SESSION_TYPE='wayland',
                   XDG_CONFIG_HOME=tmp+'/config', XDG_CACHE_HOME=tmp+'/cache',
                   XDG_DATA_HOME=tmp+'/data', XDG_STATE_HOME=tmp+'/state',
                   GSETTINGS_BACKEND='memory', LIBGL_ALWAYS_SOFTWARE='1', LC_ALL='C.UTF-8')
        env['AT_SPI_PYTHON'] = env.get('AT_SPI_PYTHON') or '/usr/bin/python3'
        subprocess.run(['dbus-run-session', '--', 'xvfb-run', '-a', '--server-args',
                        '-screen 0 1600x1000x24 -nolisten tcp', sys.executable, '-Bu', '-c',
                        bench.WORKER, Path(__file__).resolve(), 'private', binary, folder],
                       env=env, cwd=tmp, check=True)


def spot(folder, name):
    # Exclude labels and the mouse. Keep the detector marks and RMS circle.
    file = folder / (name + '.png')
    mean, digest = command('identify', '-format', '%[fx:mean] %#', f'{file}[410x260+645+561]').split()
    check(0.05 < float(mean) < 0.45, f'Missing detector plot in {file}')
    return digest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('prepared', type=Path, help='source root prepared by prepare_linux.py')
    args = parser.parse_args()
    reduced = args.prepared / 'prototypes/workbench/target/release/meridian-workbench'
    revision = command('git', '-C', HERE, 'rev-parse', 'HEAD')
    subprocess.run([sys.executable, '-B', HERE / 'audit_linux.py', args.prepared, reduced,
                    '--source-commit', revision], check=True)
    # Use the same application inputs as the audited private tree. Force a
    # locked, offline stock build so a previous executable cannot stand in.
    import prepare_linux as prep
    inputs = (*prep.APPLICATION_FILES, *prep.APPLICATION_TREES, prep.ATSPI,
              prep.APP / 'Cargo.toml', prep.APP / 'Cargo.lock')
    check(not command('git', '-C', prep.ROOT, 'status', '--porcelain', '--', *inputs),
          'Commit application inputs before comparing the builds')
    subprocess.run(['cargo', 'build', '--release', '--locked', '--offline',
                    '--target-dir', HERE / 'target'], cwd=HERE, check=True)
    stock = HERE / 'target/release/meridian-workbench'
    check(BLUR.encode() in stock.read_bytes(), 'Missing stock blur client')
    root = Path(tempfile.mkdtemp(prefix='meridian-kwin-evidence-'))
    print('Private test logs and PNG files in', root, flush=True)
    evidence = []
    for binary, label in [(stock, 'stock'), (reduced.resolve(strict=True), 'reduced')]:
        folder = root / label
        print(label, sha256(binary.read_bytes()).hexdigest(), flush=True)
        run(binary, folder)
        offered, bound = check_registry((folder / 'wayland.log').read_text(), label == 'reduced')
        print(label, 'blur offered', offered, 'bound', bound)
        initial, focused = (spot(folder, name) for name in ('initial', 'focused'))
        check(initial != focused, 'No visible change on focus')
        check(focused == spot(folder, 'restored') == spot(folder, 'reopened'), 'Spot changed')
        maximized = spot(folder, 'maximized')
        check(focused != maximized, 'Maximize did not redraw the detector')
        evidence.append((offered, initial, focused, maximized, (folder / 'focused.json').read_bytes()))
    check(evidence[0] == evidence[1], 'Different blur offers, detector plots or saved prescriptions')
    print('Both KWin clients passed. Physical desktop and redistribution review remain open.')


if __name__ == '__main__':
    main()
