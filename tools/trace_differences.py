"""Compare fixed v1 ray keys without importing either optical implementation.

All CSV inputs are uncompressed ASCII bytes. The v1 files have LF endings
and no quoted fields. Signed distances in metres are observed minus expected.
"""
from collections import Counter, defaultdict
import csv
from io import StringIO
from math import hypot, isfinite, sqrt
import re


LENSES = ('crown', 'achromat')
# Each v1 prescription admits only these (status, first failed surface) pairs.
_OUTCOMES = {
    'crown': {'transmitted': ''},
    'achromat': {'transmitted': ''},
    'blocked': {'clipped': 'front'},
    'vignetted': {'clipped': 'front', 'transmitted': ''},
    'mixed': {'clipped': 'front', 'aim_trace_miss': 'front', 'transmitted': ''},
    'tir': {'total_internal_reflection': 'rear', 'transmitted': ''},
    'singular': {'aim_singular': ''},
}
CASES = tuple(_OUTCOMES)
COLUMNS = ('case', 'field', 'line', 'kind', 'ray_id', 'weight', 'target_x_m', 'target_y_m',
           'status', 'failed_surface', 'sensor_x_m', 'sensor_y_m', 'fan_y_m')
KEY = COLUMNS[:5]
QUANTITIES = ('target_x_m', 'target_y_m', 'sensor_x_m', 'sensor_y_m', 'fan_y_m')
DIFFERENCES = KEY + tuple('d_' + k for k in QUANTITIES)
LENGTH_M = 1e-12
_NUMBER = re.compile(r'-?[0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?')


def _rows(data, columns, source):
    stream = StringIO(data.decode('ascii'))
    if stream.readline() != ','.join(columns) + '\n':
        raise ValueError(f'{source} has an unexpected CSV header')
    for n, line in enumerate(stream, 2):
        values = line[:-1].split(',')
        if not line.endswith('\n') or len(values) != len(columns):
            raise ValueError(f'{source} malformed CSV row {n} near {values[:5]}')
        yield dict(zip(columns, values))


def _keys(case):
    # Enumerating the complete grid catches omissions, duplicates and
    # reordering even when the two inputs contain the same damaged keys.
    fields, lines, area = (4, 3, 512) if case in LENSES else (1, 1, 16)
    for field in range(fields):
        for line in range(lines):
            for ray in range(area + 22):
                kind = 'area' if ray < area else 'chief' if ray == area else 'fan'
                yield (case, field, line, kind, ray), 1 / area if kind == 'area' else 0


def _take(rows, key, source):
    row = next(rows, None)
    if row is None:
        raise ValueError(f'{key} missing {source} row')
    for column, value in zip(KEY, key):
        if row[column] != str(value):
            raise ValueError(f'{key} {source} {column} was {row[column]!r}')
    return row


def _number(text, key, column):
    if _NUMBER.fullmatch(text):
        value = float(text)
        # A nonzero decimal that underflows must not pass as a diagnostic zero.
        underflow = value == 0 and re.search('[1-9]', text.lower().partition('e')[0])
        if isfinite(value) and not underflow:
            return value
    raise ValueError(f'{key} invalid {column} {text!r}')


def _mirror(key, values, negative):
    # Match the same ring at azimuth -j mod 16. Reverse the 21-point fan.
    _, field, line, kind, ray = key
    if field == 0:
        negative[line, ray] = values
    elif field == 2:
        partner = ray
        if kind == 'area':
            partner = ray // 16 * 16 + (-ray) % 16
        elif kind == 'fan':
            partner = 513 + 533 - ray
        for name, value in values.items():
            sign = 1 if name.endswith('_x_m') else -1
            error = value - sign * negative[line, partner][name]
            if abs(error) > LENGTH_M:
                raise ValueError(f'{key} mirror {name} differs by {error} m')


