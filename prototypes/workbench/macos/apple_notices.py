"""U83. Verify notices for the disposable U77 Apple Silicon build."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys


sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
try:
    import notices as n
    import prepare_apple as prep
finally:
    del sys.path[0]


TARGET = 'aarch64-apple-darwin'
FOUNDATION = ('objc2-foundation', '0.2.2')
BODY_SHA256 = '933668689215e8577010ff0fb4dc4882889c176fa34e2663fdb86555b2dc234c'


def packages(root):
    """Resolve only the approved target's active normal and build dependencies."""
    prep.verify(root)
    rows = prep.graph(root, TARGET)
    prep.checked('\n'.join(sorted(rows)).encode(), prep.APPLE_GRAPH, 'private Apple features')
    metadata = subprocess.check_output(
        ['cargo', 'metadata', '--format-version=1', '--locked', '--offline',
         '--filter-platform', TARGET, '--color', 'never'], cwd=root / prep.APP,
        env=dict(os.environ, CARGO_HOME=str(prep.cargo_home())))
    all_packages = json.loads(metadata)['packages']
    available = {(p['name'], p['version']): p for p in all_packages}
    if len(available) != len(all_packages):
        raise ValueError('Ambiguous Apple package identity')
    local = {(name, '0.1.0'): path.relative_to(n.ROOT) for name, path in n.LOCAL.items()}
    local[FOUNDATION] = prep.FOUNDATION
    active = {}
    for row in rows:
        name, version = row.split('\t')[0].split()
        key = name, version.removeprefix('v')
        pkg = available[key]
        if key in local:
            manifest = root / local[key] / 'Cargo.toml'
            if (pkg['source'] is not None or pkg['license'] != 'MIT'
                    or Path(pkg['manifest_path']) != manifest or manifest.resolve() != manifest):
                raise ValueError(f'Unexpected Apple source or terms for {key}')
            if key != FOUNDATION:
                continue
        elif pkg['source'] != n.REGISTRY or not pkg['license']:
            raise ValueError(f'Unexpected registry source or terms for {key}')
        active[key] = pkg
    if (len(active) != 142 or FOUNDATION not in active or ('dispatch2', '0.3.1') not in active
            or any(name == 'dispatch' for name, _ in active)):
        raise ValueError('Review private Apple package selection')
    return active


def body(root):
    """Recheck every archive and collect the actual patched Foundation files."""
    active = packages(root)
    sources = n.locked_sources()
    if sources[FOUNDATION] != prep.ARCHIVE_SHA256:
        raise ValueError('Unexpected upstream Foundation archive')
    folder = root / prep.FOUNDATION
    collected = {}
    for key, pkg in active.items():
        if key == FOUNDATION:
            files = ((path.relative_to(folder), prep.read(path))
                     for path in sorted(folder.rglob('*')) if path.is_file())
            texts, credits, assets = n.collect_files(pkg, files)
            texts['MERIDIAN-CHANGES.txt'] = prep.read(folder / 'MERIDIAN-CHANGES.txt').decode()
            credits.append(f'Meridian U77 patched tree SHA-256  {prep.FOUNDATION_SHA256}')
        else:
            texts, credits, assets = n.collect(pkg, sources[key])
        credits.append(f'Upstream archive SHA-256  {sources[key]}')
        collected[key] = texts, credits, assets
    serde = collected['serde', '1.0.230'][0]
    shared = {'mit': serde['LICENSE-MIT'], 'apache': serde['LICENSE-APACHE']}
    index = [
        'Meridian Optics workbench  •  Private Apple Silicon notices',
        'Redistribution review pending. Do not distribute this build.',
        'Review Apple SDK terms for the generated bindings and the intended distribution channel.',
        f'Target  {TARGET}', f'Normal and build dependency graph SHA-256  {prep.APPLE_GRAPH}',
        'Includes build-time tools and alternative terms where supplied.',
        'The numbered references identify original texts reproduced below.',
        '', 'Meridian Optics', prep.read(root / 'LICENSE').decode(), 'Third-party packages',
    ]
    data, _, _ = n.render(index, active, {key: ['macOS'] for key in active}, collected, shared)
    return data


def bind(binary, expected, data):
    """Bind only the bytes checked by the release link and notice reviews."""
    prep.checked(data, BODY_SHA256, 'private Apple notice body')
    prep.checked(prep.read(binary), expected, 'private Apple executable')
    return f'Executable SHA-256  {expected}\n'.encode() + data
