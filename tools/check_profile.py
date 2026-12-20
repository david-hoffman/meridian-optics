"""W08–W10. Compare the Rust profile probe with an independent SI reference."""

import argparse
from collections import Counter
import math
from pathlib import Path
import re
import struct
import subprocess

from profile_reference import Case, cases, profile, stationary


ROOT = Path(__file__).resolve().parents[1]
# Explicit Numerical is acceptable only for severe cancellation in the
# two families below. More resolved points must still pass every check.
LIMITS = {'repeated-root': 25, 'series': 56}


def encode(case):
    values = (case.radius, case.k, case.x, case.y, *case.even)
    return ' '.join('-' if v is None else struct.pack('>d', v).hex() for v in values)


def decode(line):
    if line in ('InvalidInput', 'OutsideDomain', 'Numerical'):
        return line, ()
    if not re.fullmatch(r'Ok(?: [0-9a-f]{16}){4}', line):
        raise ValueError('malformed response')
    point = struct.unpack('>4d', bytes.fromhex(line[3:]))
    if not all(map(math.isfinite, point)):
        raise ValueError('nonfinite point')
    return 'Ok', point


def legacy(case, h):
    # Keep the old binary64 cap path, including intentional signed zeros
    # and 13 extreme inputs whose mathematical outputs underflow.
    r = case.radius
    if r is None:
        return 0., 0., 0., -1.
    u = h/r
    q = math.sqrt(((abs(r)-h)/abs(r))*(1+abs(u)))
    x, y = case.x/r, case.y/r
    length = math.sqrt(x*x+y*y+q*q)
    return h*u/(1+q), x/length, y/length, -q/length


def check(case, line, counts, peaks):
    status, point = decode(line)
    digits = (320, 550) if case.family in LIMITS else (110, 290)
    result = profile(case, digits[0])
    if result != profile(case, digits[1]):
        raise ValueError('reference failed to converge')
    expected, h, ref = result
    is_cap = case.radius is None or case.k == 0 and h is not None
    if expected in ('Ok', 'Numerical') and is_cap and not any(case.even):
        if status != 'Ok' or struct.pack('>4d', *point) != struct.pack('>4d', *legacy(case, h)):
            raise ValueError('legacy result changed')
        counts['legacy'] += 1
        if expected == 'Numerical':
            counts['legacy underflow'] += 1
            return

    may_decline = ((case.family == 'repeated-root' and case.x != 1 and len(case.even) >= 9)
                   or (case.family == 'series' and case.radius >= 2**16 and len(case.even) > 1))
    if expected == 'Ok' and status == 'Numerical' and may_decline:
        counts[case.family] += 1
        return
    if status != expected:
        raise ValueError(f'expected {expected}, got {status}')
    counts[status] += 1
    if status != 'Ok':
        return

    sag_error = abs(point[0] - ref[0])
    normal_error = max(abs(v-r) for v, r in zip(point[1:], ref[1:]))
    if abs(math.hypot(*point[1:])-1) > 4e-15 or point[3] > 0 or (point[3] == 0) != (ref[3] == 0):
        raise ValueError(f'invalid normal {point[1:]}')
    # W04 tolerances in the unscaled prescription. A single binary64
    # step can exceed 1 pm for the very large extrapolated profiles.
    if sag_error > max(case.scale*1e-12, 32*math.ulp(ref[0])) or normal_error > 1e-12:
        raise ValueError(f'expected {ref}, got {point}')
    if case.family == 'opposed' and sag_error > 4*math.ulp(ref[0]):
        raise ValueError(f'opposing sag terms lost precision: expected {ref[0]}, got {point[0]}')
    if case.family == 'stationary':
        if h != case.scale:
            raise ValueError('stationary fixture did not preserve the rounded height')
        for name, v, r in zip(('sag', 'Nx', 'Ny', 'Nz'), point, ref):
            steps = abs(v-r)/math.ulp(r)
            if (v > 0) != (r > 0) or (v < 0) != (r < 0) or steps > 4:
                raise ValueError(f'stationary {name}: expected {r}, got {v}')
            peaks[name] = max(peaks[name], steps)
    # Protect tiny results where a simple absolute tolerance admits zero.
    strict = case.family in ('range', 'flat', 'sum', *LIMITS)
    if strict:
        for v, r in zip(point, ref):
            if ((v == 0) != (r == 0) or (abs(r) == math.ulp(0.) and v != r)
                    or abs(v-r) > max(abs(r)*1e-12, 32*math.ulp(r))):
                raise ValueError(f'unresolved component, expected {ref}, got {point}')
    peaks['normal'] = max(peaks['normal'], normal_error)
    peaks['sag'] = max(peaks['sag'], sag_error/math.ulp(ref[0]))