def _stats(items):
    # First key wins a tie. hypot avoids squaring tiny residuals to zero.
    worst, key = max(items, key=lambda item: abs(item[0]))
    return dict(count=len(items), max_abs_m=abs(worst), signed_worst_m=worst,
                worst=list(key[1:]), rms_m=hypot(*(v for v, _ in items)) / sqrt(len(items)))


def _measure(reference, other, writer=None, *, case_names=CASES):
    frozen = _rows(reference, COLUMNS, 'reference')
    live = writer is not None
    source = 'observed' if live else 'differences'
    cases = {}
    for case in case_names:
        counts = Counter()
        errors = defaultdict(list)
        negative = {}
        for key, weight in _keys(case):
            ref = _take(frozen, key, 'reference')
            row = _take(other, key, source)
            status = ref['status']
            if _OUTCOMES[case].get(status) != ref['failed_surface']:
                raise ValueError(f'{key} invalid reference status or failed_surface')
            if _number(ref['weight'], key, 'reference weight') != weight:
                raise ValueError(f'{key} incorrect reference weight')
            if live:
                for column in ('status', 'failed_surface'):
                    if row[column] != ref[column]:
                        raise ValueError(f'{key} {column} {row[column]!r} expected {ref[column]!r}')
                if _number(row['weight'], key, 'weight') != weight:
                    raise ValueError(f'{key} incorrect observed weight')
            counts[status] += 1
            values = {}
            deltas = []
            for name in QUANTITIES:
                column = name if live else 'd_' + name
                needed = name.startswith('target_') or (
                    status == 'transmitted' and (name != 'fan_y_m' or key[3] == 'fan'))
                if not needed:
                    if ref[name] or row[column]:
                        raise ValueError(f'{key} expected empty {name}')
                    deltas.append('')
                    continue
                expected = _number(ref[name], key, 'reference ' + name)
                value = _number(row[column], key, column)
                delta = value - expected if live else value
                if abs(delta) > LENGTH_M:
                    raise ValueError(f'{key} {name} signed difference {delta} m exceeds ±{LENGTH_M} m')
                deltas.append(delta)
                values[name] = value if live else expected + delta
                errors[name].append((delta, key))
            if case in LENSES:
                _mirror(key, values, negative)
            if live:
                writer.writerow([*key, *deltas])
        cases[case] = dict(status_counts=dict(counts),
                           errors={name: _stats(items) for name, items in errors.items()})
    for label, rows in (('reference', frozen), (source, other)):
        extra = next(rows, None)
        if extra is not None:
            raise ValueError(f'extra {label} row {tuple(extra[k] for k in KEY)}')
    return cases


def _compare(reference, observed, case_names):
    if set(observed) != set(case_names):
        raise ValueError(f'missing or unexpected cases {sorted(set(observed) ^ set(case_names))}')
    rows = (dict(case=case, **row) for case in case_names
            for row in _rows(observed[case], COLUMNS[1:], case))
    output = StringIO()
    writer = csv.writer(output, lineterminator='\n')
    writer.writerow(DIFFERENCES)
    cases = _measure(reference, rows, writer, case_names=case_names)
    return output.getvalue().encode('ascii'), cases


def compare(reference: bytes, observed: dict[str, bytes]) -> tuple[bytes, dict]:
    """Check one CLI rays.csv per case and return differences.csv and case summaries."""
    return _compare(reference, observed, CASES)


def compare_pair(reference: bytes, observed: dict[str, bytes]) -> dict:
    """Check just the two desktop examples against a verified v1 reference."""
    header, *rows = reference.splitlines(keepends=True)
    prefixes = tuple((case + ',').encode('ascii') for case in LENSES)
    pair = header + b''.join(row for row in rows if row.startswith(prefixes))
    return _compare(pair, observed, LENSES)[1]


def summarize(reference: bytes, differences: bytes) -> dict:
    """Recompute archived counts, worst keys and RMS. Allow 4 ulps for RMS across hosts."""
    return _measure(reference, _rows(differences, DIFFERENCES, 'differences'))
