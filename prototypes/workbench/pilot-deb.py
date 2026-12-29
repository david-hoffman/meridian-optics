#!/usr/bin/python3
"""U32. Exercise an existing Linux build in a private dpkg root. Local use only."""

import argparse
from contextlib import contextmanager, suppress
from hashlib import sha256
from importlib.util import find_spec
import io
import json
from math import isclose
import os
from pathlib import Path
import runpy
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import time
from types import SimpleNamespace
from typing import NamedTuple


HERE = Path(__file__).resolve().parent
PACKAGE = 'meridian-workbench-pilot'
EXE = Path('usr/bin') / PACKAGE
CREDITS = Path('usr/share') / PACKAGE / 'THIRD-PARTY-NOTICES.txt'
DESKTOP = Path('usr/share/applications') / (PACKAGE + '.desktop')
DOC = Path('usr/share/doc') / PACKAGE
# Runtime-loaded desktop libraries supplement dpkg-shlibdeps' linked libraries.
DESKTOP_LIBS = ('libegl1 libgl1 libwayland-client0 libxkbcommon0 libxkbcommon-x11-0 '
                'libx11-6 libx11-xcb1 libxcb1 libxcursor1 libxi6 libxrandr2 '
                'libwayland-egl1 libdbus-1-3').split()


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def run(*cmd, cwd=None, env=None):
    return subprocess.run(cmd, cwd=cwd, env=env, check=True, stdout=subprocess.PIPE,
                          text=True, timeout=90).stdout.strip()


def digest(data):
    return sha256(data).hexdigest()


def notices():
    audit = runpy.run_path(str(HERE / 'notices.py'))
    data, _, _ = audit['notices']()
    check(digest(data) == audit['NOTICES_SHA256'], 'Review changed workbench notices')
    print('U17 distribution hold. Temporary packages only.', *audit['REVIEW'], sep='\n  ', flush=True)
    print('Notices SHA-256', digest(data), flush=True)
    return data


class Source(NamedTuple):
    binary: Path
    credits: bytes
    expected: tuple[str, str] | None = None


class Package(NamedTuple):
    archive: Path
    version: str
    name: str
    files: dict[Path, str]
    checksum: str

    def read(self):
        data = self.archive.read_bytes()
        check(digest(data) == self.checksum, 'Package changed after verification')
        return data


def parse(argv=None, *, clean=False, description=__doc__, with_menu=False):
    parser = argparse.ArgumentParser(description=description, allow_abbrev=False)
    for old in (False, True):
        group = parser.add_mutually_exclusive_group(required=clean)
        group.add_argument('--previous' if old else '--binary', type=Path, action='append',
                           help='trusted stock workbench with the audited dependencies')
        group.add_argument('--previous-prepared' if old else '--prepared', type=Path, action='append',
                           help='private root from prepare_linux.py with its own release build')
    if with_menu and not clean:
        parser.add_argument('--xfce-menu', action='store_true',
                            help='use the Xfce Applications menu on an isolated display')
    args = parser.parse_args(argv)
    menu = vars(args).pop('xfce_menu', False)
    for key, paths in vars(args).items():
        if paths:
            if len(paths) != 1:
                parser.error('Supply each build only once')
            setattr(args, key, paths[0])
    if args.prepared:
        if args.previous:
            parser.error('Use --previous-prepared with --prepared')
        inputs = args.previous_prepared or args.prepared, args.prepared, True
    else:
        if args.previous_prepared:
            parser.error('--previous-prepared requires --prepared')
        target = Path(os.environ.get('CARGO_TARGET_DIR', HERE / 'target'))
        binary = args.binary or target / 'release/meridian-workbench'
        inputs = args.previous or binary, binary, False
    return (inputs, menu) if with_menu else inputs


def require_release(binary):
    check(binary.is_file() and binary.resolve() == Path(os.path.abspath(binary)),
          'Expected the regular prepared release executable without links')


