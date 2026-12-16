"""Run the workbench in a native window. No desktop input or desktop capture."""

import argparse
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
    # Compile the unaltered entry module as a temporary library. The real
    # main function stays unused. Its probe child can inspect private state.
    original = (ROOT / 'src/main.rs').read_text(encoding='utf-8')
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--linux-control', action='store_true',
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
        log = tmp / 'probe.txt'
        try:
            with log.open('w', encoding='utf-8') as stream:
                print(host, file=stream, flush=True)
                subprocess.run([TARGET / 'debug' / BINARY], cwd=tmp, stdout=stream,
                               timeout=45, check=True)
        finally:
            report = log.read_text(encoding='utf-8')
            print(report, end='')
        if 'Workbench probe complete' not in report:
            raise RuntimeError('Window closed before all checks completed')
        frames = {name: capture(tmp, name) for name in FRAMES}
        if frames['initial'] == frames['best-rms']:
            raise RuntimeError('Best RMS did not change the rendered workbench')
        output = TARGET / ('linux-control' if args.linux_control else 'macos-smoke')
        output.mkdir(exist_ok=True)
        for name, png in frames.items():
            (output / f'{name}.png').write_bytes(png)
        shutil.copyfile(log, output / 'probe.txt')
        print(f'Verified {len(frames)} workbench frames in {output}')


if __name__ == '__main__':
    main()
