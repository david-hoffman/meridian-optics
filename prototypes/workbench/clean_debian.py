"""U60. Opt-in local Debian 13 package test for two trusted Linux builds.

Add --build-singlet for the U99 installed editor trial on the upgraded build.
Use --study-rollback to add I19 replay and U03 Save destination checks on both builds.
Use --pair-rollback for I21 multi-field export and replay on both builds.
Use --recovery-rollback for U125 installed recovery in both directions.
Use --wayland-rollback for U146 to U148 on Sway without XWayland.
"""

import argparse
from copy import deepcopy
import io
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import tarfile
import tempfile


HERE = Path(__file__).resolve().parent
PILOT = runpy.run_path(str(HERE / 'pilot-deb.py'))
check, run = PILOT['check'], PILOT['run']
BASE = 'debian:13-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0'
HARNESS = 'xvfb xauth dbus-daemon xdotool xclip python3-gi'
ACCESSIBILITY = 'at-spi2-core gir1.2-atspi-2.0 libglib2.0-bin'
WAYLAND = 'dbus-daemon python3-gi sway wtype grim wl-clipboard'
CACHE = '-o Dir::Cache::archives=/var/cache/meridian --no-install-recommends'


def dockerfile(mode='focus'):
    # Empty build context. The connected stage sees only public prerequisites.
    tools = WAYLAND if mode == 'wayland' else HARNESS
    if mode != 'focus':
        tools += ' ' + ACCESSIBILITY
    return f"""FROM {BASE}
RUN mkdir -p /var/cache/meridian/partial && \\
    apt-get -o Acquire::Retries=1 -o APT::Update::Error-Mode=any update && \\
    apt-get {CACHE} -y --download-only install {' '.join(PILOT['DESKTOP_LIBS'])} {tools} && \\
    useradd -m tester && touch /etc/meridian-u60
""".encode()


