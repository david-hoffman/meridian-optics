"""Run the workbench in a native window. No desktop input or desktop capture."""

import argparse
from collections import Counter
from copy import deepcopy
import csv
from decimal import Decimal, localcontext
import json
from math import fsum, isclose, sqrt
import os
from pathlib import Path
import platform
import re
import runpy
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target')).resolve()
BINARY = 'meridian-workbench-probe'
FRAMES = ('initial', 'best-rms', 'undo', 'dark', 'narrow')
# Rust walkthrough() issues these requests in order. Python inspects
# the resulting files in a different order after a successful run.
AUTOMATED = FRAMES + ('constructed', 'lens-study', 'study', 'paired-study',
                      'glass-trial', 'row-200', 'rejected-path')


def keep_completed(work, report, output, frames=AUTOMATED, *, recovery=None):
    """U109 and U103. Keep the first failure separate from successful output."""
    try:
        # Only these synthetic diagnostics. The rest of stdout can include paths.
        names = '(?:' + '|'.join(frames) + ')'
        allowed = re.compile(
            rf'U109 (?:requesting {names} at step \d+'
            rf'|{names} step=\d+ frame=\d+->\d+ pass=\d+->\d+ elapsed=[\d.]+(?:ns|µs|ms|s)'
            rf'|(?:readback|painted) {names} frame=\d+ size=\d+ × \d+ pass=\d+'
            rf'|{names} masthead=\d+/\d+ required>\d+'
            r'|shutdown=(?:close-requested|on-exit|returned)'
            r'|GL consumed next=\d+ site=(?:paint_mesh|painting|callback|prepare_painting'
            r'|FRAMEBUFFER_SRGB|tex_parameter|tex_sub_image_2d|tex_image_2d|generate_mipmap'
            r'|create_vertex_array|vertex_attrib_pointer_f32|enable_vertex_attrib_array'
            r'|bind_vertex_array|bind_buffer|before_init|after_init|other) error=0x[0-9a-f]+'
            r'|GL read=\d+ size=\d+x\d+ framebuffer=-?\d+ buffer=0x[\da-f]+'
            r' before=0x[\da-f]+ after=0x[\da-f]+ result=(?:unchanged-A5|all-zero|other))')
        lines = [line for line in report.splitlines()
                 if line == 'Workbench probe complete' or allowed.fullmatch(line)]
        if not lines and not recovery:
            return
        output.mkdir(mode=0o700, parents=True)
        if recovery:
            with (output / 'recovery.txt').open('x', encoding='utf-8') as stream:
                stream.write('\n'.join(recovery) + '\n')
            print(f'U103 preserved reader diagnostics in {output}', flush=True)
        if not lines:
            return
        with (output / 'readback.txt').open('x', encoding='utf-8') as stream:
            stream.write('\n'.join(lines) + '\n')
        encode = runpy.run_path(str(ROOT.parent / 'grid/macos/smoke.py'))['png']
        # capture() writes one RGB file only after all pixel assertions pass.
        # Stop at the first missing or incomplete capture. Never scan the tree.
        for name in frames:
            sizes = [m.groups() for line in lines if (m := re.fullmatch(
                rf'U109 readback {name} frame=\d+ size=(\d+) × (\d+) pass=\d+', line))]
            if len(sizes) != 1:
                break
            w, h = map(int, sizes[0])
            if not (100 <= w <= 4096 and 100 <= h <= 4096):
                break
            headers = [m[1] for line in lines if (m := re.fullmatch(
                rf'U109 {name} masthead=(\d+)/{w * h // 16} required>{w * 5}', line))]
            if len(headers) != 1 or not w * 5 < int(headers[0]) <= w * h // 16:
                break
            image = work / f'{name}-{w}-{h}.rgb'
            if not image.exists():
                break
            meta = image.lstat()
            if (not stat.S_ISREG(meta.st_mode) or meta.st_nlink != 1
                    or meta.st_size != 3 * w * h):
                break
            with (output / f'{name}.png').open('xb') as stream:
                stream.write(encode(image.read_bytes(), w, h))
        print(f'U109 preserved failure diagnostics in {output}', flush=True)
    except (OSError, ValueError) as error:
        # An existing destination or failed write must not mask the probe failure.
        print(f'Could not save probe diagnostics: {error}', file=sys.stderr)


