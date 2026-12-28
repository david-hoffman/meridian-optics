"""U103, U106, U109 and U112. Negative controls for the native probe reports."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

from smoke import (AUTOMATED, ROOT, check_detector, check_history_report, check_readback,
                   check_project_path_copies, check_project_path_report, keep_completed,
                   run_reader, run_window)


MERIDIAN = runpy.run_path(str(ROOT.parents[1] / 'tools/long_prescription.py'))['meridian']
# Observed Linux 1280 × 820 report. Other layouts produce different gaps.
REPORT = """U106 preview 48.584360554699536 13.421241990668
U106 escape 49.152542372881356 39.262813488362
U106 preview 48.811633281972263 18.514224677837
U106 commit 48.811633281972263 18.514224677837
U106 undo 49.152542372881356 39.262813488362"""


class DetectorReport(unittest.TestCase):
    def test_observed_motion(self):
        with redirect_stdout(StringIO()):
            check_detector(REPORT, MERIDIAN)

    def test_incomplete_or_duplicate_states(self):
        for text in (REPORT.split('\n', 1)[1], REPORT + '\n' + REPORT):
            with self.assertRaisesRegex(RuntimeError, 'detector events'):
                check_detector(text, MERIDIAN)

    def test_previous_result_mislabeled_as_current(self):
        with self.assertRaisesRegex(RuntimeError, 'RMS differs at commit'):
            check_detector(REPORT.replace('18.514224677837\nU106 undo',
                                          '39.262813488362\nU106 undo'), MERIDIAN)

    def test_commit_does_not_match_the_preview(self):
        # Each optical result remains right for its own gap.
        rows = REPORT.splitlines()
        rows[3] = rows[0].replace('preview', 'commit')
        with self.assertRaisesRegex(RuntimeError, 'matching commit'):
            check_detector('\n'.join(rows), MERIDIAN)

    def test_mixed_layouts(self):
        # First preview from the short window. Its RMS is correct, but
        # the two displacements cannot come from the same fitted layout.
        rows = REPORT.splitlines()
        rows[0] = 'U106 preview 48.088712585647315 39.896176033754'
        with self.assertRaisesRegex(RuntimeError, 'layout scale'):
            check_detector('\n'.join(rows), MERIDIAN)


class RecoveryReport(unittest.TestCase):
    state = ('U103 restore phase=timeout frame=87 pass=91 target=490.50,271.00 button=490.50,271.00'
             ' action=enabled modal=true visible=true loading=false error=false discard=false'
             ' recovered=false current=true rms=false rear=false')
    noisy = ('private.json\nU109 shutdown=returned\n' + state + '\n' + state + ' private\n'
             + state.replace('490.50,271.00', '../private') + '\n'
             + state.replace('enabled', 'private') + '\n')

    def test_success_logs_click_and_ready_without_creating_failure_directory(self):
        click = self.state.replace('timeout', 'release').replace('enabled', 'clicked')
        ready = ('U103 restore phase=ready frame=90 pass=94 target=490.50,271.00 button=none'
                 ' action=absent modal=false visible=false loading=false error=false discard=false'
                 ' recovered=true current=true rms=true rear=true')
        stdout = f'{click}\nprivate.json\n{ready}\nU103 draft recovered\nWorkbench probe complete\n'
        result = subprocess.CompletedProcess('reader', 0, stdout)
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()) as console:
            output = Path(tmp) / 'failed'
            verify = Mock()
            with patch('subprocess.run', return_value=result):
                run_reader('probe', Path(tmp), {}, verify, report='', failure=output)
            verify.assert_called_once_with()
            self.assertEqual(console.getvalue().splitlines(), [click, ready])
            self.assertFalse(output.exists())

    def test_launch_and_file_failures_exclude_paths_and_propagate(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()) as console:
            work = Path(tmp)
            verify = Mock(side_effect=RuntimeError('private.json'))
            with patch('subprocess.run', side_effect=OSError('private.json')), self.assertRaises(OSError):
                run_reader('probe', work, {}, verify, report='', failure=work / 'launch')
            verify.assert_not_called()
            self.assertEqual((work / 'launch/recovery.txt').read_text(), 'U103 reader launch failed\n')
            stdout = self.noisy + 'U103 draft recovered\nWorkbench probe complete\n'
            result = subprocess.CompletedProcess('reader', 0, stdout)
            with patch('subprocess.run', return_value=result), self.assertRaisesRegex(RuntimeError, 'private'):
                run_reader('probe', work, {}, verify, report='', failure=work / 'files')
            self.assertEqual((work / 'files/recovery.txt').read_text(),
                             'U103 reader file check failed\n' + self.state + '\n')
            self.assertNotIn('private', console.getvalue())

    def test_reader_failure_after_twelve_good_reads(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()) as console:
            work = Path(tmp)
            output = work / 'failed'
            report = []
            for i, name in enumerate(AUTOMATED, 1):
                report.append(f'U109 readback {name} frame={i} size=160 × 100 pass={i}')
                report.append(f'U109 {name} masthead=1000/1000 required>800')
                (work / f'{name}-160-100.rgb').write_bytes(bytes((20, 41, 63)) * 16000)
            report = '\n'.join(report) + '\n'
            (work / 'private.draft').write_bytes(b'private')
            failure = subprocess.CalledProcessError(101, 'reader', output=self.noisy)
            with patch('subprocess.run', side_effect=failure) as run, self.assertRaises(
                    subprocess.CalledProcessError) as caught:
                run_reader('probe', work, {}, self.fail, report=report, failure=output)
            self.assertIs(caught.exception, failure)
            run.assert_called_once_with(['probe', '--restore-checkpoint'], cwd=work, env={},
                                        stdout=subprocess.PIPE, text=True, timeout=45, check=True)
            self.assertEqual({p.name for p in output.iterdir()},
                             {'readback.txt', 'recovery.txt', *(f'{name}.png' for name in AUTOMATED)})
            self.assertEqual((output / 'readback.txt').read_text(), report)
            self.assertEqual((output / 'recovery.txt').read_text(), 'U103 reader failed\n' + self.state + '\n')
            self.assertIn(self.state, console.getvalue())
            self.assertNotIn('private', console.getvalue())

    def test_cross_reader_timeout_and_early_exit_preserve_first_failure(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()), redirect_stderr(StringIO()):
            work = Path(tmp)
            output = work / 'failed'
            timeout = subprocess.TimeoutExpired('reader', 45, output=self.noisy.encode() + b'\xff')
            with patch('subprocess.run', side_effect=timeout), self.assertRaises(subprocess.TimeoutExpired):
                run_reader('probe', work, {}, self.fail, report='', failure=output)
            self.assertEqual(list(output.iterdir()), [output / 'recovery.txt'])
            first = (output / 'recovery.txt').read_text()
            self.assertEqual(first, 'U103 reader timeout\n' + self.state + '\n')
            partial = subprocess.CompletedProcess('reader', 0, 'U103 draft recovered\n')
            with patch('subprocess.run', return_value=partial), self.assertRaisesRegex(RuntimeError, 'reopen'):
                run_reader('probe', work, {}, self.fail, report='', failure=output)
            self.assertEqual((output / 'recovery.txt').read_text(), first)


class ReadbackReport(unittest.TestCase):
    first = """U109 requesting initial at step 0
