"""W13. Compare the first eligible polynomial contact with a Sturm-Tarski oracle."""
from collections import Counter
from math import inf, ldexp, nextafter
from pathlib import Path
from random import Random
from struct import pack
import subprocess

from asphere_reference import reference

ROOT = Path(__file__).resolve().parents[1]


def fixtures():
    # W04. Both outer crossings are incident. Then start past the first one.
    yield None, 0., .25, -.0625, 0., 0., -.0625, 0., 2., .5
    yield None, 0., .25, -.0625, 0., .5, .0625, 0., 1.5, .375
    # The W04 axial and skew examples in SI, with 3 mm of axial advance.
    yield .02, -1., 1e5, -8e8, .003, .004, -.001, 0., 0., .003
    yield -.03, .5, 3e3, -1e7, .003, .004, -.003, .00015, -.00009, .003
    # Linear, constant, repeated and tiny roots.
    yield 1., -2., 0., 0., 0., 0., -1., 1., 0., 1.
    yield 1., -2., 0., 0., 0., 0., -.5, 1., 0., 1.
    yield None, 0., 5., -2., 0., 0., -5., 2., 0., 16.
    yield None, 0., 1., 0., 0., 0., -3., 1., 0., 4.
    yield None, 0., 1., 0., 0., 0., -nextafter(0., 1.), 0., 0., 2.
    for z in (nextafter(-.1875, -inf), -.1875, nextafter(-.1875, inf)):
        yield None, 0., 1., 0., 0., 0., z, 0., 1., .5
    for scale in (-120, 0, 120):
        def length(x):
            return ldexp(x, scale)
        for sign in (-1., 1.):
            for a4, a6 in ((0., 0.), (.0625, -1/256), (-.0625, 1/256)):
                # At height 3 a sphere of radius ±5 has base sag ±1.
                for end in (0., sign, 12.):
                    shift = 81*a4 + 729*a6
                    yield (length(5*sign), 0., ldexp(a4, -3*scale), ldexp(a6, -5*scale),
                           length(3.), 0., length(shift-12), 0., 0., length(12+end))
        # With both coefficients nonzero this meridional case exercises degree 12.
        yield (length(1.25), 0., ldexp(.5, -3*scale), ldexp(.25, -5*scale),
               length(2.), 0., length(.25), length(-2.), 0., length(2.))
    rng = Random(13004)
    for i in range(480):
        def sample():
            return rng.randint(-32, 32)/16
        radius = (None, -2., .5, 3., -1.)[i % 5]
        k = (-2., -1., 0., .5, 3.)[(i//5) % 5]
        x, y, z, dx, dy, a4, a6 = (sample() for _ in range(7))
        yield radius, k, a4/16, a6/64, x, y, z, dx, dy, rng.randint(1, 64)/16


def skew_cases():
    # Matched units at three scales with full-precision skew launches.
    rng = Random(13013)
    for i in range(192):
        power = (-90, 0, 90)[i % 3]

        def scaled(order=1):
            return ldexp(rng.uniform(-2., 2.), power*order)

        radius = None if i % 7 == 0 else scaled()
        yield (radius, rng.uniform(-2., 2.), scaled(-3), scaled(-5),
               scaled(), scaled(), scaled(), scaled(), scaled(), abs(scaled()))


def hard_cases():
    # A tangent or a nearly tangent pair inside one binary64 bracket.
    for a6 in (-2.**-256, 0., 2.**-256):
        yield None, 0., 1., a6, 0., 0., -3., 3., 0., 12.
    # A sheet boundary and its neighbors. The last case is an axial rim tangent.
    for z in (nextafter(-.25, -inf), -.25, nextafter(-.25, inf)):
        yield 2., 3., .5, -.25, 2., 0., z, -3., 0., 3.
    yield 2., 3., .5, -.25, 1., 0., -.25, 0., 0., 3.


def bits(x):
    return int.from_bytes(pack('>d', x), 'big')


def probe(cases, budgets):
    rows = []
    for limit in budgets:
        for case in cases:
            values = ' '.join('plane' if x is None else repr(x) for x in case)
            rows.append(f'{limit} {values}\n')
    output = subprocess.run(['cargo', 'run', '--quiet', '--offline', '--release', '--locked',
                             '-p', 'meridian-core', '--example', 'asphere_probe'],
                            input=''.join(rows), text=True, stdout=subprocess.PIPE,
                            cwd=ROOT, check=True).stdout.splitlines()
    if len(rows) != len(output):
        raise ValueError('Expected one response per segment and budget')
    for index, row in enumerate(output):
        try:
            kind, lo, hi, count = row.split()
            yield kind, int(lo, 16), int(hi, 16), int(count)
        except ValueError as error:
            raise ValueError(f'Invalid response at row {index + 1}: {row}') from error


def reachable(lo, hi, used):
    """A pending interval must be reachable by that many ordered splits."""
    a, b = 0, bits(1.)
    if not a <= lo < hi <= b:
        return False
    for depth in range(used + 1):
        if (a, b) == (lo, hi):
            # The leftmost branch cannot have visited an earlier interval.
            return lo != 0 or depth == used
        mid = b - (1 << 52) if not a and b > bits(1/256) else (a + b) // 2
        if hi <= mid:
            b = mid
        elif lo >= mid:
            a = mid
        else:
            return False
    return False


def check(cases, budgets, results):
    decisions = set()
    leftmost = [0] * len(cases)
    exact = []
    for r, k, a4, a6, *ray in cases:
        kind, lo, hi = reference(r, k, a4, a6, ray[:3], ray[3:])
        exact.append((kind, bits(lo), bits(hi)))
    difficult = set(hard_cases())
    for limit in budgets:
        outcomes = Counter()
        pending = Counter()
        for i, expected in enumerate(exact):
            row = next(results, None)
            if row is None:
                raise ValueError(f'Missing result for case {i} at {limit}')
            kind, lo, hi, used = row
            if kind == 'unresolved':
                if not (0 <= used <= limit and reachable(lo, hi, used)
                        and (used == limit or hi == lo + 1)):
                    raise ValueError(f'Invalid unresolved interval for case {i} at {limit}')
                if (i in decisions or lo < leftmost[i]
                        or (expected[0] != 'miss' and lo >= expected[2])):
                    raise ValueError(f'Lost earlier contact or proof for case {i} at {limit}')
                leftmost[i] = lo
                if limit == budgets[-1]:
                    # All ordinary fixtures must resolve. Each difficult
                    # case has a contact or limiting event near 1/3.
                    if cases[i] not in difficult or (lo, hi) != (bits(1/3), bits(1/3)+1):
                        raise ValueError(f'Unexpected remaining interval for case {i}')
                    pending[expected[0]] += 1
            else:
                if (kind, lo, hi) != expected or used:
                    raise ValueError(f'Case {i} {cases[i]} returned {kind,lo,hi,used}, expected {expected}')
                decisions.add(i)
            outcomes[kind] += 1
        print(f'W13 at {limit} splits checked {len(cases)} segments. '
              f'{outcomes["incident"]} incident, {outcomes["grazing"]} grazing, '
              f'{outcomes["miss"]} misses, {outcomes["unresolved"]} unresolved.')
        if pending:
            print(f'Exact results for unresolved cases include {pending["incident"]} incident, '
                  f'{pending["grazing"]} grazing and {pending["miss"]} misses.')
    if next(results, None) is not None:
        raise ValueError('Unexpected extra result')


if __name__ == '__main__':
    cases = list(fixtures()) + list(hard_cases())
    if len(set(cases)) != len(cases):
        raise ValueError('Repeated asphere case')
    budgets = (0, 16, 256)
    check(cases, budgets, probe(cases, budgets))
    skew = list(skew_cases())
    if len(set(cases + skew)) != len(cases) + len(skew):
        raise ValueError('Repeated skew case')
    check(skew, budgets[1:], probe(skew, budgets[1:]))
