"""G07. Check exact launch records, then trace each input at two precisions."""

import argparse
import hashlib
import re
import struct
from decimal import Decimal as D
from pathlib import Path

from retry_reference import HERE, IDS, launch, prescription, trace


def bits(value):
    return struct.pack('>d', value).hex()


def number(word):
    if not re.fullmatch('[0-9a-f]{16}', word):
        raise ValueError(f'Invalid binary64 word {word!r}')
    value = D(struct.unpack('>d', bytes.fromhex(word))[0])
    if not value.is_finite():
        raise ValueError(f'Non-finite component {word}')
    return value


def fixed_launches():
    text = (HERE / 'g07-launches.txt').read_text(encoding='ascii')
    if hashlib.sha256(text.encode('ascii')).hexdigest() != (
            '14c63745902053041eb157a7397dbf63add48b079c828aa1758ac80498233ef4'):
        raise ValueError('G07 Linux launch fixture changed')
    return [line.split() for line in text.splitlines()]


def verify(lines):
    """Consume only the tagged rows from one cargo test --show-output log."""
    rows = [line.split() for line in lines if line.startswith('G07 ')]
    surfaces = list(prescription())
    seeds = fixed_launches()
    if len(rows) != len(surfaces) + 2 * len(IDS) or len(seeds) != len(IDS):
        raise ValueError('Expected ten surfaces and twelve launch pairs')
    for i, surface in enumerate(surfaces, 1):
        expected = ['plane' if v is None else bits(v) for v in surface]
        if rows[i-1] != ['G07', 'surface', str(i), *expected]:
            raise ValueError(f'Wrong prescription at S{i}')

    pairs = iter(rows[len(surfaces):])
    errors = []
    changed = []
    hits = {}
    for index, seed in zip(IDS, seeds):
        native, fixed = next(pairs), next(pairs)
        if fixed[2:9] != seed:
            raise ValueError(f'Fixed input mismatch for {index}')
        position, direction = launch(index)
        for kind, row in [('native', native), ('fixed', fixed)]:
            if len(row) != 13 or row[:3] != ['G07', kind, str(index)]:
                raise ValueError(f'Expected {kind} record for {index}')
            values = tuple(map(number, row[3:9]))
            # Keep this a comparison of the same nominal pupil sample.
            # Do not assume the two hosts use identical math libraries.
            if (max(abs(x-y) for x, y in zip(position, values[:3])) > D('1e-17')
                    or max(abs(x-y) for x, y in zip(direction, values[3:])) > D('1e-16')
                    or row[5:7] != seed[3:5] or row[8] != seed[6]):
                raise ValueError(f'Unexpected input for {kind} launch {index}')
            inputs = values[:3], values[3:]
            high, _, status = trace(index, surfaces, 100, inputs=inputs)
            low, _, other = trace(index, surfaces, 70, inputs=inputs)
            if status != other or max(abs(x-y) for x, y in zip(high, low)) > D('1e-65'):
                raise ValueError(f'Unstable reference for {index}')
            if row[9] != status or status not in ('Clipped@S10', 'transmitted'):
                raise ValueError(f'Wrong terminal state for {kind} launch {index}')
            error = max(abs(x-number(y)) for x, y in zip(high, row[10:]))
            if error > D('1e-16'):
                raise ValueError(f'Wrong terminal position for {kind} launch {index}')
            errors.append(error)
            hits[kind, index] = tuple(row[10:])

        if native[9] != fixed[9]:
            raise ValueError(f'Different outcomes for {index}')
        if native[3:9] == fixed[3:9]:
            if native[10:] != fixed[10:]:
                raise ValueError(f'Identical inputs produced different hits for {index}')
        else:
            changed.append(index)
            names = ('x', 'y', 'z', 'dx', 'dy', 'dz', 'status', 'hit_x', 'hit_y', 'hit_z')
            for field, a, b in zip(names, native[3:], fixed[3:]):
                if a != b:
                    print(f'{index} {field} native={a} fixed={b}')
    print(f'Checked {len(IDS)} pairs, different launch bits {changed}, '
          f'max coordinate error {max(errors):.4e} m')
    return hits


def compare(first, second):
    """Both logs must pass their own accuracy checks before this comparison."""
    for kind in ('native', 'fixed'):
        changed = [i for i in IDS if first[kind, i] != second[kind, i]]
        print(f'{kind} S10 hits with different bits between hosts {changed}')
        for i in changed:
            print(f'{i} first={first[kind, i]} second={second[kind, i]}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('log', type=Path)
    parser.add_argument('other', type=Path, nargs='?')
    args = parser.parse_args()
    one = verify(args.log.read_text(encoding='utf-8').splitlines())
    if args.other:
        compare(one, verify(args.other.read_text(encoding='utf-8').splitlines()))