def run_window(command, work, log, *, failure, frames=AUTOMATED, host=None, env=None, timeout=45):
    """Keep the failing subprocess result even if it closed normally but too soon."""
    try:
        with log.open('x', encoding='utf-8') as stream:
            if host:
                print(host, file=stream, flush=True)
            subprocess.run(command, cwd=work, stdout=stream, env=env, timeout=timeout, check=True)
        report = log.read_text(encoding='utf-8')
        if 'Workbench probe complete' not in report:
            raise RuntimeError('Window closed before all checks completed')
    except (subprocess.CalledProcessError, subprocess.TimeoutExpired, RuntimeError):
        report = log.read_text(encoding='utf-8', errors='replace')
        print(report, end='')
        if failure is not None:
            keep_completed(work, report, failure, frames)
        raise
    print(report, end='')
    return report


def build(tmp, readback=None):
    # Preserve the original source tree's module and include_str! paths.
    for directory in ('examples', 'crates'):
        (tmp / directory).symlink_to(ROOT.parents[1] / directory, target_is_directory=True)
    project = tmp / 'prototypes/workbench'
    src = project / 'src'
    (src / 'bin').mkdir(parents=True)
    (project.parent / 'shared').symlink_to(ROOT.parent / 'shared', target_is_directory=True)
    for file in ('Cargo.toml', 'Cargo.lock'):
        shutil.copyfile(ROOT / file, project / file)
    source = ROOT / 'src'
    for module in source.rglob('*.rs'):
        relative = module.relative_to(source)
        # Only the probe supplies the crate root and its binary. Keep
        # nested modules such as spectral_plot/fan.rs at their Rust paths.
        if relative.parts[0] == 'bin' or relative.as_posix() in ('main.rs', 'lib.rs', 'probe.rs'):
            continue
        link = src / relative
        link.parent.mkdir(parents=True, exist_ok=True)
        if relative.as_posix() == 'restore.rs':
            # Only in the disposable probe, observe the real button response.
            picker = module.read_text(encoding='utf-8')
            button = 'ui.button("Open a copy").clicked()'
            if picker.count(button) != 1:
                raise ValueError('Review the recovery probe before changing Open a copy')
            link.write_text(picker.replace(button, 'super::probe::observe_copy(ui.button("Open a copy"))'),
                            encoding='utf-8')
        else:
            link.symlink_to(module)
    # Insert one test-only check before a returned choice can reach Files.
    # A fast native response could arrive inside the very first update.
    original = (ROOT / 'src/main.rs').read_text(encoding='utf-8')
    handoff = 'if let Some(choice) = self.dialogs.poll() {'
    if original.count('self.dialogs.poll()') != 1 or original.count(handoff) != 1:
        raise ValueError('Review the probe guard before testing changed dialog dispatch')
    original = original.replace(handoff, handoff + '\n            probe::guard_shell_choice(&choice);')
    # Pause prepared results only in the dedicated history process. Keep the
    # production worker and its normal cancellation check intact.
    prepared = 'let paraxial_gap_m = design.paraxial_gap_m();'
    if original.count(prepared) != 1:
        raise ValueError('Review the history probe before changing spot preparation')
    original = original.replace(prepared, prepared + '\n                probe::hold_history(design.revision(), check)?;')
    (src / 'lib.rs').write_text(
        '#![allow(dead_code)]\n' + original + '\npub mod probe;\n', encoding='utf-8')
    (src / 'probe.rs').symlink_to(ROOT / 'macos/probe.rs')
    (src / 'bin' / f'{BINARY}.rs').symlink_to(ROOT / 'macos/launcher.rs')
    if readback:
        runpy.run_path(str(ROOT / 'macos/readback.py'))['prepare'](project, readback)
    args = ['cargo', 'rustc', '--locked', '--offline', '--bin', BINARY,
            '--target-dir', TARGET]
    if sys.platform == 'darwin':
        # Only this binary links the app-local test helper.
        obj = tmp / 'panels.o'
        subprocess.run(['xcrun', '--sdk', 'macosx', 'clang', '-fobjc-arc',
                        '-Wall', '-Wextra', '-c', ROOT / 'macos/panels.m',
                        '-o', obj], check=True)
        args += ['--', f'-Clink-arg={obj}', '-Clink-arg=-framework',
                 '-Clink-arg=AppKit', '-Clink-arg=-lobjc']
    subprocess.run(args, cwd=project, check=True)


