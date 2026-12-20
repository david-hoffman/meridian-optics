"""I16. Check the saved v1 evidence or measure an independent candidate.

Use --record NEW_DIRECTORY on a clean source checkout only. Never revise
a published baseline in place. All Cargo work after fetch is offline.
"""
import argparse
import gzip
import hashlib
import json
import math
from pathlib import Path
import platform
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

import trace_differences as differences
import trace_paths as paths
import trace_reference as reference

ROOT = Path(__file__).resolve().parents[1]
V1 = ROOT / 'data' / 'validation' / 'v1'
SCHEMA = 'meridian-ray-evidence-1'
SOURCES = ('Cargo.lock', 'data/glass/records.csv', 'examples/crown.json',
           'examples/achromat.json', 'tools/achromat_reference.py',
           'tools/trace_reference.py', 'tools/trace_differences.py',
           'tools/trace_paths.py', 'tools/trace_evidence.py',
           'crates/meridian-project/tests/trace_paths.rs')


def digest(data):
    return hashlib.sha256(data).hexdigest()


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def build():
    messages = command('cargo', 'build', '--locked', '--offline', '-p',
                       'meridian-cli', '--message-format=json')
    binaries = [m['executable'] for m in map(json.loads, messages.splitlines())
                if m.get('executable') and m['target']['name'] == 'meridian']
    if len(binaries) != 1:
        raise ValueError('expected one meridian executable')
    return Path(binaries[0])


def observe(work, expected, residuals=None):
    binary = build()
    rows = {}
    for case in differences.CASES:
        source = work / (case + '.json')
        if case in differences.LENSES:
            shutil.copyfile(ROOT / 'examples' / source.name, source)
        destination = work / case
        subprocess.run([binary, 'analyze', source, '--out', destination],
                       cwd=ROOT, stdout=subprocess.DEVNULL, check=True)
        rows[case] = (destination / 'rays.csv').read_bytes()
    delta, cases = differences.compare(expected.read_bytes(), rows)
    nodes = paths.check(expected, paths.collect(work), residuals)
    if (nodes['solved'], nodes['surface_hits'], nodes['terminal_hits']) != (12952, 45062, 74):
        raise ValueError('incomplete physical path coverage')
    return delta, dict(
        cases=cases, paths=nodes,
        cli_sha256=digest(binary.read_bytes()),
        observations_sha256={k: digest(v) for k, v in rows.items()},
        paths_sha256=digest((work / 'observed-paths.csv').read_bytes()),
    )


def replay(saved, actual, key='cases'):
    """Require identical structure, worst keys, signs and counts."""
    if isinstance(saved, dict) and isinstance(actual, dict):
        if saved.keys() != actual.keys():
            raise ValueError(f'{key} summary fields differ')
        for name in saved:
            replay(saved[name], actual[name], key + '.' + name)
    elif isinstance(saved, list) and isinstance(actual, list):
        if len(saved) != len(actual):
            raise ValueError(f'{key} summary key length differs')
        for i, (left, right) in enumerate(zip(saved, actual)):
            replay(left, right, f'{key}[{i}]')
    elif key.endswith(('.rms_m', '.rms')) and isinstance(actual, float) and isinstance(saved, float):
        if not abs(saved - actual) <= 4 * math.ulp(actual):
            raise ValueError(f'{key} archived RMS disagrees')
    elif type(saved) is not type(actual) or saved != actual:
        raise ValueError(f'{key} archived value disagrees')


def provenance(manifest):
    # Historical host and executable hashes describe the recording run.
    # A current host cannot be expected to reproduce its compiler output.
    if not re.fullmatch('[0-9a-f]{40}', manifest['revision']):
        raise ValueError('invalid source revision')
    host = manifest['host']
    for key in ('system', 'machine', 'python', 'rustc', 'cargo'):
        if not isinstance(host[key], str) or not host[key].strip():
            raise ValueError(f'missing recording host {key}')
    if host['cli_profile'] != 'dev' or host['path_profile'] != 'test':
        raise ValueError('unknown measurement profile')
    hashes = [manifest['cli_sha256'], manifest['paths_sha256']]
    groups = {
        'source_sha256': SOURCES,
        'observations_sha256': differences.CASES,
        'controls_sha256': [case + '.json' for case in reference.CONTROLS],
        'uncompressed_sha256': ['reference.csv', 'differences.csv', 'paths.csv'],
    }
    for name, keys in groups.items():
        if set(manifest[name]) != set(keys):
            raise ValueError(f'unexpected keys in {name}')
        hashes.extend(manifest[name].values())
    if not all(re.fullmatch('[0-9a-f]{64}', h) for h in hashes):
        raise ValueError('invalid SHA-256 digest')