def endpoints():
    # These inputs place a transverse normal component or sag just beyond
    # the range rounding to nonzero finite values. Check both sides.
    tiny = 218 * math.ulp(0.)
    for sign in (-1., 1.):
        for step in (0., 2.**-32):
            # h = 1. For a = 4 A4 the smaller transverse magnitude is
            # tiny |a| / sqrt(1 + a²(1 + tiny²)).
            a4 = sign * 0.0005733960035896539 * (1 + step)
            for x, y in ((tiny, 1.), (-1., tiny)):
                yield Case('range', None, 0., x, y, (a4,))

            # At t = 2^-1075 and 2^1024 - 2^970 respectively, |R| > (1 + K)t.
            # Thus h² + (1 + K)t² - 2|R|t has the sign of |sag| - t.
            for radius, k, h in (
                (4.8198132974030896e-287, 2.571524495757639e36, 1.4914343206594968e-305 * (1 + step)),
                (6.591561717217768e307, -1.1989435982828294, 1.7357555118069461e308 * (1 - step)),
            ):
                for x, y in ((h, 0.), (0., -h)):
                    yield Case('range', sign * radius, k, x, y)


def compare(command, inputs):
    request = ''.join(encode(c)+'\n' for c in inputs)
    output = subprocess.check_output(command, cwd=ROOT, input=request, encoding='ascii').splitlines()
    if len(inputs) != len(output):
        raise ValueError(f'got {len(inputs)} requests and {len(output)} responses')
    counts, peaks = Counter(), Counter()
    for i, (case, line) in enumerate(zip(inputs, output), 1):
        try:
            check(case, line, counts, peaks)
        except ValueError as error:
            raise ValueError(f'case {i} {case} — {error}') from error
    return counts, peaks


def run(binary):
    command = ([binary.resolve()] if binary is not None else
               ['cargo', 'run', '--quiet', '--release', '--locked', '--offline',
                '-p', 'meridian-core', '--example', 'profile_probe'])
    inputs = [*cases(), *endpoints()]
    if len(inputs) != 5484 or sum(c.family == 'opposed' for c in inputs) != 36:
        raise ValueError('expected 5484 W08/W09 cases including 36 opposed profiles')
    counts, peaks = compare(command, inputs)
    for group, limit in LIMITS.items():
        if counts[group] > limit:
            raise ValueError(f'too many unresolved {group} cases ({counts[group]})')
    print(f'W08/W09 checked {len(inputs)} cases including {counts["legacy"]} bitwise legacy controls')
    print(f'{counts["Ok"]+counts["legacy underflow"]} finite points, {counts["OutsideDomain"]} outside, '
          f'{counts["InvalidInput"]} invalid, {counts["Numerical"]} range failures, '
          f'{sum(counts[key] for key in LIMITS)} unresolved cancellations')
    print(f'Largest sag difference {peaks["sag"]:.3g} ulp, normal component {peaks["normal"]:.3g}')

    inputs = list(stationary())
    counts, peaks = compare(command, inputs)
    if counts != Counter(Ok=4320):
        raise ValueError(f'expected 4320 resolved stationary profiles, got {counts}')
    print(f'W10 checked {len(inputs)} stationary profiles. Largest differences in ulps '
          f'for sag, Nx, Ny, Nz: {peaks["sag"]:g}, {peaks["Nx"]:g}, '
          f'{peaks["Ny"]:g}, {peaks["Nz"]:g}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', nargs='?', type=Path, help='executable built from the profile_probe example')
    run(parser.parse_args().binary)