def prepared_source(root):
    # Host only. Neither the checkout nor the audit tools enter the container.
    import audit_linux

    binary = root / 'prototypes/workbench/target/release/meridian-workbench'
    require_release(binary)
    expected = digest(binary.read_bytes())
    credits = audit_linux.prepared_notices(root, binary)
    line, sep, body = credits.partition(b'\n')
    check(sep and line == b'Executable SHA-256  ' + expected.encode()
          and digest(body) == audit_linux.NOTICE_BODY_SHA256, 'Wrong prepared notices or executable')
    notice_hash = digest(credits)
    print('U17 distribution hold. Private prepared build only.', root,
          'Notices SHA-256', notice_hash, flush=True)
    return Source(binary, credits, (expected, notice_hash))


def sources(previous, candidate, prepared):
    if prepared:
        first = prepared_source(previous)
        return first, first if previous == candidate else prepared_source(candidate)
    # Stock still requires trusted inputs. A copied ELF cannot identify its source tree.
    for binary in (previous, candidate):
        for target in binary.resolve().parents:
            if target.parts[-3:] == ('prototypes', 'workbench', 'target'):
                shared = target.parents[1] / 'shared'
                for crate in ('winit', 'wayland-protocols-misc'):
                    marker = shared / crate / 'MERIDIAN-CHANGES.txt'
                    check(not marker.is_file(), 'Use --prepared for a private Linux build')
    credits = notices()
    return Source(previous, credits), Source(candidate, credits)


def verify_members(archive, expected):
    # Inspect actual package contents before either installation path can run.
    raw = subprocess.check_output(['dpkg-deb', '--fsys-tarfile', '-'], input=archive, timeout=90)
    found = {}
    with tarfile.open(fileobj=io.BytesIO(raw)) as tar:
        for member in tar:
            if member.isdir():
                continue
            path = Path(member.name)
            check(member.isfile() and path in expected and path not in found,
                  f'Unexpected package member {path}')
            found[path] = digest(tar.extractfile(member).read())
    check(found == expected, 'Packaged file missing or changed')


def build(tmp, source, revision, *, root_owner=False):
    binary, credits, expected = source
    if expected:
        require_release(binary)
    data = binary.read_bytes()
    license_data = (HERE.parents[1] / 'LICENSE').read_bytes()
    if expected:
        from prepare_linux import BUILD_FILES

        check((digest(data), digest(credits)) == expected, 'Prepared inputs changed after audit')
        check(digest(license_data) == BUILD_FILES['LICENSE'],
              'Host LICENSE differs from the audited project license')
    check(os.access(binary, os.X_OK) and data[:6] == b'\x7fELF\x02\x01'
          and data[18:20] == b'\x3e\x00', f'Expected an executable x86-64 ELF at {binary}')
    version = f'0~pilot{revision}'
    name = f'Meridian Optics (local pilot {revision})'
    entry = f"""[Desktop Entry]
Type=Application
Name={name}
Comment=Edit a singlet and inspect its focus
Exec={PACKAGE}
TryExec={PACKAGE}
Terminal=false
Categories=Science;Physics;
"""
    # Minimal Debian images can omit /usr/share/doc except for copyright.
    files = {EXE: data, DESKTOP: entry.encode(),
             CREDITS: credits,
             DOC / 'copyright': license_data}
    work = tmp / version
    image = work / 'debian' / PACKAGE
    control = image / 'DEBIAN/control'
    control.parent.mkdir(parents=True)
    for path, content in files.items():
        (image / path).parent.mkdir(parents=True, exist_ok=True)
        (image / path).write_bytes(content)
        (image / path).chmod(0o755 if path == EXE else 0o644)
    run('desktop-file-validate', image / DESKTOP)
    (work / 'debian/control').write_text(f'Source: {PACKAGE}\n')
    deps = run('dpkg-shlibdeps', '-O', Path('debian') / PACKAGE / EXE, cwd=work)
    check(deps.startswith('shlibs:Depends=') and '\n' not in deps, 'Unexpected shared libraries')
    linked = deps.removeprefix('shlibs:Depends=')
    control.write_text(f"""Package: {PACKAGE}
Version: {version}
Architecture: amd64
Maintainer: Meridian local pilot <pilot@example.invalid>
Section: science
Priority: optional
Depends: {linked}, {', '.join(DESKTOP_LIBS)}
Recommends: xdg-desktop-portal | zenity
Description: Meridian local installation test, distribution review pending
""")
    control.chmod(0o644)
    for path in (image, *image.rglob('*')):
        if path.is_dir():
            path.chmod(0o755)

    # Only the clean container test installs root-owned files. The private
    # dpkg prefix must retain the unprivileged caller's UID and GID.
    owner = ['--root-owner-group'] if root_owner else []
    deb = work / f'{PACKAGE}.deb'
    env = dict(os.environ, SOURCE_DATE_EPOCH='946684800')
    run('dpkg-deb', *owner, '-Znone', '--build', image, deb, env=env)
    first = digest(deb.read_bytes())
    deb.unlink()
    run('dpkg-deb', *owner, '-Znone', '--build', image, deb, env=env)
    archive = deb.read_bytes()
    check(digest(archive) == first, 'Package rebuild differed')
    hashes = {path: digest(raw) for path, raw in files.items()}
    verify_members(archive, hashes)
    print(version, linked, 'ELF', digest(data), 'repeated .deb', first, flush=True)
    return Package(deb, version, name, hashes, first)


