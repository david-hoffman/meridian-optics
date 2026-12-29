"""Portable U95 contract. LaunchServices and Mach-O inspection need a Mac."""

from contextlib import redirect_stdout
from hashlib import sha256
import io
import os
from pathlib import Path
import signal
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, call, patch

import switch_app as switch


class SwitchTest(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory(prefix='U95 fixture ')
        self.addCleanup(work.cleanup)
        self.base = Path(work.name).resolve()
        self.workspace = self.base / 'Local session'
        self.license = b'project terms'
        self.stock = self.release('stock')
        self.trial = self.release('trial')
        self.launches = []
        self.homes = set()
        self.installed = self.workspace / 'Applications' / 'Meridian Optics.app'
        self.payload = self.installed / 'Contents'
        self.mark = self.payload / 'Resources' / switch.NOTICE
        self.project = self.workspace / 'Documents' / 'singlet.json'

    def release(self, label):
        folder = self.base / label
        folder.mkdir()
        source = folder / 'meridian-workbench'
        source.write_bytes(label.encode())
        digest = sha256(source.read_bytes()).hexdigest()
        notice = (f'Executable SHA-256  {digest}\n'.encode() + b'private text'
                  if label == 'trial' else b'standard text')
        files = {'LICENSE': self.license, switch.NOTICE: notice}
        return switch.app.Release(source, '0.1.0', files, digest)

    def run_trial(self, change=None):
        def launch(directory, bundle):
            self.assertEqual(bundle, self.installed)
            self.assertTrue(directory.is_dir())
            self.assertNotIn(directory, self.homes)
            self.homes.add(directory)
            actual = (self.payload / 'MacOS/meridian-workbench').read_bytes()
            self.launches.append(actual)
            release = self.trial if len(self.launches) == 2 else self.stock
            self.assertEqual(actual, release.source.read_bytes())
            self.assertEqual(self.mark.read_bytes(), release.files[switch.NOTICE])
            if change:
                change(len(self.launches))

        drafts = {'Stock': object(), 'Private': object()}
        with patch.object(switch.app, 'launch', side_effect=launch), \
                patch.object(switch, 'scan_release') as scan, \
                patch.object(switch.app, 'inspect', return_value='11.0'), \
                patch.object(switch.app, 'resources', return_value={
                    'LICENSE': self.license, switch.NOTICE: b'standard text'}), \
                patch.object(switch.notices, 'BODY_SHA256', sha256(b'private text').hexdigest()), \
                patch('subprocess.run') as command, redirect_stdout(io.StringIO()):
            switch.rehearse(self.workspace, self.stock, self.trial, drafts)
            self.assertEqual(command.call_count, 2)
            binary = self.payload / 'MacOS/meridian-workbench'
            self.assertEqual(scan.call_args_list, [call(binary, drafts['Stock']),
                                                   call(binary, drafts['Private'])])

    def test_stock_private_stock(self):
        self.run_trial()
        self.assertEqual(self.launches, [b'stock', b'trial', b'stock'])
        self.assertEqual(self.mark.read_bytes(), b'standard text')
        self.assertEqual(self.project.read_bytes(),
                         (switch.app.ROOT.parents[1] / 'examples/singlet.json').read_bytes())

    def test_existing_workspace_and_substituted_notices(self):
        self.trial.files[switch.NOTICE] = self.stock.files[switch.NOTICE]
        with self.assertRaises(ValueError):
            self.run_trial()
        self.workspace.mkdir(exist_ok=True)
        sentinel = self.workspace / 'preserve'
        sentinel.write_bytes(b'user')
        self.trial.files[switch.NOTICE] = (f'Executable SHA-256  {self.trial.digest}\n'.encode()
                                            + b'private text')
        with self.assertRaises(FileExistsError):
            self.run_trial()
        self.assertEqual(sentinel.read_bytes(), b'user')
        self.assertFalse(self.launches)

    def test_each_exit_must_leave_both_projects_and_the_payload_intact(self):
        for stage in (1, 2, 3):
            for kind in ('quit', 'project', 'notice', 'source', 'link', 'backup'):
                if kind == 'backup' and stage != 2:
                    continue
                with self.subTest(stage=stage, kind=kind):
                    self.workspace = self.base / f'{stage}-{kind}'
                    self.installed = self.workspace / 'Applications' / 'Meridian Optics.app'
                    self.payload = self.installed / 'Contents'
                    self.mark = self.payload / 'Resources' / switch.NOTICE
                    self.project = self.workspace / 'Documents' / 'singlet.json'
                    self.launches.clear()

                    def alter(phase):
                        if phase != stage:
                            return
                        if kind == 'quit':
                            raise TimeoutError('did not quit')
                        if kind == 'link':
                            self.project.unlink()
                            self.project.symlink_to(switch.app.ROOT.parents[1] / 'examples/singlet.json')
                            return
                        paths = {'project': self.project, 'notice': self.mark, 'source': self.stock.source,
                                 'backup': self.workspace / 'Previous/Contents/Resources' / switch.NOTICE}
                        paths[kind].write_bytes(b'altered')

                    with self.assertRaises(TimeoutError if kind == 'quit' else ValueError):
                        self.run_trial(alter)
                    self.assertEqual(len(self.launches), stage)
                    self.stock.source.write_bytes(b'stock')

    def test_failed_rename_restores_prior_bundle(self):
        live, pending, backup = (self.base / p for p in ['Live', 'Next', 'Prior'])
        live.mkdir()
        (live / 'keep').write_bytes(b'old')
        with self.assertRaises(FileNotFoundError):
            switch.replace(live, pending, backup)
        self.assertEqual((live / 'keep').read_bytes(), b'old')
        self.assertFalse(backup.exists())

    def test_interruption_never_restores_an_unverified_bundle(self):
        live, backup = self.base / 'Live', self.base / 'Parked'
        live.mkdir()
        backup.symlink_to(self.base / 'missing')
        with self.assertRaises(FileExistsError):
            switch.interrupt_and_recover(live, backup, self.fail)
        self.assertTrue(live.is_dir())
        backup.unlink()
        verify = Mock(side_effect=ValueError('bad digest'))
        with self.assertRaisesRegex(ValueError, 'bad digest'):
            switch.interrupt_and_recover(live, backup, verify)
        verify.assert_called_once_with(backup)
        self.assertTrue(backup.is_dir())
        self.assertFalse(live.exists())

    def test_existing_backup_is_never_replaced(self):
        live, pending, backup = (self.base / p for p in ['Live', 'Next', 'Prior'])
        live.mkdir()
        pending.mkdir()
        backup.mkdir()
        with self.assertRaises(FileExistsError):
            switch.replace(live, pending, backup)
        self.assertTrue(all(p.is_dir() for p in (live, pending, backup)))

    def test_both_complete_pilots_precede_the_rehearsal(self):
        calls = []

        def standard():
            calls.append('standard')
            return self.stock

        def private(folder, control):
            self.assertFalse(control)
            self.assertTrue(folder.is_dir())
            calls.append('private')
            return self.trial

        drafts = object()

        def replace(folder, stock, trial, records):
            self.assertIs(records, drafts)
            self.assertIs(stock, self.stock)
            self.assertIs(trial, self.trial)
            self.assertFalse(folder.exists())
            self.assertTrue((folder.parent / 'Private').is_dir())
            calls.append('replacement')

        def recover(folder, stock_probe, trial_probe):
            self.assertEqual(folder.name, 'Recovery')
            self.assertFalse(folder.exists())
            self.assertEqual(stock_probe, self.base / 'target/debug/recovery-probe')
            self.assertEqual(trial_probe, folder.parent / 'Private/frames/debug/recovery-probe')
            self.assertTrue((folder.parent / 'Private').is_dir())
            calls.append('recovery')
            return drafts

        with patch.object(switch.app, 'main', side_effect=standard), \
                patch.object(switch.private_foundation, 'run', side_effect=private) as run, \
                patch.object(switch.smoke, 'TARGET', self.base / 'target'), \
                patch.object(switch.smoke, 'BINARY', 'recovery-probe'), \
                patch.object(switch, 'cross_recovery', side_effect=recover) as recovery, \
                patch.object(switch, 'check_monitor') as monitor, \
                patch.object(switch, 'rehearse', side_effect=replace), redirect_stdout(io.StringIO()):
            switch.main()
            monitor.assert_called_once()
            self.assertEqual(calls, ['standard', 'private', 'recovery', 'replacement'])
            recovery.assert_called_once()
            called_folder, called_stock, called_trial = recovery.call_args.args
            self.assertEqual(called_folder.name, 'Recovery')
            self.assertEqual(called_stock, self.base / 'target/debug/recovery-probe')
            self.assertEqual(called_trial,
                             called_folder.parent / 'Private/frames/debug/recovery-probe')
            self.assertFalse(run.call_args.args[0].parent.exists())
            run.side_effect = TimeoutError('private trial failed')
            calls.clear()
            recovery.reset_mock()
            with self.assertRaises(TimeoutError):
                switch.main()
            self.assertEqual(calls[-1], 'standard')
            recovery.assert_not_called()

    def recovery_fixture(self):
        stock = self.base / 'recovery-stock'
        trial = self.base / 'recovery-trial'
        stock.write_bytes(b'stock executable')
        trial.write_bytes(b'trial executable')
        stock.chmod(0o755)
        trial.chmod(0o755)
        return stock, trial

    def test_cross_recovery_checks_both_orders_in_private_workdirs(self):
        stock, trial = self.recovery_fixture()
        before = stock.read_bytes(), trial.read_bytes()
        calls = []

        def check(binary, work, long, *, reader=None, failure):
            self.assertTrue(work.is_dir())
            label = 'stock' if binary == stock else 'private'
            self.assertEqual(failure, switch.smoke.TARGET / f'macos-{label}-writer-failed-smoke')
            self.assertEqual(work.stat().st_mode & 0o077, 0)
            source = work / 'Long singlet.json'
            self.assertEqual(source.read_bytes(), long['fixture'](long['INITIAL']))
            calls.append((binary, reader, work, long['fixture'](long['EDITED'])))
            self.checkpoint(work, calls[-1][-1])
            return calls[-1][-1]

        with patch.object(switch.smoke, 'check_recovery', side_effect=check):
            records = switch.cross_recovery(self.base / 'recovery', stock, trial)

        self.assertEqual([records[key][0] for key in ('Stock', 'Private')],
                         [c[2] for c in calls])
        self.assertEqual([(binary, reader) for binary, reader, _, _ in calls],
                         [(stock, trial), (trial, stock)])
        self.assertNotEqual(calls[0][2], calls[1][2])
        self.assertEqual(calls[0][2].parent, self.base / 'recovery')
        self.assertEqual(calls[1][2].parent, self.base / 'recovery')
        self.assertEqual(calls[0][3], calls[1][3])
        self.assertEqual((stock.read_bytes(), trial.read_bytes()), before)

    def checkpoint(self, work, model):
        home = work / 'Home'
        home.mkdir(mode=0o700)
        store = home / 'Library/Application Support/meridian-optics/recovery-v1'
        store.mkdir(mode=0o700, parents=True)
        journal = store / 'meridian-1.draft'
        journal.write_bytes(b'checked by the reader')
        journal.chmod(0o600)
        (work / 'Recovered copy.json').write_bytes(model)
        return journal

    @unittest.skipUnless(sys.platform == 'darwin', 'Requires Darwin vnode notifications')
    def test_distinguish_read_from_flock_close(self):
        switch.check_monitor(self.base)

    def test_watch_rejects_stale_notifications_wrong_file_and_other_events(self):
        with patch.object(switch, 'select') as kernel, patch.object(sys, 'platform', 'darwin'):
            kernel.KQ_FILTER_VNODE, kernel.KQ_EV_ERROR, kernel.KQ_EV_EOF = -4, 0x4000, 0x8000
            # Darwin kqueue exposes control and close, without __enter__ or __exit__.
            queue = kernel.kqueue.return_value = Mock(spec_set=['control', 'close'])

            def notification(changes, limit, timeout):
                if changes or (not timeout and kind != 'stale'):
                    return []
                fd = kernel.kevent.call_args.args[0]
                return [SimpleNamespace(ident=fd + int(kind == 'other file'), filter=-4,
                                        flags=0x4000 if kind == 'error' else 0,
                                        fflags=2 if kind == 'other event' else 0x100)]

            queue.control.side_effect = notification
            kind = 'unlock'
            with switch.watch_unlock(self.stock.source) as observed:
                self.assertTrue(observed(1))
                queue.close.assert_not_called()
            queue.close.assert_called_once_with()
            for kind in ('stale', 'other file', 'other event', 'error'):
                queue.close.reset_mock()
                with self.subTest(kind=kind), self.assertRaises(RuntimeError):
                    with switch.watch_unlock(self.stock.source) as observed:
                        observed(1)
                queue.close.assert_called_once_with()

    def test_release_waits_for_matching_record_and_interrupts_only_its_child(self):
        (self.base / 'Long singlet.json').write_bytes(b'synthetic')
        journal = self.checkpoint(self.base, b'copy')
        record = self.base, switch.snapshot(self.base)
        with patch.object(switch, 'watch_unlock') as watch, patch('subprocess.Popen') as start:
            observed = watch.return_value.__enter__.return_value
            child = start.return_value.__enter__.return_value
            child.poll.return_value = None
            child.returncode = -signal.SIGKILL
            observed.return_value = False
            with self.assertRaisesRegex(RuntimeError, 'unlock'):
                switch.scan_release(self.stock.source, record)
            child.kill.assert_called_once()
            child.wait.assert_called_once_with(timeout=5)
            watch.assert_called_once_with(journal)
            start.assert_called_once_with([self.stock.source], cwd=self.base,
                                          env={'PATH': '/usr/bin:/bin',
                                               'TMPDIR': str(self.base),
                                               'HOME': str(self.base / 'Home')})
            observed.return_value = True
            child.poll.return_value = 0
            with self.assertRaises(RuntimeError):
                switch.scan_release(self.stock.source, record)
            child.poll.return_value = None
            child.returncode = 0
            with self.assertRaises(RuntimeError):
                switch.scan_release(self.stock.source, record)
            child.returncode = -signal.SIGKILL
            switch.scan_release(self.stock.source, record)
            child.kill.side_effect = lambda: journal.write_bytes(b'changed')
            with self.assertRaises(ValueError):
                switch.scan_release(self.stock.source, record)
            start.reset_mock()
            with self.assertRaises(ValueError):
                switch.scan_release(self.stock.source, record)
            start.assert_not_called()

    def test_checkpoint_must_be_unique_private_and_unlinked(self):
        (self.base / 'Long singlet.json').write_bytes(b'synthetic')
        journal = self.checkpoint(self.base, b'copy')
        for problem in ('public', 'extra', 'link', 'symlink'):
            with self.subTest(problem=problem):
                journal.chmod(0o600)
                if problem == 'public':
                    journal.chmod(0o644)
                if problem == 'extra':
                    (journal.parent / 'other').touch()
                if problem == 'link':
                    os.link(journal, self.base / 'alias')
                if problem == 'symlink':
                    journal.rename(self.base / 'other')
                    journal.symlink_to(self.base / 'other')
                with self.assertRaises(ValueError):
                    switch.snapshot(self.base)
                (journal.parent / 'other').unlink(missing_ok=True)
                (self.base / 'alias').unlink(missing_ok=True)

    def test_cross_recovery_rejects_non_executable_symlink_and_identical_inputs(self):
        stock, trial = self.recovery_fixture()
        destination = self.base / 'recovery'
        with patch.object(switch.smoke, 'check_recovery') as check:
            stock.chmod(0o644)
            with self.assertRaises(ValueError):
                switch.cross_recovery(destination, stock, trial)
            stock.chmod(0o755)
            link = self.base / 'linked executable'
            link.symlink_to(trial)
            with self.assertRaises(ValueError):
                switch.cross_recovery(destination, stock, link)
            trial.write_bytes(stock.read_bytes())
            with self.assertRaises(ValueError):
                switch.cross_recovery(destination, stock, trial)
            check.assert_not_called()

    def test_cross_recovery_rejects_mismatched_results_and_mutated_executables(self):
        stock, trial = self.recovery_fixture()

        def inconsistent(binary, work, long, *, reader=None, failure):
            self.assertEqual((work / 'Long singlet.json').read_bytes(),
                             long['fixture'](long['INITIAL']))
            model = long['fixture'](long['EDITED']) + (b'' if binary == stock else b'changed')
            self.checkpoint(work, model)
            return model

        with patch.object(switch.smoke, 'check_recovery', side_effect=inconsistent):
            with self.assertRaises(ValueError):
                switch.cross_recovery(self.base / 'inconsistent', stock, trial)

        def mutating(binary, work, long, *, reader=None, failure):
            result = long['fixture'](long['EDITED'])
            stock.write_bytes(b'mutated')
            return result

        with patch.object(switch.smoke, 'check_recovery', side_effect=mutating):
            with self.assertRaises(ValueError):
                switch.cross_recovery(self.base / 'mutated', stock, trial)


if __name__ == '__main__':
    unittest.main()
