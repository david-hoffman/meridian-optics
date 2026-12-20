"""U77 runner contract. No real Cargo build, macOS frameworks or display required."""

from contextlib import redirect_stderr, redirect_stdout
from hashlib import sha256
import io
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import private_foundation as pilot


HOST = 'aarch64-apple-darwin'
NAME = 'meridian-workbench'
PNG = b'\x89PNG\r\n\x1a\n'  # smoke.py does the pixel checks
SUCCESS = b'U77 Foundation main/worker reentry, bound drop and run-loop stop passed\n'


class PrivateFoundation(unittest.TestCase):
    def trial(self, *, control=False, issue=''):
        temp = tempfile.TemporaryDirectory(prefix='private trial ')
        self.addCleanup(temp.cleanup)
        base = Path(temp.name).resolve()
        checkout, work, external = base / 'checkout', base / 'work', base / 'control'
        root = work / 'source'
        work.mkdir()
        project = root / pilot.prep.APP
        project.mkdir(parents=True)
        probe = checkout / pilot.MAC / 'foundation_probe.rs'
        probe.parent.mkdir(parents=True)
        probe.write_bytes(pilot.PROBE.read_bytes())
        for path in (pilot.MAC / 'smoke.py', pilot.MAC / 'probe.rs', pilot.MAC / 'launcher.rs',
                     pilot.MAC / 'panels.m', Path('prototypes/grid/macos/smoke.py'),
                     Path('tools/long_prescription.py')):
            (checkout / path).parent.mkdir(parents=True, exist_ok=True)
            (checkout / path).write_bytes(b'fixture')
        release = work / 'build' / HOST / 'release'
        binary = release / NAME
        lib = release / 'deps/libobjc2_foundation-0123456789abcdef.rlib'
        test = work / 'check-thread'
        inventory = b'private notice fixture\n'
        notice = work / 'PRIVATE-NOTICES.txt'
        expected_notice = f"Executable SHA-256  {sha256(b'app').hexdigest()}\n".encode() + inventory
        self.evidence = checkout / pilot.prep.APP / 'target/private-foundation-smoke'
        self.log = io.StringIO()

        def link(target, host, name, maps, *, private_root):
            self.assertFalse(control)
            self.assertEqual((target, host, name), (work / 'build', HOST, NAME))
            self.assertEqual((private_root, maps), (root, work / 'records'))
            lib.parent.mkdir(parents=True)
            lib.write_bytes(b'foundation release')
            binary.write_bytes(b'app')
            if issue == 'debug library':
                return binary, pilot.digest(binary), work / 'frames/debug/deps' / lib.name
            if issue == 'debug binary':
                return work / 'frames/debug' / NAME, pilot.digest(binary), lib
            digest = sha256(b'app').hexdigest()
            if issue == 'binary digest':
                binary.write_bytes(b'changed')
            return binary, digest, lib

        calls = []

        def command(args, *, cwd, check, **kwargs):
            self.assertTrue(check)
            if args[0] == 'rustc':
                calls.append('compile')
                self.assertEqual(cwd, project)
                self.assertEqual([a for a in args if str(a).startswith('-Cpanic=')],
                                 ['-Cpanic=unwind'])
                self.assertEqual(args[args.index('--target') + 1], HOST)
                self.assertEqual(args[args.index('--extern') + 1], f'objc2_foundation={lib}')
                self.assertEqual(args[args.index('-L') + 1], f'dependency={lib.parent}')
                self.assertEqual(args[-3:], [probe, '-o', test])
                test.write_bytes(b'executable')
                if issue == 'library':
                    lib.write_bytes(b'swapped')
                if issue == 'source':
                    probe.write_bytes(b'changed')
                return
            if args == [test]:
                calls.append('callback')
                self.assertEqual(cwd, work)
                self.assertEqual(kwargs['stdout'], subprocess.PIPE)
                self.assertTrue(0 < kwargs['timeout'] <= 15)
                if issue == 'hang':
                    raise subprocess.TimeoutExpired(args, kwargs['timeout'], output=SUCCESS)
                if issue == 'abort':
                    raise subprocess.CalledProcessError(1, args, output=SUCCESS)
                if issue == 'probe executable':
                    test.write_bytes(b'replaced')
                stdout = {'empty': b'', 'short': SUCCESS[:-1], 'extra': SUCCESS * 2}.get(issue, SUCCESS)
                return subprocess.CompletedProcess(args, 0, stdout)
            calls.append('render')
            if control:
                self.assertFalse(notice.exists())
            else:
                self.assertEqual(notice.read_bytes(), expected_notice)
                if issue == 'late notice':
                    notice.write_bytes(b'changed')
            self.assertEqual(cwd, project)
            expected = [sys.executable, '-B', root / pilot.MAC / 'smoke.py']
            self.assertEqual(args, expected + (['--linux-control'] if control else []))
            env = kwargs['env']
            target = Path(env['CARGO_TARGET_DIR'])
            self.assertEqual(target, external if control else work / 'frames')
            self.assertEqual(env['CARGO_NET_OFFLINE'], 'true')
            self.assertEqual(env['RUSTUP_TOOLCHAIN'], '1.90.0')
            self.assertEqual(env['CARGO_HOME'], str(Path('relative cache').resolve()))
            output = target / ('linux-control' if control else 'macos-smoke')
            output.mkdir(parents=True)
            for frame in pilot.FRAMES:
                if issue == 'missing' and frame == 'study':
                    continue
                data = b'' if issue == 'invalid' and frame == 'undo' else PNG + frame.encode()
                (output / f'{frame}.png').write_bytes(data)
            if issue == 'late library':
                lib.write_bytes(b'replaced')
            if issue == 'late binary':
                binary.write_bytes(b'replaced')

        with patch.object(pilot.prep, 'ROOT', checkout), patch.object(pilot, 'PROBE', probe), \
                patch.object(pilot.prep, 'prepare', return_value=root) as prepare, \
                patch.object(pilot.prep, 'verify') as verify, \
                patch.object(pilot.apple_notices, 'body', return_value=inventory) as body, \
                patch.object(pilot.apple_notices, 'BODY_SHA256', sha256(inventory).hexdigest()), \
                patch.object(pilot.link_map, 'release', side_effect=link), \
                patch.object(subprocess, 'run', side_effect=command), \
                patch.dict(os.environ, CARGO_TARGET_DIR=str(external), CARGO_HOME='relative cache',
                           RUSTUP_TOOLCHAIN='override'), redirect_stdout(self.log):
            pilot.run(work, control)
            prepare.assert_called_once_with(root)
            verify.assert_called_once_with(root)
            if control:
                body.assert_not_called()
            else:
                body.assert_called_once_with(root)
                self.assertIn(sha256(expected_notice).hexdigest(), self.log.getvalue())
        self.assertEqual(calls, ['render'] if control else ['compile', 'callback', 'render'])

    def test_release_probe_then_separate_native_smoke(self):
        self.trial()
        self.assertEqual({p.stem for p in self.evidence.iterdir()}, set(pilot.FRAMES))
        self.assertIn('U77 verified 11 native frames', self.log.getvalue())

    def test_control_never_claims_apple_execution(self):
        self.trial(control=True)
        self.assertFalse(self.evidence.exists())
        self.assertIn('No Apple execution', self.log.getvalue())
        self.assertNotIn('native frames', self.log.getvalue())

    def test_failures_publish_no_native_evidence(self):
        for issue in ['debug library', 'debug binary', 'binary digest', 'library', 'source',
                      'probe executable', 'late library', 'late binary', 'late notice', 'empty', 'short',
                      'extra', 'hang', 'abort', 'invalid', 'missing']:
            error = {'hang': subprocess.TimeoutExpired, 'abort': subprocess.CalledProcessError}
            with self.subTest(issue=issue):
                with self.assertRaises(error.get(issue, ValueError)):
                    self.trial(issue=issue)
                self.assertFalse(self.evidence.exists())
                self.assertNotIn('native frames', self.log.getvalue())

    def test_wrong_platform_stops_before_preparation(self):
        for platform, args in [('linux', []), ('darwin', ['--linux-control'])]:
            with self.subTest(platform=platform), patch.object(sys, 'platform', platform), \
                    patch.object(sys, 'argv', ['pilot', *args]), \
                    patch.object(pilot.prep, 'prepare') as prepare, redirect_stderr(io.StringIO()):
                with self.assertRaises(SystemExit) as failure:
                    runpy.run_path(pilot.__file__, run_name='__main__')
                self.assertEqual(failure.exception.code, 2)
                prepare.assert_not_called()


if __name__ == '__main__':
    unittest.main()