def walkthrough_inputs(work):
    (work / 'Set 2').mkdir(mode=0o700)
    long = runpy.run_path(str(ROOT.parents[1] / 'tools/long_prescription.py'))
    front = json.loads((ROOT.parents[1] / 'examples/singlet.json').read_bytes())
    front['surfaces'][0]['semi_diameter'] = 4
    clip = work / 'Front clip.json'
    original_clip = json.dumps(front).encode('utf-8')
    with clip.open('xb') as stream:
        stream.write(original_clip)
    source = work / 'Long singlet.json'
    original = long['fixture'](long['INITIAL'])
    with source.open('xb') as stream:
        stream.write(original)
    return long, clip, original_clip, source, original


def check_constructed(work):
    examples = ROOT.parents[1] / 'examples'
    starter = json.loads((examples / 'blank.json').read_bytes())
    expected = json.loads((examples / 'singlet.json').read_bytes())
    # Only identity and provenance differ from the built-in example.
    expected.update(name=starter['name'], source=starter['source'], stop='s1')
    for row, identifier in zip(expected['surfaces'], ('s1', 's2')):
        row['id'] = identifier
    if json.loads((work / 'Constructed singlet.json').read_bytes()) != expected:
        raise RuntimeError('Constructed prescription differs from the reference singlet')


def check_study(folder, field, line, roles, fields, lines, area):
    # Read fixed role paths only. A missing nullable key is a damaged record.
    manifest = json.loads((folder / 'study.json').read_bytes())
    expected = dict(format='meridian-study-1', index_base=0, field=field, line=line,
                    reference='reference/summary.json' if 'reference' in roles else None,
                    current='current/summary.json', metrics='metrics.csv')
    inputs = {'reference': None}
    inputs.update({role: project for role, (project, _) in roles.items()})
    if (any(manifest[k] != value for k, value in expected.items())
            or manifest['inputs'] != inputs):
        raise RuntimeError(f'Wrong selection, role links or inputs in {folder.name}')
    with (folder / 'metrics.csv').open(encoding='utf-8', newline='') as stream:
        rows = list(csv.DictReader(stream))
    keys = {(role, str(i), tag) for role in roles for i in range(fields)
            for tag in [''] + list(map(str, range(lines)))}
    metrics = {(r['role'], r['field'], r['line']): r for r in rows}
    if len(rows) != len(keys) or metrics.keys() != keys:
        raise RuntimeError(f'Incomplete or duplicate metrics in {folder.name}')

    # For one line, combined and conditional area weights are identical.
    # A multi-line combined spot would need spectral weighting.
    if line is None and lines != 1:
        raise RuntimeError('Choose an individual line for multi-line RMS verification')
    selected = (str(field), str(0 if line is None else line), 'area')
    for role, (source, displayed) in roles.items():
        project = json.loads((folder / role / 'prescription.json').read_bytes())
        report = json.loads((folder / role / 'summary.json').read_bytes())
        if project != source or report['project'] != source['name']:
            raise RuntimeError(f'Wrong {role} prescription or summary in {folder.name}')

        # Independently reduce the selected equal-area hits at the fixed detector.
        counts, hits = Counter(), []
        with (folder / role / 'rays.csv').open(encoding='utf-8', newline='') as stream:
            for ray in csv.DictReader(stream):
                key = (ray['field'], ray['line'], ray['kind'])
                counts[key] += 1
                if key == selected:
                    hits.append((float(ray['sensor_x_m']), float(ray['sensor_y_m'])))
        if counts != {(str(i), str(j), kind): n for i in range(fields) for j in range(lines)
                      for kind, n in [('area', area), ('chief', 1), ('fan', 21)]}:
            raise RuntimeError(f'Incorrect {role} ray counts in {folder.name}')
        cx, cy = (fsum(axis) / len(hits) for axis in zip(*hits))
        rms = sqrt(fsum((x - cx)**2 + (y - cy)**2 for x, y in hits) / len(hits))
        data = report['fields'][field]
        result = data['combined'] if line is None else data['lines'][line]['metrics']
        row = metrics[role, str(field), '' if line is None else str(line)]
        if (result['transmitted'] != len(hits)
                or not isclose(rms, result['current']['rms_radius_m'], rel_tol=1e-10)
                or not isclose(rms, float(row['rms_radius_m']), rel_tol=1e-10)
                or not isclose(rms * 1e6, displayed, rel_tol=0, abs_tol=0.0005)):
            raise RuntimeError(f'Inconsistent {role} RMS in {folder.name}')