# The host has no installation subcommand. Only pass this literal to Docker.
# Debian 13 apt rejects a local .deb with --no-download. The separate network
# namespace enforces isolation while apt installs exclusively from local files.
INSTALL = r"""
test -f /.dockerenv && test -f /etc/meridian-u60 && test "$(id -u)" = 0 &&
    test "$(ls /sys/class/net)" = lo && grep -Eq '^NoNewPrivs:[[:space:]]+1$' /proc/self/status ||
    { echo "Expected an isolated private Debian pilot" >&2; exit 1; }
export DEBIAN_FRONTEND=noninteractive
umask 022
mkdir /pilot
cd /pilot
tar --no-same-owner -xf -
offline() { apt-get """ + CACHE + r""" -o Acquire::Retries=0 -y "$@"; }
for name in cargo rustc cc gcc clang make python3 Xvfb; do
    if command -v "$name"; then exit 1; fi
done
# Match the exact host-verified archives before each installation.
verify() { printf '%s  %s\n' "$1" "$2" | sha256sum -c -; }
verify "$1" /pilot/previous.deb
offline install /pilot/previous.deb
# Check library availability before the display or D-Bus tools can mask gaps.
ldconfig -p > cache
for lib in libEGL.so.1 libGL.so.1 libX11.so.6 libX11-xcb.so.1 libXcursor.so.1 libXi.so.6 \
    libXrender.so.1 libXrandr.so.2 libxcb.so.1 libxkbcommon.so.0 libxkbcommon-x11.so.0 \
    libwayland-client.so.0 libwayland-egl.so.1 libdbus-1.so.3; do
    grep -Fq "$lib " cache || { echo "Missing runtime $lib" >&2; exit 1; }
done
dpkg-query -W libgl1-mesa-dri libegl1 libgl1 meridian-workbench-pilot
mode=${3:-focus}
deadline=90
case "$mode" in study|pair|recovery|wayland) deadline=140 ;; esac
if test "$mode" = wayland; then
    offline install """ + WAYLAND + ' ' + ACCESSIBILITY + r"""
    for X in Xvfb Xwayland Xorg; do
        if command -v "$X"; then exit 1; fi
    done
elif test "$mode" != focus; then
    offline install """ + HARNESS + ' ' + ACCESSIBILITY + r"""
else
    offline install """ + HARNESS + r"""
fi
for name in cargo rustc cc gcc clang make; do
    if command -v "$name"; then exit 1; fi
done
projects='/home/tester/User files'
install -d -m 700 -o tester -g tester "$projects" /home/tester/runtime
cd "$projects"
printf 'preserve\n' > unrelated
chown tester:tester unrelated
sha256sum unrelated > /pilot/saved
remember() {
    test ! -L "$1" && test -f "$1" && test "$(stat -c %U "$1")" = tester || exit 1
    sha256sum "$1" >> /pilot/saved
}
exercise() {
    stage=$1
    if test "$mode" = wayland; then
        session=wayland
        set --
    else
        session=x11
        set -- xvfb-run -a -s '-screen 0 1560x980x24 -nolisten tcp -r'
    fi
    runuser -u tester -- env -i HOME=/home/tester PATH=/usr/bin:/bin LANG=C.UTF-8 \
        GSETTINGS_BACKEND=memory XDG_SESSION_TYPE="$session" LIBGL_ALWAYS_SOFTWARE=1 \
        WINIT_X11_SCALE_FACTOR=1 LP_NUM_THREADS=2 XDG_RUNTIME_DIR=/home/tester/runtime \
        timeout "$deadline" "$@" dbus-run-session -- python3 -I -B -c \
        'import runpy,sys; runpy.run_path("/pilot/prototypes/workbench/clean_debian.py")["phase"](*sys.argv[1:])' "$stage" "$mode"
    sha256sum -c /pilot/saved
    if test "$stage" != removed; then
        remember "$stage focus.json"
        if test "$mode" = wayland; then
            remember "$stage long.json"
            if test "$stage" = fresh; then remember 'public long.json'; fi
            if test "$stage" = upgrade; then remember '2x lens.json'; fi
        fi
    fi
    if test "$mode" = study && { test "$stage" = upgrade || test "$stage" = rollback; }; then
        remember "$stage editable.json"
        for backup in "$stage editable.json".meridian-backup-*.json; do
            remember "$backup"
        done
    fi
    if test "$mode" = recovery; then
        case "$stage" in
            fresh|upgrade)
                for draft in "$stage data"/meridian-optics/recovery-v1/meridian-*.draft; do
                    remember "$draft"
                done ;;
        esac
        case "$stage" in
            upgrade) remember 'fresh recovered.json' ;;
            rollback) remember 'upgrade recovered.json' ;;
        esac
    fi
    if test "$stage" = upgrade; then
        if test "$mode" = singlet || test "$mode" = study; then
            remember 'installed singlet.json'
        fi
        if test "$mode" = study || test "$mode" = pair; then
            remember Portable/study.json
            remember Portable/metrics.csv
            for role in current reference; do
                if test "$role" = reference && test "$mode" != pair; then continue; fi
                remember "Portable/$role/prescription.json"
                remember "Portable/$role/summary.json"
                remember "Portable/$role/rays.csv"
            done
        fi
    fi
}
exercise fresh
verify "$2" /pilot/candidate.deb
offline install /pilot/candidate.deb
exercise upgrade
verify "$1" /pilot/previous.deb
offline --allow-downgrades install /pilot/previous.deb
exercise rollback
offline purge meridian-workbench-pilot
exercise removed
cat /pilot/saved
"""


def tab_to(window, snapshot, role, name, *, reverse=False):
    """Use ordinary keyboard traversal. Accessibility only observes focus."""
    for moves in range(33):
        _, focused = snapshot()
        targets = [(kind, label) for kind, entries in focused.items() for label, _ in entries]
        check(len(targets) <= 1, f'Ambiguous focus before {name}: {targets}')
        if targets == [(role, name)]:
            print('Keyboard focus', role, name, flush=True)
            return
        if moves < 32:
            window.key('shift+Tab' if reverse else 'Tab')
    raise RuntimeError(f'Could not reach {role} {name} by keyboard')


def check_singlet(raw, *, corrected=False, moved=False):
    """Compare the whole project, including the starter metadata, stop and following media."""
    examples = HERE.parents[1] / 'examples'
    blank = json.loads((examples / 'blank.json').read_bytes())
    expected = json.loads((examples / 'singlet.json').read_bytes())
    expected.update(name=blank['name'], source=blank['source'], stop='s1')
    for row, identifier in zip(expected['surfaces'], ('s1', 's2')):
        row['id'] = identifier
    if corrected or moved:
        expected['surfaces'][1]['shape']['radius'] = -51
    if moved:
        expected['surfaces'].reverse()
    check(json.loads(raw) == expected, 'Installed construction differs from the singlet')


