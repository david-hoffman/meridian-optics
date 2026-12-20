"""U55. Correlate Cargo, rustc and Apple ld for the private release pilot."""

from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import runpy
import shlex
import subprocess
import sys
import tarfile


ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
try:
    import verify_apple_inputs as inputs
finally:
    del sys.path[0]


class Invalid(ValueError):
    """Only fixed, path-free diagnostics may reach the pilot log."""


def require(valid, message):
    if not valid:
        raise Invalid(message)


def inventory(private_root=None):
    audit = runpy.run_path(str(ROOT / 'notices.py'))
    watched = {'dispatch', 'dispatch2', 'objc2-app-kit', 'objc2-foundation',
               'objc2-core-foundation', 'objc2-core-graphics'}
    if private_root is not None:
        watched.remove('dispatch')
    return {inputs.package_id(name, version, private_root): f'{name} {version}'
            for name, version in audit['locked_sources']() if name in watched}


def unique(entries):
    obj = dict(entries)
    require(len(obj) == len(entries), 'Duplicate Cargo field')
    return obj


def libraries(stream, binary, *, private_root=None):
    """Use this release's Cargo IDs and filenames, including fresh dependencies."""
    require(binary.is_file() and not binary.is_symlink()
            and binary.parent.parts[-2:] == (inputs.TARGET, 'release')
            and (binary.parent / 'deps').resolve() == binary.parent / 'deps',
            'Expected the native release executable and Cargo directory')
    project = ROOT if private_root is None else private_root / inputs.prep.APP
    pending = inventory(private_root)
    found = {}
    owners = Counter()
    app = done = False
    for line in stream.splitlines():
        event = json.loads(line, object_pairs_hook=unique)
        kind = event['reason']
        require(not done, 'Unexpected output after build completion')
        if kind == 'build-finished':
            require(event['success'] is True, 'Failed release build')
            done = True
        elif kind == 'compiler-artifact':
            # Unrelated targets must not also claim a reviewed output.
            require(isinstance(event['filenames'], list), 'Malformed Cargo filenames')
            owners.update(map(Path, event['filenames']))
            target = event['target']
            name = target['name']
            require(isinstance(name, str) and name, 'Malformed Cargo target')
            if name == binary.name:
                require(not app and event['fresh'] is False and target['kind'] == ['bin']
                        and event['executable'] == str(binary)
                        and event['manifest_path'] == str(project / 'Cargo.toml'),
                        'Expected one fresh application link')
                app = True
            elif name in ('dispatch', 'dispatch2') or (
                    name.startswith('objc2_') and name != 'objc2_encode'):
                label = pending.pop(event['package_id'], None)
                outputs = list(map(Path, event['filenames']))
                lib, = [p for p in outputs if p.suffix == '.rlib']
                require(list(map(str, outputs)) == event['filenames']
                        and label and name == label.split()[0].replace('-', '_')
                        and target['kind'] == ['lib'] and lib.parent == binary.parent / 'deps'
                        and len(outputs) == 2 and lib.with_suffix('.rmeta') in outputs
                        and re.fullmatch(f'lib{name}-[0-9a-f]{{16}}', lib.stem)
                        and lib.is_file() and not lib.is_symlink() and lib.stat().st_size
                        and str(lib) not in found,
                        'Unrecognized or ambiguous release archive')
                found[str(lib)] = label
            else:
                continue
            require(inputs.release_profile(event['profile']), 'Unexpected Cargo release profile')
        else:
            require(kind in ('compiler-message', 'build-script-executed'), 'Unknown Cargo event')
    require(done and app and not pending and len(found) == (8 if private_root is None else 7),
            'Incomplete release artifacts')
    files = [Path(path).with_suffix(suffix) for path in found for suffix in ('.rlib', '.rmeta')]
    require(all(owners[p] == 1 for p in [binary, *files]), 'Ambiguous Cargo artifact ownership')
    for path in files:
        inputs.regular(path)
    stats = [path.stat() for path in files]
    require(len({(s.st_dev, s.st_ino) for s in stats}) == len(files),
            'Expected distinct Cargo release archives and metadata')
    return found