U109 GL read=1 size=160x100 framebuffer=0 buffer=0x405 before=0x0 after=0x0 result=other
U109 initial step=0 frame=0->2 pass=0->2 elapsed=87.2ms
U109 readback initial frame=1 size=160 × 100 pass=1
U109 initial masthead=1000/1000 required>800"""
    failed = """U109 requesting best-rms at step 2
U109 GL read=2 size=160x100 framebuffer=0 buffer=0x405 before=0x0 after=0x0 result=unchanged-A5
U109 readback best-rms frame=5 size=160 × 100 pass=6
U109 best-rms masthead=0/1000 required>800"""

    def test_failure_keeps_only_completed_frames_and_readback_lines(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
            work = Path(tmp)
            output = work / 'failed'
            rgb = bytes((20, 41, 63)) * 16000
            (work / 'initial-160-100.rgb').write_bytes(rgb)
            (work / 'unrelated-160-100.rgb').write_bytes(rgb)
            (work / 'private.json').write_text('private')
            report = self.first + '\n' + self.failed + '\n'
            keep_completed(work, report + 'U109 private.json\nU109 requesting ../path at step 1\n', output)
            self.assertEqual({f.name for f in output.iterdir()}, {'readback.txt', 'initial.png'})
            self.assertEqual((output / 'readback.txt').read_text(), report)
            png = runpy.run_path(str(ROOT.parent / 'grid/macos/smoke.py'))['png']
            self.assertEqual((output / 'initial.png').read_bytes(), png(rgb, 160, 100))
            with redirect_stderr(StringIO()):
                keep_completed(work, self.first, output)
            self.assertEqual((output / 'readback.txt').read_text(), report)

    def test_paired_study_failure_retains_the_eight_preceding_images(self):
        # U109 requests in the Mac private Foundation job 156876830076.
        steps = [(0, 'initial'), (2, 'best-rms'), (4, 'undo'), (6, 'dark'),
                 (8, 'narrow'), (43, 'constructed'), (46, 'lens-study'), (86, 'study')]
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
            work = Path(tmp)
            output = work / 'target/private-foundation-failed-smoke'
            report = []
            for step, name in steps:
                report.append(f'U109 requesting {name} at step {step}')
                report.append(f'U109 readback {name} frame={step+1} size=160 × 100 pass={step+1}')
                report.append(f'U109 {name} masthead=1000/1000 required>800')
                (work / f'{name}-160-100.rgb').write_bytes(bytes((20, 41, 63)) * 16000)
            report.append(self.failed.replace('best-rms', 'paired-study'))
            keep_completed(work, '\n'.join(report), output)
            self.assertEqual({p.stem for p in output.glob('*.png')}, {name for _, name in steps})
            self.assertIn('paired-study masthead=0', (output / 'readback.txt').read_text())

    def test_window_failure_keeps_original_exception_and_excludes_manual_mode(self):
        for action, error in [('exit(0)', RuntimeError), ('exit(7)', subprocess.CalledProcessError),
                              ('import time; time.sleep(10)', subprocess.TimeoutExpired)]:
            with self.subTest(action=action), tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
                work = Path(tmp)
                command = [sys.executable, '-c', f'print({self.first!r}, flush=True); {action}']
                with self.assertRaises(error):
                    run_window(command, work, work / 'probe.txt', failure=work / 'failed', timeout=2)
                self.assertEqual((work / 'failed/readback.txt').read_text().strip(), self.first)
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
            work = Path(tmp)
            with self.assertRaises(RuntimeError):
                run_window([sys.executable, '-c', f'print({self.first!r})'], work, work / 'log', failure=None)
            self.assertEqual(list(work.iterdir()), [work / 'log'])

    def test_timeout_after_last_capture_still_fails_and_keeps_close_progress(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
            work = Path(tmp)
            (work / 'initial-160-100.rgb').write_bytes(bytes((20, 41, 63)) * 16000)
            expected = self.first + '\nWorkbench probe complete\nU109 shutdown=close-requested\n'
            report = expected + 'U109 shutdown=/private/path'
            command = [sys.executable, '-c', f'import time; print({report!r}, flush=True); time.sleep(10)']
            output = work / 'failed'
            with self.assertRaises(subprocess.TimeoutExpired):
                run_window(command, work, work / 'probe.txt', frames=('initial',), failure=output, timeout=2)
            self.assertEqual((output / 'readback.txt').read_text(), expected)
            self.assertTrue((output / 'initial.png').is_file())

    def test_no_frame_on_partial_write_or_untrusted_file(self):
        for mode in ('short', 'symlink', 'hardlink', 'duplicate', 'failed'):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
                work = Path(tmp)
                source = work / 'source'
                source.write_bytes(bytes(48000))
                frame = work / 'initial-160-100.rgb'
                report = self.first
                if mode == 'symlink':
                    frame.symlink_to(source)
                elif mode == 'hardlink':
                    frame.hardlink_to(source)
                else:
                    frame.write_bytes(bytes(47999 if mode == 'short' else 48000))
                    if mode == 'duplicate':
                        report += '\n' + self.first
                    elif mode == 'failed':
                        report = self.failed.replace('best-rms', 'initial')
                keep_completed(work, report, work / 'failed')
                self.assertEqual([f.name for f in (work / 'failed').iterdir()], ['readback.txt'])

    def test_consumed_error_cannot_pass_with_clear_read_flags(self):
        line = 'U109 GL consumed next=1 site=painting error=0x500'
        report = line + '\n' + self.first
        with self.assertRaisesRegex(RuntimeError, 'painting'):
            check_readback(report, 1)
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
            work = Path(tmp)
            output = work / 'failed'
            keep_completed(work, '\n'.join((line, line.replace('painting', 'private_filename'),
                                             line + ' /private/path')), output)
            self.assertEqual((output / 'readback.txt').read_text(), line + '\n')

    def test_each_requested_read_has_one_ordered_result(self):
        row = 'U109 GL read={} size=1024x642 framebuffer=0 buffer=0x405 before=0x0 after=0x0 result=other'
        first, second = row.format(1), row.format(2)
        good = first + '\n' + second
        check_readback(good, 2)
        for bad in (first, good + '\n' + second, second + '\n' + first,
                    good.replace('read=2', 'read=1'), good.replace('other', 'unchanged-A5'),
                    good.replace('other', 'all-zero'), good.replace('before=0x0', 'before=0x501'),
                    good.replace('after=0x0', 'after=0x502')):
            with self.subTest(bad=bad), self.assertRaises(RuntimeError):
                check_readback(bad, 2)


class HistoryReport(unittest.TestCase):
    # Expected sequence for the Linux control at 1,280 × 820.
    report = """U112 lens=2 row=2 id=s3 plot=1