def installed_singlet(window, *, capture=None):
    """Build a singlet entirely by keyboard in the installed or source build."""
    smoke = runpy.run_path(str(HERE / 'smoke-x11.py'))
    check(smoke['AT_SPI_PYTHON'] == '/usr/bin/python3', 'Missing installed accessibility check')
    wait = smoke['await_label']
    labels = smoke['verify_labels']
    snapshot = smoke['accessibility_snapshot']
    gap = 'Surface 2 · s2 · Gap mm'
    rays = '2048 / 2048 rays'
    original, focused = 'RMS 39.263 µm', 'RMS 13.108 µm'
    path = Path.cwd() / 'installed singlet.json'
    check(not os.path.lexists(path), 'Expected a new singlet destination')
    window.key('ctrl+n')
    wait('Afocal')
    labels('Afocal', 'RMS 3535.534 µm', rays)
    tab_to(window, snapshot, 'button', '+ Insert')
    window.key('space')
    labels(cell=('Surface 2 · s2 · Radius mm', 'Plane. Press Enter to edit'))
    window.key('Home')
    labels(cell=('Surface 1 · s1 · Stop · Radius mm', 'Plane. Press Enter to edit'))
    window.expect('Plane')
    window.paste('50\t5\t1.5\t10\n-50\t49.152542372881356\tAir\t10')
    window.key('Return')
    wait(original)
    labels(original, rays, 'Revision 3')
    window.key('ctrl+z')
    wait('Afocal')
    labels('Afocal', rays, absent=(original,))
    window.key('ctrl+shift+z')
    wait(original)
    labels(original, rays, 'Revision 5')
    window.path('ctrl+alt+s', path)
    wait(path.name)
    labels('Saved', original, rays)
    raw = path.read_bytes()
    check_singlet(raw)
    tab_to(window, snapshot, 'button', 'Pin baseline')
    window.key('space')
    wait('Unpin')
    tab_to(window, snapshot, 'button', 'Lock scale')
    window.key('space')
    wait('Locked')
    window.key('ctrl+shift+f')
    wait(focused)
    labels('Unpin', 'Locked', 'Pinned 5 · 39.263 µm', focused, rays)
    if capture:
        capture('keyboard-pinned')
    tab_to(window, snapshot, 'cell', gap, reverse=True)
    focused_gap = window.expect(smoke['BEST'])
    window.key('ctrl+z')
    wait(original)
    tab_to(window, snapshot, 'cell', gap)
    window.expect(smoke['INITIAL'])
    window.key('ctrl+n')
    wait('Afocal')
    window.path('ctrl+alt+o', path)
    wait(path.name)
    labels('Saved', original, rays, 'Revision 1', absent=('Unpin', 'Afocal'))
    tab_to(window, snapshot, 'cell', gap)
    window.expect(smoke['INITIAL'])
    check(path.read_bytes() == raw, 'Reopening changed the constructed singlet')
    print('Singlet constructed, compared, undone and reopened', flush=True)
    return float(focused_gap)