def release_inputs(stream, binary, libs, *, private_root=None):
    # Reuse the very same compiler-artifact messages, including cached libraries.
    records = inputs.predictions(inputs.TARGET)
    if private_root is not None:
        checked = inputs.compare(records, stream, private_root / inputs.prep.APP, binary.parent,
                                 release=True, private_root=private_root)
        require(len(checked) == 7 and checked == libs, 'Private binding inventory mismatch')
        return ('U77 private release ' + inputs.summary(inputs.TARGET, records)
                + f'\nFoundation 0.2.2 modified tree SHA-256 {inputs.prep.FOUNDATION_SHA256}')
    checked = inputs.compare(records, stream, ROOT, binary.parent, release=True)
    # The original dispatch 0.2.0 crate has no generated bindings.
    require(len(libs) == 8 and len(checked) == 7 and checked == {
        path: label for path, label in libs.items() if label != 'dispatch 0.2.0'
    }, 'Generated inputs and linked package inventory differ')
    return 'U70 release ' + inputs.summary(inputs.TARGET, records)


def digests(binary, libs):
    return {path: sha256(path.read_bytes()).hexdigest() for path in (binary, *map(Path, libs))}


def report(raw, args, log, binary, libs, *, expected=None, private=False):
    # rustc prints its driver command for this link only. Never execute it.
    # Apple targets clear mobile deployment variables before invoking clang.
    prefix = args[:args.index('/usr/bin/clang')]
    if prefix[:1] == ['env']:
        prefix = prefix[1:]
        while prefix[:1] == ['-u']:
            require(re.fullmatch(r'[A-Z_]+', prefix[1]), 'Invalid link environment')
            prefix = prefix[2:]
    require(all(re.fullmatch(r'[A-Z_][A-Z_0-9]*=.*', arg) for arg in prefix),
            'Unexpected linker driver')
    output_path = args[args.index('-o') + 1]
    linked = Path(output_path)
    flag = args.index('-map')
    require(args.count('-o') == args.count('-map') == 1 and args.count('/usr/bin/clang') == 1
            and args[flag - 1:flag + 3] == ['-Xlinker', '-map', '-Xlinker', str(log)],
            'Unexpected private link or map arguments')
    require(str(linked) == output_path and linked.parent == binary.parent / 'deps'
            and re.fullmatch(r'meridian_workbench-[0-9a-f]{16}', linked.name),
            'Unexpected workbench linker output path')
    require(not linked.is_symlink() and not binary.is_symlink()
            and linked.is_file() and binary.is_file(),
            'Expected regular release files')
    # Cargo copies on macOS to avoid a Gatekeeper race. Require the
    # complete bytes to match for both the copy and hard-link fallback.
    executable = binary.read_bytes()
    require(executable and linked.read_bytes() == executable,
            'Release executable differs from linker output')
    # Symbols can contain non-UTF8 literal data. Use only the file index.
    lines = raw.decode(errors='surrogateescape').split('\n')
    require(lines[:3] == [f'# Path: {linked}', '# Arch: arm64', '# Object files:']
            and lines[-1] == '', 'Invalid arm64 map header or incomplete file')
    try:
        sections = lines.index('# Sections:')
        symbols = lines.index('# Symbols:')
        dead = lines.index('# Dead Stripped Symbols:')
    except ValueError:
        raise Invalid('Missing linker map table') from None
    require(sections > 4 and symbols > sections + 2 and dead > symbols + 2
            and lines[sections + 1].split() == '# Address Size Segment Section'.split()
            and lines[symbols + 1].split() == '# Address Size File Name'.split()
            and lines[dead + 1].split() == '# Size File Name'.split(),
            'Invalid linker map tables')
    number = r'0x[0-9a-fA-F]{1,16}'
    for line in lines[sections + 2:symbols]:
        require(re.fullmatch(rf'{number}\s+{number}\s+\S+\s+\S+', line), 'Invalid section row')

    objects, members, application = {}, {}, set()
    watched = tuple(Path(p).stem.rsplit('-', 1)[0] + '-' for p in libs)
    if private:
        # Keep the original Rust dispatch archive on the watch list even
        # though it must be absent from Cargo's seven private libraries.
        watched += ('libdispatch-',)
        require(len(libs) == 7 and all(path in args for path in libs)
                and 'dispatch 0.2.0' not in libs.values(), 'Incomplete private linker inputs')

    def audited(path):
        # Cargo normally includes a hash. An additional bare .rlib must
        # never be mistaken for an unrelated linker input in U77.
        name = Path(path).name
        return name.startswith(watched) or (private and name.removesuffix('.rlib') + '-' in watched)

    for arg in args:
        if audited(arg):
            require(arg in libs and args.count(arg) == 1, 'Ambiguous release linker input')
    for line in lines[3:sections]:
        row = re.fullmatch(r'\[\s*([0-9]+)\]\s+(.+)', line)
        require(row and int(row[1]) not in objects, 'Invalid object index')
        text = row[2]
        require((int(row[1]) == 0) == (text == 'linker synthesized'),
                'Invalid linker-synthesized object')
        owner = None
        if text.startswith(f'{linked}.'):
            require(text.endswith('.rcgu.o') and args.count(text) == 1 and text not in application,
                    'Unexpected workbench object')
            application.add(text)
            owner = 'application'
        elif audited(text.rsplit('.rlib', 1)[0]):
            # Apple ld may include an archive member ordinal before the name.
            member = re.fullmatch(r'(.+\.rlib)(?:\[[0-9]+\])?\(([^/()]+\.o)\)', text)
            require(member and member[1] in libs and member[1] in args,
                    'Archive member does not match a release linker input')
            owner = member[1]
            if owner not in members:
                members[owner] = command('xcrun', 'ar', '-t', owner).decode().splitlines()
            require(members[owner].count(member[2]) == 1, 'Missing or ambiguous archive member')
            members[owner].remove(member[2])
        objects[int(row[1])] = owner

    def counts(rows, prefix):
        pattern = re.compile(rf'{prefix}\s+{number}\s+\[\s*([0-9]+)\]\s+.+')
        totals = Counter()
        for line in rows:
            if not line:
                continue
            match = pattern.fullmatch(line)
            require(match and int(match[1]) in objects, 'Invalid linker symbol row or file index')
            totals[objects[int(match[1])]] += 1
        return totals

    live = counts(lines[symbols + 2:dead], number)
    stripped = counts(lines[dead + 2:], '<<dead>>')
    require(live['application'] and stripped and members,
            'Missing workbench code, audited archives or dead-strip evidence')
    if private:
        require(any(libs[p] == 'objc2-foundation 0.2.2' for p in members),
                'Missing private Foundation linker object')
    entries = Counter(objects.values())
    hashes = {binary: sha256(executable).hexdigest()}
    output = [f'U55 binary SHA-256 {hashes[binary]}',
              f'Link map SHA-256 {sha256(raw).hexdigest()}']
    for path, label in sorted(libs.items(), key=lambda item: item[1]):
        status = 'yes' if path in args else 'unknown'
        hashes[Path(path)] = sha256(Path(path).read_bytes()).hexdigest()
        output.append(f'{label}  input={status}  objects={entries[path]}  live={live[path]}  '
                      f'dead={stripped[path]}  rlib SHA-256 {hashes[Path(path)]}')
    require(expected is None or hashes == expected, 'Release artifact changed during input checks')
    output.append('Zero rows leave attribution unknown. Redistribution review remains pending.')
    return '\n'.join(output)


