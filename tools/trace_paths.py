"""I16 test-only comparisons at each launch and physical surface.

Position differences are signed observed minus expected in metres. Direction
differences are dimensionless unit-vector components. A terminal hit has no
outgoing vector. An unresolved aim has no physical launch or hit.
"""
from collections import Counter, defaultdict
import csv
from io import StringIO
from math import cos, hypot, isfinite, radians, sin, sqrt, tan
import os
from pathlib import Path
import re
import subprocess
import sys

from achromat_reference import LINES, reference_v1, surfaces, trace
from trace_reference import COLUMNS, CONTROLS, rows


ROOT = Path(__file__).resolve().parents[1]
POSITION_M = 1e-12
DIRECTION = 1e-12
KEY = COLUMNS[:5]
HEADER = KEY + ('node', 'status', 'failed_surface', 'x_m', 'y_m', 'z_m', 'dx', 'dy', 'dz')
RESIDUALS = HEADER[:8] + tuple('d_' + name for name in HEADER[8:])
NUMBER = re.compile(r'-?[0-9]+(?:\.[0-9]+)?(?:e[+-]?[0-9]+)?')


def collect(directory):
    """Run only the opt-in integration test on seven prescribed case files."""
    directory = Path(directory).resolve(strict=True)
    output = directory / 'observed-paths.csv'
    if output.exists() or output.is_symlink():
        raise FileExistsError(output)
    subprocess.run(['cargo', 'test', '--locked', '--offline', '-p', 'meridian-project',
                    '--test', 'trace_paths', '--', '--ignored', '--exact', 'collect_paths'],
                   env=dict(os.environ, MERIDIAN_PATH_PROBE=str(directory)),
                   cwd=ROOT, check=True, stdout=sys.stderr)
    if not output.is_file() or output.is_symlink():
        raise FileNotFoundError(output)
    return output


def _lens_nodes(ref, ray, x, y):
    """Trace successive prefixes of the independently constructed lens."""
    crown = ray['case'] == 'crown'
    design = ref['singlet' if crown else 'achromat']
    theta = radians(design['fields'][int(ray['field'])]['angle_deg'])
    incoming = (0, sin(theta), cos(theta))
    yield 'launch', 'launched', '', (x, y - tan(theta), -1), incoming
    yield 'aperture', 'transmitted', '', (x, y, 0), incoming

    line = tuple(LINES)[int(ray['line'])]
    lens = surfaces(design['radii_mm'], ref['indices_bk7_f2'][line])
    names = ('front', 'rear') if crown else ('front', 'cement', 'rear')
    for n, name in enumerate(names, 1):
        a, b, z, u, v = trace(lens[:n], x, y, theta)
        norm = hypot(u, v, 1)
        yield name, 'transmitted', '', (a, b, z), (u/norm, v/norm, 1/norm)


def _nodes(ref, ray):
    """Expected positions in mm. Never continue through a physical failure."""
    case = ray['case']
    x, y = (1000 * float(ray[k]) for k in ('target_x_m', 'target_y_m'))
    if case not in CONTROLS:
        yield from _lens_nodes(ref, ray, x, y)
    elif ray['status'].startswith('aim_'):
        yield 'aim', ray['status'], ray['failed_surface'], None, None
    elif case == 'tir':
        yield 'launch', 'launched', '', (x, y, -1), (0, 0, 1)
        yield 'front', 'transmitted', '', (x, y, 0), (0, 0, 1)
        # Rear sphere centered at the origin. Apply vector Snell to its
        # outward unit normal (x, y, z)/10 for the transition from 1.5 to air.
        z = sqrt(100 - x*x - y*y)
        k = 1 - 1.5**2 * (1 - (z/10)**2)
        if k < 0:
            yield 'rear', 'total_internal_reflection', 'rear', (x, y, z), None
        else:
            t = (sqrt(k) - 1.5*z/10)/10
            yield 'rear', 'transmitted', '', (x, y, z), (t*x, t*y, 1.5 + t*z)
    else:
        theta = radians(CONTROLS[case])
        incoming = (0, sin(theta), cos(theta))
        yield 'launch', 'launched', '', (x, y - 11*tan(theta), -1), incoming
        front_y = y - 10*tan(theta)
        z = 5 - sqrt(25 - x*x - y*y) if case == 'mixed' else 0
        if hypot(x, front_y) > 4:
            yield 'front', 'clipped', 'front', (x, front_y, z), None
        else:
            yield 'front', 'transmitted', '', (x, front_y, z), incoming
            yield 'rear', 'transmitted', '', (x, y, 10), incoming


def _number(text, key, name):
    if NUMBER.fullmatch(text):
        value = float(text)
        underflow = value == 0 and re.search('[1-9]', text.partition('e')[0])
        if isfinite(value) and not underflow:
            return value
    raise ValueError(f'{key} invalid {name} {text!r}')


