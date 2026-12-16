"""Run the workbench in a native window. No desktop input or desktop capture."""

import argparse
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target')).resolve()
BINARY = 'meridian-workbench-probe'
FRAMES = ('initial', 'best-rms', 'undo', 'dark', 'narrow')


def build(tmp):
    # Preserve the original source tree's module and include_str! paths.
    for directory in ('examples', 'crates'):
        (tmp / directory).symlink_to(ROOT.parents[1] / directory, target_is_directory=True)
    project = tmp / 'prototypes/workbench'
    src = project / 'src'
    (src / 'bin').mkdir(parents=True)
    (project.parent / 'shared').symlink_to(ROOT.parent / 'shared', target_is_directory=True)
    for file in ('Cargo.toml', 'Cargo.lock'):
        shutil.copyfile(ROOT / file, project / file)
    for module in (ROOT / 'src').glob('*.rs'):
        if module.name != 'main.rs':
            (src / module.name).symlink_to(module)
    # Insert one test-only check before a returned choice can reach Files.
    # A fast native response could arrive inside the very first update.
    original = (ROOT / 'src/main.rs').read_text(encoding='utf-8')
    handoff = 'if let Some(choice) = self.dialogs.poll() {'
    if original.count('self.dialogs.poll()') != 1 or original.count(handoff) != 1:
        raise ValueError('Review the probe guard before testing changed dialog dispatch')
    original = original.replace(handoff, handoff + '\n            probe::guard_shell_choice(&choice);')
    (src / 'lib.rs').write_text(
        '#![allow(dead_code)]\n' + original + '\npub mod probe;\n', encoding='utf-8')
    (src / 'probe.rs').symlink_to(ROOT / 'macos/probe.rs')
    (src / 'bin' / f'{BINARY}.rs').symlink_to(ROOT / 'macos/launcher.rs')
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--manual-native', action='store_true',
                      help='on macOS, ask the operator to approve two fixture paths')
    mode.add_argument('--linux-control', action='store_true',
                      help='exercise the probe on a private Linux test display')
    args = parser.parse_args()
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
        build(tmp)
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
        log = tmp / 'probe.txt'
        try:
            with log.open('w', encoding='utf-8') as stream:
                print(host, file=stream, flush=True)
                subprocess.run(command, cwd=work, stdout=stream,
                               timeout=240 if args.manual_native else 45, check=True)
        finally:
            report = log.read_text(encoding='utf-8')
            print(report, end='')
        if 'Workbench probe complete' not in report:
            raise RuntimeError('Window closed before all checks completed')
        if args.manual_native and not {'Native Save As verified', 'Native Open verified'}.issubset(
                report.splitlines()):
            raise RuntimeError('Missing manual native file results')
        frames = {name: capture(work, name) for name in FRAMES}
        if not args.manual_native:
            check_constructed(work)
            frames['constructed'] = capture(work, 'constructed')
            frames['study'] = capture(work, 'study')
            frames['paired-study'] = capture(work, 'paired-study')
            if frames['paired-study'] == frames['study']:
                raise RuntimeError('Pinning the crown did not change the study frame')
            if 'Imaging study returned to unsaved lens' not in report.splitlines():
                raise RuntimeError('Imaging study did not return to the constructed lens')
        if frames['initial'] == frames['best-rms']:
            raise RuntimeError('Best RMS did not change the rendered workbench')
        output = TARGET / ('linux-control' if args.linux_control else 'macos-smoke')
        if args.manual_native:
            output = TARGET / 'macos-manual'
        output.mkdir(exist_ok=True)
        for name, png in frames.items():
            (output / f'{name}.png').write_bytes(png)
        shutil.copyfile(log, output / 'probe.txt')
        print(f'Verified {len(frames)} workbench frames in {output}')


if __name__ == '__main__':
    main()