def installed_study(window, *, rollback, source_build=False):
    """Reopen the same manifest in both versions and exercise recomputation."""
    smoke = runpy.run_path(str(HERE / 'smoke-x11.py'))
    check(smoke['AT_SPI_PYTHON'] == '/usr/bin/python3', 'Missing installed accessibility check')
    verify = runpy.run_path(str(HERE / 'verify_installed_study.py'))['verify_study']
    wait, labels = smoke['await_label'], smoke['verify_labels']
    root = Path.cwd()
    source = root / 'installed singlet.json'
    raw = source.read_bytes()
    project = json.loads(raw)
    check(project['schema'] == {'major': 1, 'minor': 0}, 'Expected an editable 1.0 singlet')
    project['schema']['minor'] = 1
    project['object']['kind'] = 'infinite_fields'
    project['imaging'] = {'fields': [{'angle_deg': 0, 'weight': 1}], 'reference_line': 0}
    original = root / 'Portable'
    phase = 'Source' if source_build else 'Rollback' if rollback else 'Upgrade'

    def export(folder, expected, gap):
        check(not os.path.lexists(folder), 'Expected a fresh study destination')
        window.key('ctrl+shift+e')
        wait('Export imaging study')
        window.submit_path(folder)
        wait('Study exported')
        labels('Study exported', 'Done')
        window.key('Return')
        error = verify(folder, expected, gap)
        print(f'I19 {folder.name}, gap {gap} mm, max error {error:.3e} m', flush=True)

    def reopen(path, expected, stale):
        window.path('ctrl+alt+o', path)
        wait('Recomputed from embedded prescriptions')
        wait(expected)
        labels('Read-only', project['name'], 'Recomputed from embedded prescriptions',
               expected, '2048 of 2048 hits shown', absent=(stale,))

    gap = smoke['INITIAL']
    if rollback:
        window.key('ctrl+shift+i')
        wait('Read-only')
        verify(original, project, gap)
    else:
        window.key('ctrl+alt+i')
        wait('Checked copy of the edited lens')
        labels('Checked copy of the edited lens', project['name'], '39.263 µm',
               '2048 of 2048 hits shown')
        export(original, project, gap)

    # A byte-identical re-export alone cannot exclude a cached result.
    manifest = original / 'study.json'
    snapshot = {name: (original / name).read_bytes()
                for name in ('study.json', 'metrics.csv', 'current/prescription.json',
                             'current/summary.json', 'current/rays.csv')}
    reopen(manifest, '39.263 µm', 'Checked copy of the edited lens')
    again = root / phase
    export(again, project, gap)
    for name, data in snapshot.items():
        check((again / name).read_bytes() == data,
              f'{phase} changed {name} on re-export')

    changed = deepcopy(project)
    changed['surfaces'][1]['gap'] = 48
    record = json.loads(snapshot['study.json'])
    record['inputs']['current']['surfaces'][1]['gap'] = 48
    detached = root / f'{phase} standalone.json'
    with detached.open('x', encoding='utf-8') as stream:
        json.dump(record, stream)
    reopen(detached, '45.825 µm', '39.263 µm')
    export(root / f'{phase} changed', changed, '48')
    window.key('Escape')
    editor = 'RMS 13.108 µm' if rollback else 'RMS 39.263 µm'
    wait(editor)
    labels('Saved', editor, 'rollback focus.json' if rollback else source.name)
    check(source.read_bytes() == raw, 'Study changed the editable lens')
    for name, data in snapshot.items():
        check((original / name).read_bytes() == data, f'{phase} modified the original {name}')
    print(f'I19 {phase} verified original and changed study, restored editor', flush=True)
    installed_schema(window, phase.lower(), smoke)


def project_snapshot(path):
    meta = path.lstat()
    check(path.is_file() and not path.is_symlink(), 'Expected a regular file')
    return meta.st_dev, meta.st_ino, meta.st_mtime_ns, path.read_bytes()


def check_replacement(target, prior, expected):
    saved = project_snapshot(target)
    check(saved[:2] != prior[:2] and json.loads(saved[-1]) == expected,
          'Save did not replace just the intended editable model')
    backups = list(target.parent.glob(f'{target.name}.meridian-backup-*.json'))
    check(len(backups) == 1 and project_snapshot(backups[0])[-1] == prior[-1],
          'Expected exactly one byte-identical backup of the editable model')
    return saved