def run_session(command, cwd, env, timeout=60):
    # xvfb-run is a shell wrapper. Killing only that PID can orphan the
    # display, clipboard owner and user bus. Retain the group leader until
    # the private session has received both signals to avoid PID reuse.
    child = subprocess.Popen(command, cwd=cwd, env=env, start_new_session=True)
    try:
        status = child.wait(timeout=timeout)
    except BaseException:
        if child.returncode is None:
            with suppress(ProcessLookupError):
                os.killpg(child.pid, signal.SIGTERM)
                time.sleep(0.5)
                os.killpg(child.pid, signal.SIGKILL)
            child.wait()
        raise
    if status:
        raise subprocess.CalledProcessError(status, command)


def stop_application(pid):
    if os.waitpid(pid, os.WNOHANG)[0]:
        return
    os.kill(pid, signal.SIGTERM)
    deadline = time.monotonic() + 3
    while not os.waitpid(pid, os.WNOHANG)[0]:
        if time.monotonic() >= deadline:
            os.kill(pid, signal.SIGKILL)
            os.waitpid(pid, 0)
            raise RuntimeError('The private workbench did not exit after SIGTERM')
        time.sleep(0.05)


def registration(root, phase, name):
    """Runs only in the child on its private X server and D-Bus session."""
    from gi.repository import Gio

    root = Path(root)
    app = next((app for app in Gio.AppInfo.get_all() if app.get_id() == DESKTOP.name), None)
    if phase == 'removed':
        check(app is None, 'GIO still discovers the removed launcher')
        return
    check(app and app.should_show() and app.get_name() == name
          and Path(app.get_filename()) == root / DESKTOP, 'Incorrect desktop registration')
    return app


@contextmanager
def registered_child(root, phase, name):
    from gi.repository import GLib

    app = registration(root, phase, name)
    if app is None:
        yield None
        return
    flags = GLib.SpawnFlags.SEARCH_PATH | GLib.SpawnFlags.DO_NOT_REAP_CHILD
    children = []
    app.launch_uris_as_manager([], None, flags, None, None,
                               lambda _, pid, data: children.append(pid), None)
    pid, = children
    try:
        yield pid
    finally:
        stop_application(pid)


def desktop(root, phase, name, *, after_save=None):
    with registered_child(root, phase, name) as pid:
        if pid is None:
            return
        window = keyboard_trial(root, phase, pid, 'GIO')
        if after_save is not None:
            after_save(window)


def verified_window(root, pid, launcher, smoke):
    # GIO may initially return a launcher which execs the desktop program.
    # Wait for this child's own window before checking the process image.
    window = smoke['Window'](SimpleNamespace(pid=pid), None)
    proc = Path('/proc') / str(pid)
    check((proc / 'exe').samefile(Path(root) / EXE) and proc.stat().st_uid == os.getuid() != 0,
          f'{launcher} launched a different executable or user')
    return window


