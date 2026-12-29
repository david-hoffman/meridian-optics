"""U33. Stage and test disposable local macOS applications. Never publish them."""

import argparse
from dataclasses import dataclass
from hashlib import sha256
import os
from pathlib import Path
import platform
import plistlib
import re
import runpy
import shutil
import stat
import subprocess
import sys
import tempfile
import tomllib

import link_map


ROOT = Path(__file__).resolve().parents[1]
HOST = 'aarch64-apple-darwin'
APP = 'Meridian Optics'
ID = 'local.meridian-optics.workbench'


@dataclass(frozen=True)
class Release:
    """Inputs already checked by one of the two private link and launch pilots."""
    source: Path
    version: str
    files: dict[str, bytes]
    digest: str


def inspect_commands(loads, linked):
    """Fail closed on unexpected platform, dynamic loader or dependency paths."""
    def fields(key):
        return re.findall(rf'^\s*{key}\s+(\S+)', loads, re.MULTILINE)

    commands = fields('cmd')
    if (commands.count('LC_BUILD_VERSION') != 1 or commands.count('LC_LOAD_DYLINKER') != 1
            or fields('platform') not in (['1'], ['MACOS'], ['macos'])
            or {'LC_RPATH', 'LC_DYLD_ENVIRONMENT'}.intersection(commands)
            or not re.search(r'cmd LC_LOAD_DYLINKER\s+cmdsize \d+\s+name /usr/lib/dyld[ \t]+\(offset \d+\)[ \t]*$', loads, re.MULTILINE)):
        raise ValueError('Expected a macOS executable with the system loader and no search overrides')
    minimum, = fields('minos')
    if not re.fullmatch(r'\d+\.\d+(?:\.\d+)?', minimum):
        raise ValueError(f'Invalid minimum macOS version {minimum}')
    libraries = []
    for line in linked.splitlines()[1:]:
        path, version, _ = line.strip().partition(' (compatibility version ')
        if (not version or '..' in Path(path).parts
                or not path.startswith(('/System/Library/Frameworks/', '/usr/lib/'))):
            raise ValueError(f'Review linked dependency {line}')
        libraries.append(path)
    if not libraries:
        raise ValueError('No Mach-O dependencies found')
    return minimum, libraries


def inspect(binary):
    def xcode(*args):
        return subprocess.check_output(['xcrun', *args, binary], text=True)
    if (xcode('lipo', '-archs').split() != ['arm64']
            or 'EXECUTE' not in xcode('otool', '-hv').split()):
        raise ValueError('Only the audited Apple Silicon executable is supported')
    minimum, libraries = inspect_commands(xcode('otool', '-l'), xcode('otool', '-L'))
    print(f'{binary.name}  arm64  macOS minos {minimum}  {len(libraries)} direct dependencies')
    for library in libraries:
        print(f'  {library}')
    return minimum


def resources():
    audit = runpy.run_path(str(ROOT / 'notices.py'))
    data, _, _ = audit['notices']()
    digest = sha256(data).hexdigest()
    if digest != audit['NOTICES_SHA256']:
        raise ValueError(f'Review changed workbench notices, SHA-256 {digest}')
    print(f'Verified U17 notices  SHA-256 {digest}')
    print('Local test only. Redistribution review pending.', *audit['REVIEW'], sep='\n  ')
    return {'LICENSE': (ROOT.parents[1] / 'LICENSE').read_bytes(),
            'THIRD-PARTY-NOTICES.txt': data}


def stage(bundle, source, version, minimum, files, probe=False):
    bundle.mkdir(mode=0o700)
    contents = bundle / 'Contents'
    (contents / 'MacOS').mkdir(parents=True)
    (contents / 'Resources').mkdir()
    executable = contents / 'MacOS' / source.name
    shutil.copyfile(source, executable)
    executable.chmod(0o700)
    for name, data in files.items():
        (contents / 'Resources' / name).write_bytes(data)
    info = {
        'CFBundleName': 'Meridian Probe' if probe else APP,
        'CFBundleIdentifier': ID + ('.probe' if probe else ''),
        'CFBundleExecutable': source.name,
        'CFBundlePackageType': 'APPL',
        'CFBundleInfoDictionaryVersion': '6.0',
        'CFBundleShortVersionString': version,
        'CFBundleVersion': '1',
        'LSMinimumSystemVersion': minimum,
        'NSHighResolutionCapable': True,
    }
    (contents / 'Info.plist').write_bytes(plistlib.dumps(info))
    return info


def verify(bundle, source, info, files, *, release_hash=None):
    contents = bundle / 'Contents'
    executable = contents / 'MacOS' / source.name
    plist = contents / 'Info.plist'
    expected = {contents / 'Resources' / name: data for name, data in files.items()}
    expected[plist] = plistlib.dumps(info)
    expected[executable] = source.read_bytes()
    if release_hash is not None and sha256(expected[executable]).hexdigest() != release_hash:
        raise ValueError('Workbench changed after release verification')
    entries = set(bundle.rglob('*'))
    if (bundle.is_symlink() or entries != set(expected) | {contents, contents / 'MacOS', contents / 'Resources'}
            or any(path.is_symlink() for path in entries)
            or not all(path.is_file() for path in expected)
            or not executable.stat().st_mode & stat.S_IXUSR):
        raise ValueError('Unexpected bundle entry, link or missing executable')
    for path, data in expected.items():
        if path.read_bytes() != data:
            raise ValueError(f'Bundle contents changed at {path.relative_to(bundle)}')