def installed_schema(window, stage, smoke):
    """Leave the editor in charge of its 1.0 destination after both 1.1 refusals."""
    wait, labels = smoke['await_label'], smoke['verify_labels']
    root = Path.cwd()
    study = root / 'Portable/current/prescription.json'
    untouched = project_snapshot(study)
    check(json.loads(untouched[-1])['schema'] == {'major': 1, 'minor': 1}, 'Expected a 1.1 study')
    target = root / f'{stage} editable.json'
    check(not os.path.lexists(target), 'Expected a new editor copy')
    window.path('ctrl+alt+s', target)
    wait(target.name)
    wait('Saved')
    prior = project_snapshot(target)
    expected = json.loads(prior[-1])
    check(expected['schema'] == {'major': 1, 'minor': 0}, 'Expected an editable 1.0 model')
    window.path('ctrl+alt+o', study)
    wait('Open failed')
    labels(target.name, 'Saved', 'Open failed',
           'Open failed. Use File → Crown and achromat examples → Open for multi-field projects.')
    window.gap(expected['surfaces'][-1]['gap'])
    window.paste('48')
    window.key('Return')
    wait('RMS 45.825 µm')
    window.path('ctrl+alt+s', study)
    wait('Save As failed')
    labels(target.name, 'Unsaved', 'RMS 45.825 µm')
    check(project_snapshot(study) == untouched and project_snapshot(target) == prior, 'Refusal changed a file')
    expected['surfaces'][-1]['gap'] = 48
    window.key('ctrl+s')
    wait('Project saved')
    labels(target.name, 'Saved', 'RMS 45.825 µm')
    saved = check_replacement(target, prior, expected)
    window.key('ctrl+n')
    wait('Afocal')
    window.path('ctrl+alt+o', target)
    wait('RMS 45.825 µm')
    labels(target.name, 'Saved', '2048 / 2048 rays', 'Revision 1')
    window.gap('48')
    window.key('ctrl+shift+i')
    wait('Read-only')
    window.path('ctrl+alt+o', study)
    wait('39.263 µm')
    labels('Read-only', '2048 of 2048 hits shown', '39.263 µm')
    window.key('Escape')
    wait('RMS 45.825 µm')
    check(project_snapshot(study) == untouched and project_snapshot(target) == saved, 'Reopen changed a file')
    print('U03', stage, 'saved 1.0 after refused 1.1 Open and Save As, both reopened, backup exact',
          PILOT['digest'](saved[-1]), flush=True)


def installed_pair(window, *, rollback):
    """Read just the portable record and compare both designs at +6 degrees F."""
    smoke = runpy.run_path(str(HERE / 'smoke-x11.py'))
    check(smoke['AT_SPI_PYTHON'] == '/usr/bin/python3', 'Missing installed accessibility check')
    wait, labels = smoke['await_label'], smoke['verify_labels']
    chart = smoke['chart_label']
    stage = 'rollback' if rollback else 'upgrade'
    root = Path.cwd()
    editor = root / f'{stage} focus.json'
    raw = editor.read_bytes()
    original = root / 'Portable'
    crown, achromat = 'Crown singlet · 100 mm', 'Cemented achromat · 100 mm'
    pair = ('Read-only', 'Unpin', 'Shared scale', 'Detector z  103.39 mm',
            'F  486.1327 nm', '−2.453 µm', '+0.273 µm',
            chart('Reference', crown, 3, 0, '89.363 µm', 200, 512),
            chart('Current', achromat, 3, 0, '56.981 µm', 200, 512))

    def export(folder):
        check(not os.path.lexists(folder), 'Expected a fresh pair export destination')
        window.key('ctrl+shift+e')
        wait('Export imaging study')
        labels(f'Reference   ·   {crown}', f'Current   ·   {achromat}')
        window.submit_path(folder)
        wait('Study exported')
        labels('Study exported', 'Done')
        window.key('Return')
        smoke['check_study_export'](folder, True)

    window.key('ctrl+shift+i')
    wait(crown)
    labels('Pin reference', '20.856 µm')
    if rollback:
        smoke['check_study_export'](original, True)
    else:
        window.key('ctrl+shift+r')
        wait('Unpin')
        tab_to(window, smoke['accessibility_snapshot'], 'button', 'Achromat')
        window.key('space')
        wait('1.026 µm')
        labels('Shared scale', crown, achromat, '20.856 µm', '1.026 µm')
        window.key('ctrl+Right')
        wait('Field 3   3°   ·   All')
        window.key('ctrl+Right')
        wait('58.092 µm')
        labels('61.419 µm', '58.092 µm')
        window.key('ctrl+Down')
        wait('56.981 µm')
        labels(*pair)
        export(original)
        window.key('ctrl+Left', 'ctrl+Up')
        wait('Field 3   3°   ·   All')

    files = ['study.json', 'metrics.csv']
    files.extend(f'{role}/{name}' for role in ('reference', 'current')
                 for name in ('prescription.json', 'summary.json', 'rays.csv'))
    before = {name: (original / name).read_bytes() for name in files}
    isolated = root / f'{stage} · λ'
    isolated.mkdir()
    detached = isolated / 'study.json'
    detached.write_bytes(before['study.json'])
    window.path('ctrl+alt+o', detached)
    wait('Recomputed from embedded prescriptions')
    wait('56.981 µm')
    labels(*pair, 'Recomputed from embedded prescriptions')
    again = root / f'{stage} pair'
    export(again)
    window.key('Escape')
    wait('RMS 13.108 µm')
    labels('Saved', editor.name, 'RMS 13.108 µm')
    check(editor.read_bytes() == raw, 'Study changed the focused editor')
    check(list(isolated.iterdir()) == [detached] and detached.read_bytes() == before['study.json'],
          'Opening changed the standalone study folder')
    for name, data in before.items():
        check((original / name).read_bytes() == data == (again / name).read_bytes(),
              f'{stage} changed {name} in the original or re-exported pair')
    print(f'I21 {stage} verified detached pair, eight files and focused editor', flush=True)