def manifest_json(text):
    def unique(entries):
        obj = dict(entries)
        if len(obj) != len(entries):
            raise ValueError('duplicate manifest key')
        return obj

    def finite(token):
        value = float(token)
        if not math.isfinite(value):
            raise ValueError('non-finite manifest value')
        return value

    return json.loads(text, object_pairs_hook=unique, parse_constant=finite, parse_float=finite)


def verify(directory, work):
    manifest = manifest_json((directory / 'manifest.json').read_text(encoding='utf-8'))
    provenance(manifest)
    if (manifest['format'] != SCHEMA or manifest['length_tolerance_m'] != differences.LENGTH_M
            or manifest['paths']['position_tolerance_m'] != paths.POSITION_M
            or manifest['paths']['direction_tolerance'] != paths.DIRECTION):
        raise ValueError('unexpected archive format or tolerances')
    for name in ('data/glass/records.csv', 'examples/crown.json', 'examples/achromat.json'):
        if digest((ROOT / name).read_bytes()) != manifest['source_sha256'][name]:
            raise ValueError(f'{name} differs from the archived case')
    for case in reference.CONTROLS:
        name = case + '.json'
        content = (directory / name).read_bytes()
        if (digest(content) != manifest['controls_sha256'][name]
                or content != (work / name).read_bytes()):
            raise ValueError(f'{name} differs from the archived control')

    def table(name):
        content = gzip.decompress((directory / (name + '.gz')).read_bytes())
        if digest(content) != manifest['uncompressed_sha256'][name]:
            raise ValueError(f'{name} archive hash mismatch')
        return content
    frozen = table('reference.csv')
    replay(manifest['cases'], differences.summarize(frozen, table('differences.csv')))
    expected = work / 'archived.csv'
    expected.write_bytes(frozen)
    residuals = work / 'archived-paths.csv'
    residuals.write_bytes(table('paths.csv'))
    replay(manifest['paths'], paths.replay(expected, residuals), 'paths')
    # Check both current implementations against the archived ray keys.
    # Path validation re-derives the nominal geometry and every reference row.
    _, live = observe(work, expected)
    return live


def record(directory, work, revision):
    # Freeze before executing the CLI. The observed coordinates never
    # enter the reference generator or the control prescriptions.
    expected = work / 'reference.csv'
    residuals = work / 'paths.csv'
    delta, measured = observe(work, expected, residuals)
    tables = {'reference.csv': expected.read_bytes(), 'differences.csv': delta,
              'paths.csv': residuals.read_bytes()}
    replay(measured['paths'], paths.replay(expected, residuals), 'paths')
    replay(measured['cases'], differences.summarize(tables['reference.csv'], delta))
    controls = {case + '.json': (work / (case + '.json')).read_bytes()
                for case in reference.CONTROLS}
    report = dict(
        format=SCHEMA, revision=revision, length_tolerance_m=differences.LENGTH_M,
        host=dict(system=platform.system(), machine=platform.machine(),
                  python=platform.python_version(), rustc=command('rustc', '--version'),
                  cargo=command('cargo', '--version'), cli_profile='dev', path_profile='test'),
        source_sha256={k: digest((ROOT / k).read_bytes()) for k in SOURCES},
        controls_sha256={k: digest(v) for k, v in controls.items()},
        uncompressed_sha256={k: digest(v) for k, v in tables.items()}, **measured)
    provenance(report)
    encoded = json.dumps(report, sort_keys=True, indent=2, allow_nan=False) + '\n'
    directory.mkdir()
    for name, content in controls.items():
        with (directory / name).open('xb') as out:
            out.write(content)
    for name, content in tables.items():
        with (directory / (name + '.gz')).open('xb') as out:
            out.write(gzip.compress(content, compresslevel=9, mtime=0))
    with (directory / 'manifest.json').open('x', encoding='utf-8', newline='') as out:
        out.write(encoded)
    return measured


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--record', type=Path, metavar='NEW_DIRECTORY')
    args = parser.parse_args()
    if args.record is not None:
        if args.record.exists() or args.record.is_symlink():
            parser.error('choose a new directory')
        if command('git', 'status', '--porcelain', '--untracked-files=normal'):
            parser.error('record evidence from a clean committed checkout')
        revision = command('git', 'rev-parse', 'HEAD')
    with TemporaryDirectory() as tmp:
        work = Path(tmp).resolve(strict=True) / 'independent'
        reference.freeze(work)
        result = (record(args.record, work, revision) if args.record is not None
                  else verify(V1, work))
        peak = max(m['max_abs_m'] for c in result['cases'].values() for m in c['errors'].values())
        print(f"Verified 13,006 ray records and {result['paths']['surface_hits']:,} surface hits."
              f" Largest stop, detector or fan difference {peak:.4g} m.")


if __name__ == '__main__':
    main()