def command(*args, cwd=ROOT):
    env = None if cwd == ROOT else dict(os.environ, CARGO_HOME=str(inputs.prep.cargo_home()))
    return subprocess.check_output(args, cwd=cwd, stderr=subprocess.PIPE, env=env)


def versions(binary):
    def version(pattern, *args):
        match = re.search(pattern, command(*args).decode(), re.MULTILINE)
        require(match, 'Unrecognized release tool version')
        return match[1]
    rust = version(r'^rustc ([\d.]+) ', 'rustc', '--version')
    cargo = version(r'^cargo ([\d.]+) ', 'cargo', '--version')
    xcode = version(r'^Xcode ([\d.]+)$', 'xcodebuild', '-version')
    clang = version(r'^Apple clang version ([\d.]+) ', '/usr/bin/clang', '--version')
    loads = command('xcrun', 'otool', '-l', binary).decode()
    sdk, = re.findall(r'^\s*sdk ([\d.]+)$', loads, re.MULTILINE)
    ld, = re.findall(r'^\s*tool (?:3|LD|ld)\s+version ([\d.]+)$', loads, re.MULTILINE)
    return f'rustc {rust}  Cargo {cargo}  Xcode {xcode}  clang {clang}  SDK {sdk}  ld {ld}'


def release(target, host, name, directory, *, private_root=None):
    # A unique map path forces the binary to relink and leaves dependencies reusable.
    log, driver = directory / 'release.map', directory / 'link-args'
    binary = target / host / 'release' / name
    try:
        require(host == inputs.TARGET and name == inputs.APP, 'Expected the Apple Silicon workbench')
        require(all(not p.exists() and not p.is_symlink() for p in (log, driver)),
                'Expected a new private map directory')
        private = private_root is not None
        options = {}
        if private:
            require(private_root.resolve() == private_root and directory.resolve() == directory
                    and directory.is_dir() and target.resolve() == target
                    and (not target.exists() or not any(target.iterdir())),
                    'Use canonical private sources, map directory and fresh target')
            require(sys.platform == 'darwin' and inputs.platform.machine() == 'arm64'
                    and command('rustc', '--print', 'host-tuple').decode().strip() == host,
                    'Expected a native Apple Silicon release')
            inputs.prep.verify(private_root)
            options['cwd'] = private_root / inputs.prep.APP
        stream = command('cargo', 'rustc', '--locked', '--offline', '--release',
                         '--target', host, '--target-dir', target, '--bin', name,
                         '--message-format=json', '--', f'--print=link-args={driver}',
                         '-C', 'linker=/usr/bin/clang', '-C', 'link-arg=-Xlinker',
                         '-C', 'link-arg=-map', '-C', 'link-arg=-Xlinker', '-C', f'link-arg={log}',
                         **options)
        require(all(p.is_file() and not p.is_symlink() for p in (log, driver)),
                'Missing private link records')
        raw, args = log.read_bytes(), driver.read_bytes()
        libs = libraries(stream, binary, private_root=private_root)
        expected = digests(binary, libs)
        sources = release_inputs(stream, binary, libs, private_root=private_root)
        tools = versions(binary)
        if private:
            inputs.prep.verify(private_root)
        summary = report(raw, shlex.split(args.decode()), log, binary, libs,
                         expected=expected, private=private)
        require(raw == inputs.prep.read(log) and args == inputs.prep.read(driver),
                'Link records changed during verification')
        print(tools, sources, summary, sep='\n', flush=True)
        if private:
            foundation, = (Path(p) for p, label in libs.items() if label == 'objc2-foundation 0.2.2')
            return binary, expected[binary], foundation
        return binary, expected[binary]
    except (Invalid, inputs.Drift) as error:
        raise SystemExit(str(error)) from None
    except (OSError, ValueError, KeyError, IndexError, TypeError, RuntimeError, tarfile.TarError,
            subprocess.CalledProcessError):
        raise SystemExit('Could not verify the private release link. Review Cargo and Xcode.') from None
