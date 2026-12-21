"""Exercise a disposable Apple Silicon release and a separate debug window. Never distribute."""

import argparse
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

import apple_notices
import link_map
import local_app


prep = link_map.inputs.prep
MAC = prep.APP / 'macos'
PROBE = Path(__file__).with_name('foundation_probe.rs').resolve()
PASSED = b'U77 Foundation main/worker reentry, bound drop and run-loop stop passed\n'
FRAMES = ('initial', 'best-rms', 'undo', 'dark', 'narrow', 'row-200',
          'constructed', 'study', 'paired-study', 'lens-study', 'glass-trial', 'rejected-path')


def digest(path):
    return sha256(prep.read(path)).hexdigest()


def verify(paths):
    for path, expected in paths.items():
        if digest(path) != expected:
            raise ValueError("Private release or its probe inputs changed")


def exercise(directory, root):
    target, maps = directory / 'build', directory / 'records'
    maps.mkdir(mode=0o700)
    host, name = link_map.inputs.TARGET, link_map.inputs.APP
    binary, expected, library = link_map.release(target, host, name, maps, private_root=root)
    release = target / host / 'release'
    if (binary != release / name or library.parent != release / 'deps'
            or not library.match('libobjc2_foundation-*.rlib')):
        raise ValueError('Unexpected workbench or Foundation location')
    paths = {binary: expected, library: digest(library), PROBE: digest(PROBE)}
    verify(paths)
    # Bind the verified release executable before testing the separate debug
    # window. Keep the text in the disposable directory alongside the records.
    data = apple_notices.bind(binary, expected, apple_notices.body(root))
    notice = directory / 'PRIVATE-NOTICES.txt'
    with notice.open('xb') as stream:
        stream.write(data)
    paths[notice] = sha256(data).hexdigest()
    verify(paths)
    test = directory / 'check-thread'
    # Match the release libraries. C-unwind dependencies reject an aborting probe.
    subprocess.run(['rustc', '--edition=2024', '-Dwarnings', '-Cpanic=unwind',
                    '--target', host, '--extern', f'objc2_foundation={library}',
                    '-L', f'dependency={library.parent}', PROBE, '-o', test],
                   cwd=root / prep.APP, check=True)
    paths[test] = digest(test)
    verify(paths)
    trial = subprocess.run([test], cwd=directory, check=True, timeout=15, stdout=subprocess.PIPE)
    if trial.stdout != PASSED:
        raise ValueError('Incomplete Foundation callback checks')
    verify(paths)
    print(PASSED.decode().strip(), flush=True)
    # U87 uses the private manifest and U83 notice bytes. The stock resources
    # describe a different dependency graph and cannot accompany this binary.
    manifest = prep.checked(prep.read(root / prep.APP / 'Cargo.toml'),
                            prep.MANIFEST_SHA256, 'private manifest')
    version = tomllib.loads(manifest.decode())['package']['version']
    files = {'LICENSE': prep.checked(prep.read(root / 'LICENSE'), prep.BUILD_FILES['LICENSE'],
                                     'private license'),
             'THIRD-PARTY-NOTICES.txt': data}
    local_app.launch_release(directory, binary, version, files, expected)
    verify(paths)
    print(f'U87 private launch, quit and payload verified  {expected}', flush=True)
    return paths, local_app.Release(binary, version, files, expected)


def render(root, target, control):
    # The disposable probe mirrors the stock test with the prepared manifest,
    # lock and patched sources. The paired study checks run only in this
    # separate debug build, after the private release launch.
    for name in (MAC / 'smoke.py', MAC / 'readback.py', MAC / 'probe.rs',
                 MAC / 'launcher.rs', MAC / 'panels.m',
                 'prototypes/grid/macos/smoke.py', 'tools/long_prescription.py',
                 'tools/achromat_reference.py', 'tools/desktop_pair.py',
                 'tools/trace_differences.py', 'tools/pair_metrics.py',
                 'data/validation/v1/manifest.json', 'data/validation/v1/reference.csv.gz'):
        data = prep.read(prep.ROOT / name)
        dest = root / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        with dest.open('xb') as stream:
            stream.write(data)
    # The transparent paired study occurred in this configuration. Instrument
    # only smoke.py's temporary debug copy, leaving the verified release intact.
    command = [sys.executable, '-B', root / MAC / 'smoke.py', '--readback', 'inspect']
    if control:
        command.append('--linux-control')
    else:
        # The prepared project and its target directory are temporary.
        command.extend(['--failure-output', prep.ROOT / prep.APP / 'target/private-foundation-failed-smoke'])
    subprocess.run(command, cwd=root / prep.APP, check=True,
                   env=dict(os.environ, CARGO_HOME=str(prep.cargo_home()), RUSTUP_TOOLCHAIN='1.90.0',
                            CARGO_TARGET_DIR=str(target), CARGO_NET_OFFLINE='true'))
    output = target / ('linux-readback' if control else 'macos-readback-smoke')
    frames = {}
    for frame in FRAMES:
        png = prep.read(output / f'{frame}.png')
        if not png.startswith(b'\x89PNG\r\n\x1a\n'):
            raise ValueError('Expected private workbench PNG')
        frames[frame] = png
    return frames


def run(directory, control):
    root = prep.prepare(directory / 'source')
    paths, release = ({}, None) if control else exercise(directory, root)
    target = directory / 'frames'
    if control and 'CARGO_TARGET_DIR' in os.environ:
        target = Path(os.environ['CARGO_TARGET_DIR']).resolve()
    frames = render(root, target, control)
    prep.verify(root)
    verify(paths)
    if control:
        print('U77 Linux control passed. No Apple execution.')
        return
    print(f'U83 private Apple notice body SHA-256  {apple_notices.BODY_SHA256}')
    print(f"U83 executable-bound notices SHA-256  {paths[directory / 'PRIVATE-NOTICES.txt']}")
    evidence = prep.ROOT / prep.APP / 'target/private-foundation-smoke'
    evidence.mkdir(mode=0o700, parents=True)
    for name, png in frames.items():
        with (evidence / f'{name}.png').open('xb') as stream:
            stream.write(png)
    print(f'U77 verified {len(frames)} native frames. Private experiment only.')
    return release


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--linux-control', action='store_true',
                        help='check preparation and the app on a private Linux display')
    args = parser.parse_args()
    if sys.platform != ('linux' if args.linux_control else 'darwin'):
        parser.error('Expected Linux with --linux-control or native macOS')
    with tempfile.TemporaryDirectory(prefix='meridian-u77-') as work:
        run(Path(work).resolve(), args.linux_control)