def bundle_at(directory, source, version, files, *, probe=False, release_hash=None):
    bundle = directory / (APP + (' Probe' if probe else '') + '.app')
    info = stage(bundle, source, version, inspect(source), files, probe)
    verify(bundle, source, info, files, release_hash=release_hash)
    subprocess.run(['/usr/bin/plutil', '-lint', bundle / 'Contents/Info.plist'], check=True)
    print(f'Validated {bundle.name}  {info["CFBundleIdentifier"]}  {version}', flush=True)
    return bundle, info


def launch(directory, bundle):
    helper = directory / 'launch'
    subprocess.run(['xcrun', '--sdk', 'macosx', 'clang', '-fobjc-arc',
                    '-Wall', '-Wextra', '-framework', 'AppKit', '-framework', 'Foundation',
                    ROOT / 'macos/launch.m', '-o', helper], check=True)
    home = directory / 'Fresh Home'
    home.mkdir(mode=0o700)
    (home / 'Empty bin').mkdir(mode=0o700)
    subprocess.run([helper, bundle, home], cwd=home, check=True, timeout=45)
    store = home / 'Library/Application Support/meridian-optics/recovery-v1'
    if not store.is_dir() or store.is_symlink() or store.stat().st_mode & 0o077:
        raise ValueError('Missing private recovery directory in the fresh test home')
    print('Fresh LaunchServices instance initialized the private recovery store and quit '
          'with an empty PATH directory.')


def launch_release(directory, source, version, files, digest):
    """Check the same linked executable and resources before launch and after normal quit."""
    # Verify the arm64 linker's existing code signature. This is an
    # integrity check only, with no signing, identity or network request.
    subprocess.run(['/usr/bin/codesign', '--verify', '--strict', source], check=True)
    print('R03 local executable integrity verified. Developer ID and notarization pending.')
    bundle, info = bundle_at(directory, source, version, files, release_hash=digest)
    launch(directory, bundle)
    verify(bundle, source, info, files, release_hash=digest)


def exercise(directory, version, files):
    # No test code or AppKit helper is linked to the regular application.
    smoke = runpy.run_path(str(ROOT / 'macos/smoke.py'))
    build = directory / 'Build'
    build.mkdir()
    # The scratch Cargo project is outside the checkout's rustup override.
    shutil.copyfile(ROOT.parents[1] / 'rust-toolchain.toml', build / 'rust-toolchain.toml')
    smoke['build'](build)
    binary = smoke['TARGET'] / 'debug' / smoke['BINARY']
    probe, _ = bundle_at(directory, binary, version, files, probe=True)
    work = directory / 'Project Files'
    work.mkdir(mode=0o700)
    smoke['walkthrough_inputs'](work)
    empty = directory / 'Empty bin'
    empty.mkdir(mode=0o700)
    smoke['run_window']([probe / 'Contents/MacOS' / binary.name, '--construct'],
                        work, directory / 'probe.txt',
                        env={'HOME': str(work), 'TMPDIR': str(work), 'PATH': str(empty)},
                        failure=smoke['TARGET'] / 'macos-bundle-failed-smoke')
    capture = runpy.run_path(str(ROOT.parent / 'grid/macos/smoke.py'))['capture']
    frames = {name: capture(work, name) for name in smoke['AUTOMATED']}
    smoke['check_constructed'](work)
    smoke['check_export'](work)
    if frames['initial'] == frames['best-rms']:
        raise ValueError('Best RMS left the rendered workbench unchanged')
    print(f'Validated {len(frames)} bundled probe frames and the file workflow.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.parse_args()
    if (sys.platform != 'darwin' or platform.machine() != 'arm64'
            or subprocess.check_output(['rustc', '--print', 'host-tuple'], cwd=ROOT,
                                       text=True).strip() != HOST):
        parser.error('Requires native Apple Silicon macOS with a graphical login and Xcode')
    print(f'macOS {platform.mac_ver()[0]}  {HOST}', flush=True)
    files = resources()
    package = tomllib.loads((ROOT / 'Cargo.toml').read_text(encoding='utf-8'))['package']
    target = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target')).resolve()
    with tempfile.TemporaryDirectory(prefix='Meridian Local Install ') as tmp:
        directory = Path(tmp).resolve()
        source, digest = link_map.release(target, HOST, package['name'], directory)
        launch_release(directory, source, package['version'], files, digest)
        exercise(directory, package['version'], files)
    print('Removed test applications. No distributable produced.')
    return Release(source, package['version'], files, digest)


if __name__ == '__main__':
    main()