def keyboard_trial(root, phase, pid, launcher):
    smoke = runpy.run_path(str(HERE / 'smoke-x11.py'))
    window = verified_window(root, pid, launcher, smoke)
    if phase == 'fresh':
        window.key('ctrl+shift+f')
    else:
        # Round-trip the older project's file in the upgrade and the newer
        # file after rollback. Untouched sample data has a different gap.
        prior = 'fresh' if phase == 'upgrade' else 'upgrade'
        window.path('ctrl+alt+o', Path.cwd() / f'{prior} focus.json')
    saved = Path.cwd() / f'{phase} focus.json'
    window.path('ctrl+alt+s', saved)
    deadline = time.monotonic() + 5
    while not saved.exists() and time.monotonic() < deadline:
        time.sleep(0.05)
    model = json.loads(saved.read_bytes())
    if phase != 'fresh':
        check(model == json.loads(Path(f'{prior} focus.json').read_bytes()), 'Project changed')
    gap = model['surfaces'][1]['gap']
    check(isclose(gap, smoke['BEST'], abs_tol=1e-6, rel_tol=0), 'Unexpected best focus')
    expected = json.loads((HERE.parents[1] / 'examples/singlet.json').read_bytes())
    expected['surfaces'][1]['gap'] = gap
    check(model == expected, 'Saved prescription differs from the singlet beyond detector gap')
    print(phase, launcher, 'launch and keyboard save, detector gap', gap, 'mm',
          digest(saved.read_bytes()), flush=True)
    return window


def interrupted_install(dpkg, query, root, package):
    """Stop a disposable installer between dpkg's unpack and configure phases."""
    # Let dpkg finish writing its private database. Exit the supervising
    # process abruptly, then recover solely from the files and dpkg state.
    child = """import os, subprocess, sys
subprocess.run(sys.argv[1:], check=True)
os._exit(86)
"""
    result = subprocess.run([sys.executable, '-I', '-c', child, *dpkg,
                             '--unpack', package.archive], timeout=90)
    check(result.returncode == 86, 'Installer missed the unpack checkpoint')
    status = run(*query, '-W', '-f=${Status} ${Version}', PACKAGE)
    check(status == 'install ok unpacked ' + package.version, 'Wrong interrupted version')
    for path, expected in package.files.items():
        payload = root / path
        check(not payload.is_symlink() and digest(payload.read_bytes()) == expected,
              f'Interrupted install changed {path}')
    package.read()
    run(*dpkg, '--configure', PACKAGE)
    print('R03 recovered unpacked package', package.version, flush=True)


