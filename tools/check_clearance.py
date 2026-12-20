"""W11. Compare the Rust separation proof with exact cubic gap minima."""

from collections import Counter
from fractions import Fraction
from math import isfinite
from pathlib import Path
import subprocess

from clearance_reference import exact_minimum, pairs


def verify(left, right, expected, reply):
    fields = reply.split()
    limit = min(left[1], right[1])
    if fields == ['clear']:
        if expected != 'clear':
            raise ValueError('accepted a crossing or touch')
        return 'clear'
    if len(fields) == 2 and fields[0] == 'conflict':
        h = float(fields[1])
        if not 0 <= h <= limit:
            raise ValueError('witness outside the overlap')
        u = Fraction(h)**2

        def height(sheet):
            z, _, r, a, b = map(Fraction, sheet)
            return z + (u / (2*r) if r else 0) + u*u*(a + u*b)

        if expected == 'clear' or height(right) > height(left):
            raise ValueError('witness has a strictly positive gap')
        return 'conflict'
    if len(fields) == 3 and fields[0] == 'unresolved':
        lo, hi = map(float, fields[1:])
        if not (0 <= lo < hi <= limit and isfinite(hi)):
            raise ValueError('unexpected unresolved range')
        return 'unresolved'
    raise ValueError(f'unrecognized response {reply!r}')


def main():
    inputs, seen = [], set()
    for label, tier, left, right in pairs():
        if (left, right) not in seen:
            inputs.append((label, tier, left, right))
            seen.add((left, right))
    request = ''.join(' '.join(map(repr, a + b)) + '\n' for _, _, a, b in inputs)
    exact, hidden = Counter(), 0
    verdicts = []
    for _, _, left, right in inputs:
        expected, _, _, minimum, axis, rim = exact_minimum(left, right)
        hidden += minimum < 0 < min(axis, rim)
        exact[expected] += 1
        verdicts.append(expected)
    if exact != {'clear': 565, 'cross': 577, 'touch': 48} or hidden != 207:
        raise ValueError(f'changed exact corpus {exact}, {hidden} hidden crossings')
    print(f'W11 checked {len(inputs)} pairs, including {hidden} hidden crossings.')
    decided = {}
    for budget in (0, 8, 256):
        replies = subprocess.run(
            ['cargo', 'run', '--quiet', '--release', '--locked', '--offline',
             '-p', 'meridian-core', '--example', 'clearance_probe', '--', str(budget)],
            cwd=Path(__file__).resolve().parents[1], input=request,
            text=True, stdout=subprocess.PIPE, check=True).stdout.splitlines()
        if len(replies) != len(inputs):
            raise ValueError('expected one reply per pair')
        observed = Counter()
        for i, ((label, tier, left, right), expected, reply) in enumerate(
                zip(inputs, verdicts, replies)):
            try:
                result = verify(left, right, expected, reply)
            except ValueError as error:
                raise ValueError(f'{label} ({expected}) {reply!r} — {error}') from error
            if i in decided and result != decided[i]:
                raise ValueError(f'{label} changed an earlier decision')
            if result != 'unresolved':
                decided[i] = result
            elif tier == 'ordinary' and budget == 256:
                raise ValueError(f'{label} unexpectedly unresolved')
            observed[result] += 1
        print(f'{budget} splits, {observed["clear"]} clear, {observed["conflict"]} conflicts, '
              f'{observed["unresolved"]} unresolved.')
    if observed['unresolved'] > 130:
        raise ValueError(f'too many unresolved pairs {observed}')


if __name__ == '__main__':
    main()