def checked_launcher(stage):
    """Check the installed files as the disposable user before starting a workflow."""
    check(stage in ('fresh', 'upgrade', 'rollback', 'removed')
          and HERE == Path('/pilot/prototypes/workbench') and os.geteuid() == os.getuid() != 0
          and Path('/etc/meridian-u60').is_file() and Path.cwd() == Path('/home/tester/User files'),
          'Expected private test user in a clean container')
    package = PILOT['PACKAGE']
    records = json.loads(Path('/pilot/records.json').read_bytes())
    version, name, files = records[1 if stage == 'upgrade' else 0]
    if stage == 'removed':
        check(package not in run('dpkg-query', '-W', '-f=${Package}\\n').splitlines(),
              'Package still registered')
        check(not any(os.path.lexists(Path('/') / path) for path in files), 'Package files remain')
    else:
        status = run('dpkg-query', '-W', '-f=${Status} ${Version}', package)
        check(status == 'install ok installed ' + version, 'Wrong installed package version')
        installed = [Path(p) for p in run('dpkg-query', '-L', package).splitlines()]
        check({str(p.relative_to('/')) for p in installed if not p.is_dir()} == files.keys(),
              'Unexpected package inventory')
        for path, digest in files.items():
            item = Path('/') / path
            meta = item.lstat()
            permissions = 0o755 if Path(path) == PILOT['EXE'] else 0o644
            check(item.is_file() and not item.is_symlink() and meta.st_uid == meta.st_gid == 0
                  and meta.st_mode & 0o7777 == permissions
                  and PILOT['digest'](item.read_bytes()) == digest,
                  'Unexpected package file, ownership or permissions')
    return name


def installed_recovery(stage, name):
    harness = runpy.run_path(str(HERE / 'installed_recovery.py'))
    harness['exercise'](PILOT, stage, name, project_snapshot)


def phase(stage, mode='focus'):
    name = checked_launcher(stage)
    if mode == 'wayland':
        if stage == 'removed':
            PILOT['registration']('/', stage, name)
        else:
            harness = runpy.run_path(str(HERE / 'installed_wayland.py'))
            harness['exercise'](PILOT, stage, name, tab_to=tab_to, check_singlet=check_singlet)
        return
    check(mode in ('focus', 'singlet', 'study', 'pair', 'recovery'), 'Unknown installed workflow')
    build = stage == 'upgrade' and mode in ('singlet', 'study')
    study = mode == 'study' and stage in ('upgrade', 'rollback')
    pair = mode == 'pair' and stage in ('upgrade', 'rollback')
    recover = mode == 'recovery' and stage != 'removed'
    if build or study or pair or recover:
        os.environ['AT_SPI_PYTHON'] = '/usr/bin/python3'
        run('gdbus', 'call', '--session', '--dest', 'org.a11y.Bus', '--object-path',
            '/org/a11y/bus', '--method', 'org.freedesktop.DBus.Properties.Set',
            'org.a11y.Status', 'IsEnabled', '<true>')

        if recover:
            installed_recovery(stage, name)
            return

        def after_save(window):
            if build:
                installed_singlet(window)
            if study:
                installed_study(window, rollback=stage == 'rollback')
            if pair:
                installed_pair(window, rollback=stage == 'rollback')

        PILOT['desktop']('/', stage, name, after_save=after_save)
    else:
        PILOT['desktop']('/', stage, name)