U112 Linux control Command-Z down and up
U112 lens=3 row=2 id=rear plot=1
U112 Linux control Shift-Command-Z down and up
U112 lens=4 row=3 id=rear plot=1
U112 Linux control Command-Z down and up
U112 lens=5 row=2 id=rear plot=1
U112 settled lens=5 plot=5 rays=2048 rms_um=39.263
Workbench probe complete"""

    def test_history_report_rejects_wrong_backend_or_missing_key(self):
        check_history_report(self.report, 'Linux control')
        with self.assertRaises(RuntimeError):
            check_history_report(self.report, 'AppKit')
        with self.assertRaises(RuntimeError):
            check_history_report(self.report.replace('Shift-', ''), 'Linux control')

    def test_history_report_rejects_stale_or_incomplete_results(self):
        changes = [('row=3', 'row=2'), ('plot=1', 'plot=2'), ('plot=5', 'plot=1'),
                   ('39.263', '95.249'), ('Workbench probe complete', ''),
                   ('U112 lens=4', 'U112 unexpected\nU112 lens=4')]
        for before, after in changes:
            with self.subTest(before=before), self.assertRaises(RuntimeError):
                check_history_report(self.report.replace(before, after), 'Linux control')


class ProjectPathReport(unittest.TestCase):
    def report(self, backend, statuses=('local', 'local', 'local', 'local')):
        return '\n'.join([
            f'U122 {backend} source shown {statuses[0]}',
            f'U122 {backend} source resumed {statuses[1]}',
            f'U122 {backend} collision rejected',
            f'U122 {backend} copy shown {statuses[2]}',
            f'U122 {backend} copy resumed {statuses[3]}',
        ])

    def test_report_accepts_local_and_independent_appkit_statuses(self):
        check_project_path_report(self.report('Linux control'), 'Linux control')
        check_project_path_report(self.report(
            'AppKit', ('focused', 'not-key', 'not-key', 'focused')), 'AppKit')

    def test_report_rejects_wrong_backend_missing_duplicate_stale_and_order(self):
        valid = self.report('Linux control').splitlines()
        cases = [
            ('\n'.join(valid), 'AppKit'),
            ('\n'.join(valid[:-1]), 'Linux control'),
            ('\n'.join(valid + [valid[-1]]), 'Linux control'),
            ('\n'.join(valid[:1] + ['U122 Linux control source resumed focused'] + valid[2:]),
             'Linux control'),
            ('\n'.join([valid[1], valid[0], *valid[2:]]), 'Linux control'),
            ('\n'.join(valid).replace('collision rejected', 'collision accepted'), 'Linux control'),
            (self.report('AppKit', ('local', 'focused', 'focused', 'not-key')), 'AppKit'),
        ]
        for report, backend in cases:
            with self.subTest(report=report, backend=backend), self.assertRaises(RuntimeError):
                check_project_path_report(report, backend)

    def test_copy_files_are_regular_distinct_and_byte_exact(self):
        import os

        with tempfile.TemporaryDirectory() as temporary:
            work = Path(temporary)
            (work / 'Set 2').mkdir()
            reference = work / 'Long copy.json'
            first = work / 'Lens光学.json'
            second = work / 'Set 2' / 'Lens光学.json'
            for path in (reference, first, second):
                path.write_bytes(b'{"gap": 48.93712567890123}')
            check_project_path_copies(work)

            second.write_bytes(b'{"gap": 48.93712567890124}')
            with self.assertRaisesRegex(RuntimeError, 'bytes differ'):
                check_project_path_copies(work)
            second.unlink()
            os.link(reference, second)
            with self.assertRaisesRegex(RuntimeError, 'distinct files'):
                check_project_path_copies(work)
            second.unlink()
            second.symlink_to(first)
            with self.assertRaisesRegex(RuntimeError, 'regular, non-symlink'):
                check_project_path_copies(work)


if __name__ == '__main__':
    unittest.main()
