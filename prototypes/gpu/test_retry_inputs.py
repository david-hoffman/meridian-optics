"""G07. Build a paired log from the G06 archive and test corruptions."""

import contextlib
import io
import unittest

import retry_inputs as check
import retry_reference as ref


def success_log():
    lines = []
    surfaces = list(ref.prescription())
    for i, surface in enumerate(surfaces, 1):
        values = ['plane' if v is None else check.bits(v) for v in surface]
        lines.append(' '.join(['G07', 'surface', str(i), *values]))
    cpu = {}
    for line in (ref.HERE / 'g06-vulkan.txt').read_text(encoding='utf-8').splitlines():
        match = ref.ROW.fullmatch(line)
        if match:
            cpu[int(match[1])] = (match[3], [check.bits(float(x)) for x in match[4].split(', ')])
    for seed_line in check.fixed_launches():
        index, *fixed = seed_line
        index = int(index)
        status, hit = cpu[index]
        for kind in ('native', 'fixed'):
            lines.append(f'G07 {kind} {index} {" ".join(fixed)} {status} {" ".join(hit)}')
    return lines


class RetryInputs(unittest.TestCase):
    def test_sub_tolerance_change_is_reported(self):
        good = success_log()
        altered = good.copy()
        # Simulate a different last bit in both native input and output.
        fields = altered[10].split()
        for j in (3, 10):
            fields[j] = f'{int(fields[j], 16) ^ 1:016x}'
        altered[10] = ' '.join(fields)
        with contextlib.redirect_stdout(io.StringIO()) as log:
            check.compare(check.verify(good), check.verify(altered))
        self.assertIn('native S10 hits with different bits between hosts [934118]', log.getvalue())
        self.assertIn('fixed S10 hits with different bits between hosts []', log.getvalue())

    def test_reject_altered_evidence(self):
        good = success_log()
        # Surface, ID, position, non-finite direction, outcome, terminal hit.
        for row, column, new in [(0, 4, check.bits(1)), (10, 2, '999999'),
                                 (10, 3, check.bits(0)), (10, 7, check.bits(float('nan'))),
                                 (10, 9, 'Clipped@S10'), (10, 10, check.bits(0)),
                                 (11, 3, None), (11, 10, None)]:
            bad = good.copy()
            fields = bad[row].split()
            fields[column] = new or f'{int(fields[column], 16) ^ 1:016x}'
            bad[row] = ' '.join(fields)
            with self.subTest(row=row, column=column), self.assertRaises(ValueError):
                check.verify(bad)

    def test_missing_duplicate_or_reordered(self):
        good = success_log()
        for bad in (good[:-1], good + [good[-1]], good[:10] + good[10:12][::-1] + good[12:]):
            with self.assertRaises(ValueError):
                check.verify(bad)


if __name__ == '__main__':
    unittest.main()