def check_export(work):
    examples = ROOT.parents[1] / 'examples'
    crown = json.loads((examples / 'crown.json').read_bytes())
    achromat = json.loads((examples / 'achromat.json').read_bytes())
    check_study(work / 'Pinned pair', 3, 0,
                {'reference': (crown, 89.363), 'current': (achromat, 56.981)}, 4, 3, 512)
    runpy.run_path(str(ROOT.parents[1] / 'tools/desktop_pair.py'))['verify_pair'](work / 'Pinned pair')

    # Crown begins at −3°. Its second field is on axis. Keep the detector fixed.
    trial = deepcopy(crown)
    trial['surfaces'][1]['medium'] = achromat['surfaces'][2]['medium']
    if (crown['imaging']['fields'][1]['angle_deg'] != 0
            or crown['wavelengths'][0]['value'] != 486.1327
            or crown['surfaces'][1]['medium']['name'] != 'N-BK7'
            or trial['surfaces'][1]['medium']['name'] != 'N-F2'):
        raise RuntimeError('Expected the on-axis F-line N-BK7 to N-F2 trial')
    check_study(work / 'Glass pair', 1, 0,
                {'reference': (crown, 37.431), 'current': (trial, 782.604)}, 4, 3, 512)

    # check_constructed independently checks the saved 1.0 source first.
    copy = json.loads((work / 'Constructed singlet.json').read_bytes())
    copy['schema']['minor'] = 1
    copy['object']['kind'] = 'infinite_fields'
    copy['imaging'] = {'fields': [{'angle_deg': 0, 'weight': 1}], 'reference_line': 0}
    check_study(work / 'Lens study', 0, None, {'current': (copy, 39.263)}, 1, 1, 2048)
    print('Verified three study exports and five plotted RMS radii from detector hits')


def check_composition(work, report, backend):
    phases = [f'Path {backend} {step} verified'
              for step in ('ni hao', 'cancel', 'guang xue', 'commit', 'reopen')]
    if [line for line in report.splitlines() if line.startswith('Path ')] != phases:
        raise RuntimeError('Missing, duplicated or out-of-order path composition')


def check_project_path_copies(work):
    reference = work / 'Long copy.json'
    copies = (work / 'Lens光学.json', work / 'Set 2' / 'Lens光学.json')
    identities = set()
    for path in (reference, *copies):
        info = path.lstat()
        if not stat.S_ISREG(info.st_mode):
            raise RuntimeError(f'Expected a regular, non-symlink project path file: {path}')
        identity = (info.st_dev, info.st_ino)
        if identity in identities:
            raise RuntimeError('Project path copies must be distinct files')
        identities.add(identity)
    expected = reference.read_bytes()
    if any(path.read_bytes() != expected for path in copies):
        raise RuntimeError('Project path copy bytes differ from Long copy.json')


def check_project_path_report(report, backend):
    phases = ('source shown', 'source resumed', 'collision rejected',
              'copy shown', 'copy resumed')
    statuses = {'Linux control': ('local',), 'AppKit': ('focused', 'not-key')}[backend]
    lines = [line for line in report.splitlines() if line.startswith('U122 ')]
    if len(lines) != len(phases):
        raise RuntimeError('Missing or duplicate U122 project path steps')
    for line, phase in zip(lines, phases):
        prefix = f'U122 {backend} {phase}'
        valid = (prefix,) if phase == 'collision rejected' else tuple(
            f'{prefix} {status}' for status in statuses)
        if line not in valid:
            raise RuntimeError('Wrong backend, stale or out-of-order U122 project path result')