def exercise(tmp, previous, candidate, *, menu=False):
    root = tmp / 'Installed optics'
    db = root / 'var/lib/dpkg'
    (db / 'info').mkdir(parents=True)
    # Mirror the installed versions of the required host libraries in a
    # private status database. Package scripts and triggers stay outside it.
    fmt = ('Package: ${Package}\nStatus: ${Status}\nVersion: ${Version}\nArchitecture: ${Architecture}\n'
           'Multi-Arch: ${Multi-Arch}\nMaintainer: ${Maintainer}\nDescription: ${binary:Synopsis}\n\n')
    libs = ['libc6', 'libgcc-s1', *DESKTOP_LIBS]
    records = run('dpkg-query', '-W', '-f=' + fmt, *(p + ':amd64' for p in libs))
    (db / 'status').write_text(records + '\n')
    for package in libs:
        (db / 'info' / (package + ':amd64.list')).touch()
    dpkg = ('dpkg', '--root=' + str(root), '--admindir=' + str(db),
            '--log=' + str(tmp / 'dpkg.log'), '--force-not-root', '--no-triggers')
    query = ('dpkg-query', '--admindir=' + str(db))
    other = root / 'usr/share/applications/unrelated.txt'
    other.parent.mkdir(parents=True)
    other.write_text('unrelated')
    projects = tmp / 'User files'
    projects.mkdir()
    env = dict(os.environ, PATH=f"{root / 'usr/bin'}:{os.environ['PATH']}",
               XDG_DATA_DIRS=f"{root / 'usr/share'}:/usr/share", XDG_SESSION_TYPE='x11',
               GSETTINGS_BACKEND='memory', LIBGL_ALWAYS_SOFTWARE='1', WINIT_X11_SCALE_FACTOR='1')

    def launch(phase, name):
        command = 'import runpy,sys; runpy.run_path(sys.argv[1])["desktop"](*sys.argv[2:])'
        # Debian's xvfb-run splits a whitespace-containing authority path.
        # Keep the display and socket names short regardless of the outer TMPDIR.
        with tempfile.TemporaryDirectory(prefix='meridian-x11-', dir='/tmp') as session:
            isolated = dict(env, TMPDIR=session, XDG_RUNTIME_DIR=session)
            if menu:
                isolated.update(HOME=session, XDG_CURRENT_DESKTOP='XFCE', XDG_MENU_PREFIX='xfce-',
                                LANG='C.UTF-8', LC_ALL='C.UTF-8')
                isolated.pop('SESSION_MANAGER', None)
                target = [sys.executable, '-B', HERE / 'xfce_menu.py', root, phase, name]
            else:
                target = [sys.executable, '-c', command, Path(__file__).resolve(), root, phase, name]
            run_session(['xvfb-run', '-a', '-s', '-screen 0 1560x980x24 -nolisten tcp',
                         'dbus-run-session', '--', *target], projects, isolated)

    saved = {}
    for phase, package in (
            ('fresh', previous), ('upgrade', candidate), ('rollback', previous)):
        version, name, files = package.version, package.name, package.files
        package.read()
        if phase == 'fresh':
            run(*dpkg, '--install', package.archive)
        else:
            interrupted_install(dpkg, query, root, package)
            for prior, content in saved.items():
                check((projects / f'{prior} focus.json').read_bytes() == content,
                      'Interrupted install changed a user project')
        status = run(*query, '-W', '-f=${Status} ${Version}', PACKAGE)
        check(status == 'install ok installed ' + version, 'Unexpected installed version')
        paths = [root / p.lstrip('/') for p in run(*query, '-L', PACKAGE).splitlines()]
        check({p.relative_to(root) for p in paths if not p.is_dir()} == set(files),
              'Unexpected package inventory')
        for path, expected in files.items():
            p = root / path
            check(not p.is_symlink() and digest(p.read_bytes()) == expected, f'Changed {path}')
        launch(phase, name)
        saved[phase] = (projects / f'{phase} focus.json').read_bytes()
    run(*dpkg, '--purge', PACKAGE)
    check(not any((root / p).exists() for p in files), 'Package files remain')
    check(PACKAGE not in run(*query, '-W', '-f=${Package}\n').splitlines(), 'Package still listed')
    launch('removed', '')
    check(other.read_text() == 'unrelated', 'Unrelated file changed')
    for phase, content in saved.items():
        check((projects / f'{phase} focus.json').read_bytes() == content, 'Saved project changed')
    print('Removed, launcher absent, three saved projects and unrelated file preserved')


def main():
    args, menu = parse(with_menu=True)
    check(os.getuid() != 0 and os.geteuid() == os.getuid(), 'Run as an ordinary user')
    required = ('dpkg', 'dpkg-deb', 'dpkg-query', 'dpkg-shlibdeps', 'desktop-file-validate',
                'Xvfb', 'xvfb-run', 'xauth', 'xdotool', 'xclip', 'dbus-run-session')
    if menu:
        required += ('xfwm4', 'xfce4-panel', 'xfce4-popup-applicationsmenu', 'gdbus')
    missing = [tool for tool in required if not shutil.which(tool)]
    check(not missing, 'Missing pilot tools: ' + ', '.join(missing))
    check(find_spec('gi'), 'Use /usr/bin/python3 with python3-gi for GIO')
    check(run('dpkg', '--print-architecture') == 'amd64', 'This pilot targets Debian amd64')
    old, new = sources(*args)

    def interrupted(signum, _frame):
        raise SystemExit(128 + signum)

    signal.signal(signal.SIGTERM, interrupted)
    with tempfile.TemporaryDirectory(prefix='meridian-pilot-') as directory:
        tmp = Path(directory)
        for key in list(os.environ):
            if key.startswith(('DPKG_', 'XDG_', 'DBUS_SESSION_', 'DBUS_STARTER_')) or key in {
                    'DISPLAY', 'WAYLAND_DISPLAY', 'WAYLAND_SOCKET', 'XAUTHORITY',
                    'MESA_SHADER_CACHE_DIR', 'MESA_GLSL_CACHE_DIR', 'AT_SPI_BUS_ADDRESS'}:
                del os.environ[key]
        for key in ('HOME', 'TMPDIR'):
            (tmp / key).mkdir(mode=0o700)
            os.environ[key] = str(tmp / key)
        previous = build(tmp, old, 1)
        candidate = build(tmp, new, 2)
        exercise(tmp, previous, candidate, menu=menu)


if __name__ == '__main__':
    main()
