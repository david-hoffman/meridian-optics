"""Portable U95 contract. LaunchServices and Mach-O inspection need a Mac."""

from contextlib import redirect_stdout
from hashlib import sha256
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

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

        with patch.object(switch.app, 'launch', side_effect=launch), \
                patch.object(switch.app, 'inspect', return_value='11.0'), \
                patch.object(switch.app, 'resources', return_value={
                    'LICENSE': self.license, switch.NOTICE: b'standard text'}), \
                patch.object(switch.notices, 'BODY_SHA256', sha256(b'private text').hexdigest()), \
                patch('subprocess.run') as command, redirect_stdout(io.StringIO()):
            switch.rehearse(self.workspace, self.stock, self.trial)
            self.assertEqual(command.call_count, 2)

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

        def replace(folder, stock, trial):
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

        with patch.object(switch.app, 'main', side_effect=standard), \
                patch.object(switch.private_foundation, 'run', side_effect=private) as run, \
                patch.object(switch.smoke, 'TARGET', self.base / 'target'), \
                patch.object(switch.smoke, 'BINARY', 'recovery-probe'), \
                patch.object(switch, 'cross_recovery', side_effect=recover) as recovery, \
                patch.object(switch, 'rehearse', side_effect=replace), redirect_stdout(io.StringIO()):
            switch.main()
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

        def check(binary, work, long, *, reader=None):
            self.assertTrue(work.is_dir())
            self.assertEqual(work.stat().st_mode & 0o077, 0)
            source = work / 'Long singlet.json'
            self.assertEqual(source.read_bytes(), long['fixture'](long['INITIAL']))
            calls.append((binary, reader, work, long['fixture'](long['EDITED'])))
            return calls[-1][-1]

        with patch.object(switch.smoke, 'check_recovery', side_effect=check):
            switch.cross_recovery(self.base / 'recovery', stock, trial)

        self.assertEqual([(binary, reader) for binary, reader, _, _ in calls],
                         [(stock, trial), (trial, stock)])
        self.assertNotEqual(calls[0][2], calls[1][2])
        self.assertEqual(calls[0][2].parent, self.base / 'recovery')
        self.assertEqual(calls[1][2].parent, self.base / 'recovery')
        self.assertEqual(calls[0][3], calls[1][3])
        self.assertEqual((stock.read_bytes(), trial.read_bytes()), before)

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

        def inconsistent(binary, work, long, *, reader=None):
            self.assertEqual((work / 'Long singlet.json').read_bytes(),
                             long['fixture'](long['INITIAL']))
            return long['fixture'](long['EDITED']) + (b'' if binary == stock else b'changed')

        with patch.object(switch.smoke, 'check_recovery', side_effect=inconsistent):
            with self.assertRaises(ValueError):
                switch.cross_recovery(self.base / 'inconsistent', stock, trial)

        def mutating(binary, work, long, *, reader=None):
            result = long['fixture'](long['EDITED'])
            stock.write_bytes(b'mutated')
            return result

        with patch.object(switch.smoke, 'check_recovery', side_effect=mutating):
            with self.assertRaises(ValueError):
                switch.cross_recovery(self.base / 'mutated', stock, trial)


if __name__ == '__main__':
    unittest.main()