def check_detector(report, meridian):
    # The ordinary singlet and the long fixture have identical powered
    # faces. Use the ordinary beam radius and 128 equal-area rings here.
    rows = [line.split() for line in report.splitlines() if line.startswith('U106 ')]
    phases = ['preview', 'escape', 'preview', 'commit', 'undo']
    if [row[1] for row in rows] != phases:
        raise RuntimeError('Missing or reordered detector events')
    with localcontext() as context:
        context.prec = 70
        rays = [meridian(5 * (Decimal(2*k + 1)/256).sqrt())[0] for k in range(128)]
        gaps = []
        for _, phase, mm, um in rows:
            gap = Decimal(mm)
            gaps.append(gap)
            # Rotational symmetry puts the centroid on axis. All sixteen
            # azimuths on one ring have the same squared sensor radius.
            total = sum((c + slope*gap)**2 for c, slope in rays)
            rms = 1000 * (total/128).sqrt()
            if abs(rms - Decimal(um)) > Decimal('1e-6'):
                raise RuntimeError(f'Detector RMS differs at {phase}')
        first, escaped, second, committed, undone = gaps
        if not (first < second == committed < escaped == undone
                and abs(undone - Decimal(2900)/59) < Decimal('1e-8')):
            raise RuntimeError('Expected two previews, a matching commit and full restoration')
        # Both drags start from the same layout. A move of five points
        # must change the gap by 5/3 times as much as a move of three.
        if abs(3*(escaped-first) - 5*(undone-second)) > Decimal('1e-8'):
            raise RuntimeError('Detector movement is inconsistent with the layout scale')
    print('U106 verified five detector states against 128 independent meridional traces')


def check_history(binary, work, backend):
    run = subprocess.run([binary, '--rapid-history'], cwd=work, stdout=subprocess.PIPE,
                         text=True, timeout=30)
    print(run.stdout, end='')
    run.check_returncode()
    check_history_report(run.stdout, backend)


def check_history_report(report, backend):
    expected = [
        'U112 lens=2 row=2 id=s3 plot=1',
        f'U112 {backend} Command-Z down and up',
        'U112 lens=3 row=2 id=rear plot=1',
        f'U112 {backend} Shift-Command-Z down and up',
        'U112 lens=4 row=3 id=rear plot=1',
        f'U112 {backend} Command-Z down and up',
        'U112 lens=5 row=2 id=rear plot=1',
        'U112 settled lens=5 plot=5 rays=2048 rms_um=39.263',
    ]
    lines = report.splitlines()
    if ([line for line in lines if line.startswith('U112 ')] != expected
            or lines.count('Workbench probe complete') != 1):
        raise RuntimeError('Incomplete or out-of-order history during tracing')


def reader_lines(stdout):
    # Only fixed fields from RestoreCheck::report. Neither error text nor
    # file names belong in CI artifacts. A timed-out PIPE can return bytes.
    if isinstance(stdout, bytes):
        stdout = stdout.decode('utf-8', errors='replace')
    point = r'(?:none|-?\d+\.\d{2},-?\d+\.\d{2})'
    flags = ('modal', 'visible', 'loading', 'error', 'discard', 'recovered', 'current', 'rms', 'rear')
    allowed = re.compile(
        r'U103 restore phase=(?:target|press|release|waiting|ready|timeout)'
        rf' frame=\d+ pass=\d+ target={point} button={point}'
        r' action=(?:absent|enabled|disabled|clicked)'
        + ''.join(f' {flag}=(?:true|false)' for flag in flags), re.ASCII)
    return [line for line in (stdout or '').splitlines() if allowed.fullmatch(line)]


def run_reader(binary, work, env, verify, *, report, failure):
    def failed(reason, stdout):
        lines = [f'U103 reader {reason}', *reader_lines(stdout)]
        print(*lines, sep='\n', flush=True)
        keep_completed(work, report, failure, recovery=lines)

    try:
        result = subprocess.run([binary, '--restore-checkpoint'], cwd=work, env=env,
                                stdout=subprocess.PIPE, text=True, timeout=45, check=True)
    except (subprocess.CalledProcessError, subprocess.TimeoutExpired) as error:
        failed('timeout' if isinstance(error, subprocess.TimeoutExpired) else 'failed', error.stdout)
        raise
    except OSError:
        failed('launch failed', '')
        raise
    if not {'U103 draft recovered', 'Workbench probe complete'}.issubset(result.stdout.splitlines()):
        failed('incomplete', result.stdout)
        raise RuntimeError('Probe did not restore, save and reopen the copy')
    try:
        verify()
    except (OSError, RuntimeError):
        failed('file check failed', result.stdout)
        raise
    for line in reader_lines(result.stdout):
        print(line, flush=True)