def _match(archived, ray, key):
    if archived is None or len(archived) != len(COLUMNS):
        raise ValueError(f'{key} missing or malformed reference ray')
    for column, text in zip(COLUMNS, archived):
        expected = ray[column]
        if column.endswith('_m') and expected:
            if abs(_number(text, key, column) - float(expected)) <= POSITION_M:
                continue
        elif text == expected:
            continue
        raise ValueError(f'{key} inconsistent reference {column}')


def _vector(group, key, name, values, coords, limit, historical):
    if values is None:
        if any(coords):
            raise ValueError(f'{key} expected absent {name}')
        return ['', '', '']
    stats = group.setdefault(name, {'errors': []})
    vector = []
    for axis, expected, text in zip('xyz', values, coords):
        value = _number(text, key, name)
        delta = value if historical else value - expected
        if not isfinite(delta) or abs(delta) > limit:
            raise ValueError(f'{key} {name} {axis} difference {delta} exceeds ±{limit}')
        vector.append(delta)
        if abs(delta) > stats.get('max_abs', -1):
            _, field, line, kind, ray_id, _ = key
            stats.update(max_abs=abs(delta), signed_worst=delta,
                         worst=[int(field), int(line), kind, int(ray_id), axis])
    stats['errors'].extend(vector)
    return vector


def _measure(ref, rays, frozen, records, historical, writer):
    nodes = defaultdict(dict)
    omitted = Counter()
    solved = hits = terminal = 0
    for ray in rays:
        key = tuple(ray[k] for k in KEY)
        _match(next(frozen, None), ray, key)
        for node, status, failed, position, direction in _nodes(ref, ray):
            node_key = (*key, node)
            row = next(records, None)
            if (row is None or len(row) != len(HEADER)
                    or tuple(row[:8]) != (*node_key, status, failed)):
                raise ValueError(f'{node_key} expected {status} at {failed!r}, got {row and row[:8]}')
            group = nodes[ray['case']].setdefault(node, {'status_counts': Counter()})
            group['status_counts'][status] += 1
            if node == 'aim':
                omitted[status] += 1
            elif node == 'launch':
                solved += 1
            else:
                hits += 1
                terminal += direction is None
            metres = None if position is None else tuple(v/1000 for v in position)
            dp = _vector(group, node_key, 'position_m', metres, row[8:11], POSITION_M, historical)
            du = _vector(group, node_key, 'direction', direction, row[11:], DIRECTION, historical)
            if writer is not None:
                writer.writerow(row[:8] + dp + du)
    if next(frozen, None) is not None or next(records, None) is not None:
        raise ValueError('extra reference or path row')

    for groups in nodes.values():
        for group in groups.values():
            group['status_counts'] = dict(group['status_counts'])
            for name in ('position_m', 'direction'):
                if name in group:
                    stats = group[name]
                    errors = stats.pop('errors')
                    stats.update(components=len(errors), rms=hypot(*errors)/sqrt(len(errors)))
    return dict(format='meridian-independent-paths-1', position_tolerance_m=POSITION_M,
                direction_tolerance=DIRECTION, solved=solved, surface_hits=hits,
                terminal_hits=terminal, omitted=dict(omitted), nodes=dict(nodes))


def _records(source, header):
    # All fields have fixed vocabularies or decimal values. No quoting is used.
    if source.readline() != ','.join(header) + '\n':
        raise ValueError('unexpected reference or path header')
    for n, line in enumerate(source, 2):
        if not line.endswith('\n'):
            raise ValueError(f'incomplete CSV line {n}')
        yield line[:-1].split(',')


def _read(reference_csv, path_csv, *, historical=False, writer=None):
    with Path(reference_csv).open(encoding='ascii', newline='') as src, \
            Path(path_csv).open(encoding='ascii', newline='') as result:
        frozen = _records(src, COLUMNS)
        records = _records(result, RESIDUALS if historical else HEADER)
        return _measure(reference_v1(), rows(), frozen, records, historical, writer)


def check(reference_csv, observed_csv, residuals=None):
    """Check live paths, optionally preserving signed errors in a new file."""
    if residuals is None:
        return _read(reference_csv, observed_csv)
    destination = Path(residuals)
    if destination.exists() or destination.is_symlink():
        raise FileExistsError(destination)
    # Complete all numerical and structural checks before creating the output.
    data = StringIO()
    writer = csv.writer(data, lineterminator='\n')
    writer.writerow(RESIDUALS)
    report = _read(reference_csv, observed_csv, writer=writer)
    with destination.open('x', encoding='ascii', newline='') as target:
        target.write(data.getvalue())
    return report


def replay(reference_csv, residuals):
    """Revalidate historical errors and recompute the path summary without Rust."""
    return _read(reference_csv, residuals, historical=True)