def payload(tmp, sources, *, mode='focus'):
    # Stream only these regular files. No checkout, build caches or user projects.
    archive = tmp / 'private.tar'
    records = []
    binaries = set()
    checksums = []
    with tarfile.open(archive, 'w') as tar:
        def add(name, data):
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))

        for rev, source in enumerate(sources, 1):
            package = PILOT['build'](tmp, source, rev, root_owner=True)
            checksums.append(package.checksum)
            files = package.files
            binaries.add(files[PILOT['EXE']])
            add('previous.deb' if rev == 1 else 'candidate.deb', package.read())
            records.append([package.version, package.name,
                            {str(p): digest for p, digest in files.items()}])
        check(len(binaries) == 2, 'Supply two different workbench builds for the upgrade test')
        add('records.json', json.dumps(records).encode())
        add('examples/singlet.json', (HERE.parents[1] / 'examples/singlet.json').read_bytes())
        if mode in ('singlet', 'study', 'wayland'):
            add('examples/blank.json', (HERE.parents[1] / 'examples/blank.json').read_bytes())
        if mode == 'study':
            add('prototypes/workbench/verify_installed_study.py',
                (HERE / 'verify_installed_study.py').read_bytes())
        if mode == 'wayland':
            add('tools/long_prescription.py', (HERE.parents[1] / 'tools/long_prescription.py').read_bytes())
            add('prototypes/workbench/installed_wayland.py', (HERE / 'installed_wayland.py').read_bytes())
        if mode == 'recovery':
            add('prototypes/workbench/installed_recovery.py', (HERE / 'installed_recovery.py').read_bytes())
        if mode == 'pair':
            for name in ('examples/crown.json', 'examples/achromat.json', 'data/glass/records.csv',
                         'data/validation/v1/manifest.json', 'data/validation/v1/reference.csv.gz',
                         'tools/achromat_reference.py', 'tools/desktop_pair.py',
                         'tools/trace_differences.py', 'tools/pair_metrics.py'):
                add(name, (HERE.parents[1] / name).read_bytes())
        for script in ('clean_debian.py', 'pilot-deb.py', 'smoke-x11.py'):
            add('prototypes/workbench/' + script, (HERE / script).read_bytes())
    return archive, checksums


def trial(tmp, archive, checksums, *, mode='focus'):
    # Keep user Docker contexts and credentials out of both calls. Pass proxy
    # names only to the networked prerequisite build. Never print their values.
    docker = ['docker', '--host=unix:///var/run/docker.sock']
    empty = tmp / 'build'
    empty.mkdir()
    env = {'PATH': os.environ['PATH'], 'HOME': str(empty)}
    proxies = ('HTTP_PROXY', 'HTTPS_PROXY', 'NO_PROXY')
    build_env = env | {key: os.environ[key] for key in proxies if key in os.environ}
    flags = [arg for key in proxies for arg in ('--build-arg', key)]
    iid = empty / 'image.id'
    subprocess.run([*docker, 'build', *flags, '--iidfile', iid, '-'],
                   cwd=empty, env=build_env, input=dockerfile(mode), check=True)
    image = iid.read_text().strip()
    check(re.fullmatch(r'sha256:[0-9a-f]{64}', image), 'Invalid local image ID')
    with archive.open('rb') as stream:
        subprocess.run([*docker, 'run', '-i', '--rm', '--pull=never', '--init', '--network', 'none',
                        '--security-opt=no-new-privileges', image, '/bin/sh', '-euc', INSTALL,
                        'pilot', *checksums, *([mode] if mode != 'focus' else [])],
                       cwd=empty, env=env, stdin=stream, check=True)


def options(argv=None):
    parser = argparse.ArgumentParser(add_help=False, allow_abbrev=False)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--build-singlet', dest='mode', action='store_const', const='singlet')
    modes.add_argument('--study-rollback', dest='mode', action='store_const', const='study')
    modes.add_argument('--pair-rollback', dest='mode', action='store_const', const='pair')
    modes.add_argument('--recovery-rollback', dest='mode', action='store_const', const='recovery')
    modes.add_argument('--wayland-rollback', dest='mode', action='store_const', const='wayland')
    parser.set_defaults(mode='focus')
    trial_args, builds = parser.parse_known_args(argv)
    return PILOT['parse'](builds, clean=True, description=__doc__), trial_args.mode


def main():
    args, mode = options()
    check(os.getuid() == os.geteuid() != 0 and run('dpkg', '--print-architecture') == 'amd64',
          'Use an ordinary user on Debian amd64')
    with tempfile.TemporaryDirectory(prefix='meridian-clean-') as directory:
        tmp = Path(directory)
        trial(tmp, *payload(tmp, PILOT['sources'](*args), mode=mode), mode=mode)


if __name__ == '__main__':
    main()