def check_recovery(binary, work, long, *, failure, reader=None, report=''):
    # Both native processes use the same disposable profile. The application
    # selects its ordinary OS-specific store and checks the journal checksum.
    source = work / 'Long singlet.json'
    original = source.read_bytes()
    home = work / 'Home'
    home.mkdir(mode=0o700)
    data = home / 'Data'
    data.mkdir(mode=0o700)
    env = dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(data))
    if sys.platform == 'darwin':
        data = home / 'Library/Application Support'
    store = data / 'meridian-optics/recovery-v1'

    def published():
        paths = list(store.glob('meridian-*.draft'))
        if len(paths) != 1:
            return None
        journal, = paths
        raw = journal.read_bytes()
        magic, metadata, body = raw.split(b'\n', 2)
        header = json.loads(metadata)
        end = header['model_len']
        # An earlier checkpoint may contain just the valid edit.
        if header['draft'] != [199, 1, 4] or body[end:-8] != b'0 mm':
            return None
        if (magic != b'MERIDIAN-RECOVERY-1' or not header['stamp']
                or header['source'] != list(os.fsencode(source))
                or (journal.stat().st_mode | store.stat().st_mode) & 0o077):
            raise RuntimeError('Unexpected checkpoint format, source or permissions')
        long['verify_edited_bytes'](body[:end])
        return journal, raw, body[:end]

    log = work / 'checkpoint.txt'
    with log.open('xb') as stream, subprocess.Popen(
            [binary, '--checkpoint'], cwd=work, env=env, stdout=stream) as child:
        try:
            deadline = time.monotonic() + 30
            while time.monotonic() < deadline:
                if child.poll() is not None:
                    raise RuntimeError('Checkpoint probe exited before interruption')
                if b'U103 draft rejected' in log.read_bytes().splitlines():
                    record = published()
                    if record:
                        break
                time.sleep(0.05)
            else:
                raise RuntimeError('Rejected draft was never published')
        finally:
            child.kill()
            child.wait(timeout=5)
        if child.returncode != -signal.SIGKILL:
            raise RuntimeError('Expected an interrupted process')
    journal, saved, model = record
    if journal.read_bytes() != saved or source.read_bytes() != original:
        raise RuntimeError('Journal or original changed during interruption')

    def verify():
        if (work / 'Recovered copy.json').read_bytes() != model or source.read_bytes() != original:
            raise RuntimeError('Unexpected recovered copy or changed source')
        if list(store.glob('meridian-*.draft')) != [journal] or journal.read_bytes() != saved:
            raise RuntimeError('Recovery changed the interrupted journal or left a second record')

    run_reader(reader or binary, work, env, verify, report=report, failure=failure)
    if reader is None:
        print('U103 verified the rejected row 200 draft, recovered copy and original files')
    return model


