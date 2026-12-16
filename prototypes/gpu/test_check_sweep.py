"""Synthetic transcripts exercise both hosted Mac outcomes without a device."""
import unittest

from check_sweep import HEADER, verify


ADAPTER = ('adapter=AdapterInfo { name: "Apple Paravirtual device", vendor: 0, device: 0, '
           'device_type: IntegratedGpu, driver: "", driver_info: "", backend: Metal } '
           'native_candidate=false init_and_sentinel_ms=1.000')
REASON = '(no Backends(METAL) adapter)'
FALLBACK = [HEADER, f'GPU unavailable, falling back to CPU f64 {REASON}']
DEVICE = [HEADER, ADAPTER]
for scene in ('singlet_v1', 'three_doublets_d_3deg_v1'):
    for n, chunks in [(256, 1), (4096, 1), (65536, 4), (1048576, 64)]:
        if n <= 4096:
            FALLBACK.append(f'{scene} {n} rays CPU f64 only {REASON}')
        DEVICE.append(f'{scene} {n} rays chunks={chunks} deferred=[0, 0, 1, 0, 0] '
                      f'retry_pct={100 / n:.6f} status_mismatches=0 '
                      'error_um(p50,p95,max)=0.000100000,0.001000000,0.100000000 '
                      'rms_delta_um=0.050000000 total_ms=1.000')


class Sweep(unittest.TestCase):
    def reject(self, *logs):
        for lines in logs:
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                verify('\n'.join(lines), 'Metal')

    def test_complete_device_sweep(self):
        rows = DEVICE.copy()
        # The longer train has no point or RMS limit.
        rows[-1] = rows[-1].replace('0.100000000', '9.100000000').replace('0.050', '2.050')
        for flag in ('true', 'false'):
            result = verify('\n'.join(rows).replace('false', flag), 'Metal')
            self.assertIn('2,236,928 rays with 8 CPU retries', result)

    def test_only_explicit_no_adapter_is_allowed(self):
        self.assertIn('CPU f64 fallback', verify('\n'.join(FALLBACK), 'Metal'))
        self.reject([], FALLBACK[1:], FALLBACK[:-1], FALLBACK[:1] + FALLBACK[2:],
                    FALLBACK[:-1] + [FALLBACK[2]], FALLBACK + DEVICE,
                    [line.replace(REASON, '(invalid shader)') for line in FALLBACK],
                    FALLBACK[:-1] + [FALLBACK[-1].replace(REASON, '(device lost)')])

    def test_adapter_details(self):
        name = r'仮想 \"Metal\", path\\GPU'
        result = verify('\n'.join(DEVICE).replace('Apple Paravirtual device', name), 'Metal')
        self.assertIn('Metal sweep verified', result)
        for invalid in ('backend: Vulkan, backend: Metal', 'broken', ''):
            self.reject([HEADER, ADAPTER.replace('backend: Metal', invalid)] + DEVICE[2:])

    def test_truncation_mixed_fallback_and_wrong_backend(self):
        self.reject(DEVICE[:4] + DEVICE[6:8], DEVICE[:-1], DEVICE + [DEVICE[-1]],
                    DEVICE[:-1] + [DEVICE[-2]], DEVICE[:-1] + [FALLBACK[-1]],
                    [line.replace('Metal', 'Vulkan') for line in DEVICE])

    def test_corrupt_or_inconclusive_device_results(self):
        for old, new in [('chunks=1', 'chunks=0'), ('mismatches=0', 'mismatches=1'),
                         ('0.100000000', '0.100000001'), ('0.050000000', '0.050000001'),
                         ('0.000100000', '0.002000000'), ('0.000100000', 'NaN'),
                         ('deferred=[0', 'deferred=[1'), ('0.390625', '0.000000')]:
            self.reject(DEVICE[:2] + [DEVICE[2].replace(old, new)] + DEVICE[3:])
        cpu = DEVICE[2].replace('1, 0, 0]', '256, 0, 0]').replace('0.390625', '100.000000')
        self.reject(DEVICE[:2] + [cpu] + DEVICE[3:])
