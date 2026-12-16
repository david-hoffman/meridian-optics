"""Check a complete --software --sweep log from a successful GPU probe."""
import argparse
from math import isfinite
from pathlib import Path
import re


HEADER = ('Experimental WGSL f32 vs CPU f64, routing disabled. '
          'CPU retry order ["input", "intersection", "rim", "critical", "direction"]')
SCENES = ('singlet_v1', 'three_doublets_d_3deg_v1')
SIZES = (256, 4096, 65536, 1048576)
QUOTED = r'"(?:[^"\\]|\\.)*"'
ADAPTER = re.compile(
    r'adapter=AdapterInfo \{ '
    rf'name: {QUOTED}, vendor: [0-9]+, device: [0-9]+, '
    r'device_type: (?:Other|IntegratedGpu|DiscreteGpu|VirtualGpu|Cpu), '
    rf'driver: {QUOTED}, driver_info: {QUOTED}, '
    r'backend: (Metal|Vulkan) \} native_candidate=(?:true|false) '
    r'init_and_sentinel_ms=[0-9]+\.[0-9]{3}')
ERROR = r'([0-9]+\.[0-9]{9})'
ROW = re.compile(
    r'(\w+) ([0-9]+) rays chunks=([0-9]+) deferred=\[([0-9]+(?:, [0-9]+){4})\] '
    r'retry_pct=([0-9]+\.[0-9]{6}) status_mismatches=0 '
    rf'error_um\(p50,p95,max\)={ERROR},{ERROR},{ERROR} rms_delta_um={ERROR} '
    r'total_ms=[0-9]+\.[0-9]{3}')


def verify(log, backend):
    lines = log.splitlines()
    if len(lines) < 2 or lines[0] != HEADER:
        raise ValueError('Missing probe header or changed retry order')
    adapter, rows = lines[1], lines[2:]
    # Device::open also returns errors from shader validation and the
    # sentinel. Only an empty adapter list permits CPU-only evidence.
    reason = f'(no Backends({backend.upper()}) adapter)'
    if adapter == f'GPU unavailable, falling back to CPU f64 {reason}':
        expected = [f'{scene} {n} rays CPU f64 only {reason}'
                    for scene in SCENES for n in SIZES[:2]]
        if rows != expected:
            raise ValueError('Expected four matching CPU fallback rows')
        return f'No {backend} adapter. CPU f64 fallback verified for four small cases only.'

    device = ADAPTER.fullmatch(adapter)
    if not device or device[1] != backend:
        raise ValueError(f'Expected a {backend} adapter or explicit no-adapter fallback')
    cases = [(scene, n) for scene in SCENES for n in SIZES]
    if len(rows) != len(cases):
        raise ValueError('Expected eight device cases')
    deferred = 0
    for row, (scene, n) in zip(rows, cases):
        match = ROW.fullmatch(row)
        chunks = (n + 16383) // 16384
        if not match or match.group(1, 2, 3) != (scene, str(n), str(chunks)):
            raise ValueError(f'Wrong case, incomplete dispatch or status mismatch for {scene} {n}')
        retries = sum(map(int, match[4].split(', ')))
        if retries >= n or match[5] != f'{100 * retries / n:.6f}':
            raise ValueError(f'No definite answers or inconsistent retry counts for {scene} {n}')
        deferred += retries
        p50, p95, peak, rms = map(float, match.group(6, 7, 8, 9))
        if not (p50 <= p95 <= peak and isfinite(peak) and isfinite(rms)):
            raise ValueError(f'Invalid error statistics for {scene} {n}')
        # The Rust probe enforces these limits on unrounded values first.
        if scene == 'singlet_v1' and (peak > 0.1 or rms > 0.05):
            raise ValueError(f'Singlet error budget exceeded for {n} rays')
    rays = sum(n for _, n in cases)
    return (f'{backend} sweep verified across {rays:,} rays with {deferred:,} CPU retries. '
            'Physical hardware unverified. Routing disabled.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('backend', choices=['Metal', 'Vulkan'])
    parser.add_argument('log', type=Path)
    args = parser.parse_args()
    print(verify(args.log.read_text(encoding='utf-8'), args.backend))