def check_readback(report, count):
    for line in report.splitlines():
        if line.startswith('U109 GL consumed '):
            raise RuntimeError(f'GL error before readback: {line}')
    reads = [line for line in report.splitlines() if line.startswith('U109 GL read=')]
    if len(reads) != count:
        raise RuntimeError(f'Expected {count} GL reads, got {len(reads)}')
    for i, line in enumerate(reads, 1):
        if (not line.startswith(f'U109 GL read={i} ')
                or not line.endswith(' before=0x0 after=0x0 result=other')):
            raise RuntimeError(f'Unexpected GL readback at position {i}: {line}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--manual-native', action='store_true',
                      help='on macOS, ask the operator to approve two fixture paths')
    mode.add_argument('--linux-control', action='store_true',
                      help='exercise the probe on a private Linux test display')
    parser.add_argument('--readback', choices=('inspect', 'skip-ninth', 'zero-ninth', 'paint-error-ninth'),
                        help='instrument a temporary GL reader, optionally injecting a failed read')
    parser.add_argument('--failure-output', type=Path,
                        help='new directory for completed frames if an automated probe fails')
    args = parser.parse_args()
    if (args.readback or args.failure_output) and args.manual_native:
        parser.error('readback diagnostics require the automated walkthrough')
    expected = 'linux' if args.linux_control else 'darwin'
    if sys.platform != expected:
        parser.error(f'expected {expected}, found {sys.platform}')
    # Share the grid's standard-library RGB validation and PNG encoder.
    capture = runpy.run_path(str(ROOT.parent / 'grid/macos/smoke.py'))['capture']
    version = platform.release() if args.linux_control else platform.mac_ver()[0]
    host = f'{platform.system()} {version} {platform.machine()}'
    TARGET.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TARGET) as directory:
        tmp = Path(directory)
        build(tmp, args.readback)
        work = tmp
        command = [TARGET / 'debug' / BINARY]
        if args.manual_native:
            work = tmp / 'Panel Files'
            work.mkdir(mode=0o700)
            command.append('--manual-native')
            print('Wait for each Manual prompt before choosing a file.',
                  flush=True)
        else:
            command.append('--construct')
            long, clip, original_clip, source, original = walkthrough_inputs(work)
        log = tmp / 'probe.txt'
        variant = 'readback' if args.readback else 'stock'
        system = 'linux' if args.linux_control else 'macos'
        failure = args.failure_output or TARGET / f'{system}-{variant}-failed-smoke'
        report = run_window(command, work, log, host=host, timeout=240 if args.manual_native else 45,
                            failure=None if args.manual_native else failure)
        if args.manual_native and not {'Native Save As verified', 'Native Open verified'}.issubset(
                report.splitlines()):
            raise RuntimeError('Missing manual native file results')
        frames = {name: capture(work, name) for name in FRAMES}
        if not args.manual_native:
            backend = 'Linux control' if args.linux_control else 'AppKit'
            shortcuts = [f'Row 200 {backend} {key} down and up verified'
                         for key in ('Command-Z', 'Shift-Command-Z')]
            if [line for line in report.splitlines() if line.endswith(' down and up verified')] != shortcuts:
                raise RuntimeError('Missing, duplicated or out-of-order row 200 shortcuts')
            check_constructed(work)
            check_detector(report, long['meridian'])
            check_export(work)
            if source.read_bytes() != original:
                raise RuntimeError('Editing row 200 changed the original fixture')
            saved = (work / 'Long copy.json').read_bytes()
            if json.loads(saved) != json.loads(long['fixture'](long['EDITED'])):
                raise RuntimeError('Expected exactly the rear gap to change in the copy')
            long['verify_edited_bytes'](saved)
            check_composition(work, report, backend)
            check_project_path_copies(work)
            check_project_path_report(report, backend)
            sweep = 'U144 verified 48.5 and 48.8 mm on the unchanged clipped lens'
            if report.splitlines().count(sweep) != 1:
                raise RuntimeError('Missing or duplicate through-focus sweep on the clipped lens')
            if clip.read_bytes() != original_clip:
                raise RuntimeError('Inspecting a clipped ray changed the lens')
            frames['rejected-path'] = capture(work, 'rejected-path')
            check_recovery(command[0], work, long, report=report, failure=failure)
            check_history(command[0], work, backend)
            print('U100 verified the original and three canonical row 200 copies')
            frames['row-200'] = capture(work, 'row-200')
            if frames['row-200'] == frames['narrow']:
                raise RuntimeError('Compact frame did not change for the long lens')
            frames['constructed'] = capture(work, 'constructed')
            frames['study'] = capture(work, 'study')
            frames['paired-study'] = capture(work, 'paired-study')
            for name in ('lens-study', 'glass-trial'):
                frames[name] = capture(work, name)
            if len({frames[name] for name in ('lens-study', 'study', 'glass-trial', 'paired-study')}) != 4:
                raise RuntimeError('Expected four distinct study views')
            restored = 'Imaging study · Recomputed from embedded prescriptions · '
            if not any(line.startswith(restored) for line in report.splitlines()):
                raise RuntimeError('Missing the reopened pair and saved selection')
            if report.splitlines().count('Imaging study returned to unsaved lens') != 3:
                raise RuntimeError('Imaging study did not return to the constructed lens')
        if frames['initial'] == frames['best-rms']:
            raise RuntimeError('Best RMS did not change the rendered workbench')
        output = TARGET / ('linux-control' if args.linux_control else 'macos-smoke')
        if args.readback:
            check_readback(report, len(frames))
            output = TARGET / ('linux-readback' if args.linux_control else 'macos-readback-smoke')
        if args.manual_native:
            output = TARGET / 'macos-manual'
        output.mkdir(exist_ok=True)
        for name, png in frames.items():
            (output / f'{name}.png').write_bytes(png)
        shutil.copyfile(log, output / 'probe.txt')
        print(f'Verified {len(frames)} workbench frames in {output}')


if __name__ == '__main__':
    main()
