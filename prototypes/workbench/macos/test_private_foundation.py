"""U77 runner contract. No real Cargo build, macOS frameworks or display required."""

from contextlib import redirect_stderr, redirect_stdout
import gzip
from hashlib import sha256
import io
import os
from pathlib import Path
import plistlib
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import private_foundation as pilot
import local_app


HOST = 'aarch64-apple-darwin'
NAME = 'meridian-workbench'
PNG = b'\x89PNG\r\n\x1a\n'  # smoke.py does the pixel checks
SUCCESS = b'U77 Foundation main/worker reentry, bound drop and run-loop stop passed\n'
REFERENCE = 'data/validation/v1/reference.csv.gz'
PAIR_INPUTS = {
    'tools/desktop_pair.py': b'# desktop pair\n',
    'tools/achromat_reference.py': b'# independent tracer\n',
    'tools/trace_differences.py': b'# trace differences\n',
    'tools/pair_metrics.py': b'# pair metrics\n',
    'data/validation/v1/manifest.json': b'{"case":"pair"}\n',
    REFERENCE: gzip.compress(b'case,field,line\ncrown,0,1\n', mtime=0),
}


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
        manifest = b'[package]\nname = "meridian-workbench"\nversion = "0.1.0"\n'
        license_text = (pilot.prep.ROOT / 'LICENSE').read_bytes()
        (project / 'Cargo.toml').write_bytes(manifest)
        (root / 'LICENSE').write_bytes(license_text)
        probe = checkout / pilot.MAC / 'foundation_probe.rs'
        probe.parent.mkdir(parents=True)
        probe.write_bytes(pilot.PROBE.read_bytes())
        for path in (pilot.MAC / 'smoke.py', pilot.MAC / 'readback.py',
                     pilot.MAC / 'probe.rs', pilot.MAC / 'launcher.rs',
                     pilot.MAC / 'panels.m', Path('prototypes/grid/macos/smoke.py'),
                     Path('tools/long_prescription.py')):
            (checkout / path).parent.mkdir(parents=True, exist_ok=True)
            (checkout / path).write_bytes(b'fixture')
        self.reference = root / REFERENCE
        for path, data in PAIR_INPUTS.items():
            (checkout / path).parent.mkdir(parents=True, exist_ok=True)
            (checkout / path).write_bytes(data)
        if issue == 'existing reference':
            self.reference.parent.mkdir(parents=True)
            self.reference.write_bytes(b'keep')
        if issue == 'linked reference':
            (checkout / REFERENCE).unlink()
            (checkout / REFERENCE).symlink_to(probe)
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

        def launch(directory, bundle):
            calls.append('launch')
            self.assertFalse(any((root / path).exists() for path in PAIR_INPUTS))
            self.assertEqual(directory, work)
            self.assertEqual(bundle, work / 'Meridian Optics.app')
            contents = bundle / 'Contents'
            exe = contents / 'MacOS' / NAME
            resources = contents / 'Resources'
            self.assertEqual(exe.read_bytes(), b'app')
            self.assertEqual((resources / 'LICENSE').read_bytes(), license_text)
            notices = resources / 'THIRD-PARTY-NOTICES.txt'
            self.assertEqual(notices.read_bytes(), expected_notice)
            info = plistlib.loads((contents / 'Info.plist').read_bytes())
            self.assertEqual(info['CFBundleIdentifier'], local_app.ID)
            self.assertEqual(info['CFBundleExecutable'], NAME)
            self.assertEqual(info['CFBundleShortVersionString'], '0.1.0')
            if issue == 'failed quit':
                raise subprocess.CalledProcessError(1, ['launch'])
            if issue == 'staged notice':
                notices.write_bytes(b'stock notices')
            if issue == 'staged executable':
                exe.write_bytes(b'other release')
            if issue == 'unexpected payload':
                (resources / 'unreviewed').write_bytes(b'other files')

        def command(args, *, cwd=None, check, **kwargs):
            self.assertTrue(check)
            if args[0] == '/usr/bin/codesign':
                self.assertEqual(args[1:], ['--verify', '--strict', binary])
                calls.append('verify')
                if issue == 'integrity':
                    raise subprocess.CalledProcessError(1, args)
                return
            if args[0] == '/usr/bin/plutil':
                calls.append('lint')
                self.assertEqual(args[1:], ['-lint', work / 'Meridian Optics.app/Contents/Info.plist'])
                return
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
                if issue == 'license':
                    (root / 'LICENSE').write_bytes(b'changed')
                if issue == 'manifest':
                    (project / 'Cargo.toml').write_bytes(b'changed')
                stdout = {'empty': b'', 'short': SUCCESS[:-1], 'extra': SUCCESS * 2}.get(issue, SUCCESS)
                return subprocess.CompletedProcess(args, 0, stdout)
            calls.append('render')
            for path, data in PAIR_INPUTS.items():
                self.assertEqual(pilot.prep.read(root / path), data)
            if control:
                self.assertFalse(notice.exists())
            else:
                self.assertEqual(notice.read_bytes(), expected_notice)
                if issue == 'late notice':
                    notice.write_bytes(b'changed')
            self.assertEqual(cwd, project)
            self.assertEqual(pilot.prep.read(root / pilot.MAC / 'readback.py'), b'fixture')
            expected = [sys.executable, '-B', root / pilot.MAC / 'smoke.py', '--readback', 'inspect']
            failure = self.evidence.with_name('private-foundation-failed-smoke')
            self.assertEqual(args, expected + (['--linux-control'] if control else ['--failure-output', failure]))
            env = kwargs['env']
            target = Path(env['CARGO_TARGET_DIR'])
            self.assertEqual(target, external if control else work / 'frames')
            self.assertEqual(env['CARGO_NET_OFFLINE'], 'true')
            self.assertEqual(env['RUSTUP_TOOLCHAIN'], '1.90.0')
            self.assertEqual(env['CARGO_HOME'], str(Path('relative cache').resolve()))
            output = target / ('linux-readback' if control else 'macos-readback-smoke')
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
                patch.object(pilot.prep, 'MANIFEST_SHA256', sha256(manifest).hexdigest()), \
                patch.object(local_app, 'inspect', return_value='11.0') as inspect, \
                patch.object(local_app, 'launch', side_effect=launch), \
                patch.object(pilot.prep, 'prepare', return_value=root) as prepare, \
                patch.object(pilot.prep, 'verify') as verify, \
                patch.object(pilot.apple_notices, 'body', return_value=inventory) as body, \
                patch.object(pilot.apple_notices, 'BODY_SHA256', sha256(inventory).hexdigest()), \
                patch.object(pilot.link_map, 'release', side_effect=link), \
                patch.object(subprocess, 'run', side_effect=command), \
                patch.dict(os.environ, CARGO_TARGET_DIR=str(external), CARGO_HOME='relative cache',
                           RUSTUP_TOOLCHAIN='override'), redirect_stdout(self.log):
            release = pilot.run(work, control)
            prepare.assert_called_once_with(root)
            verify.assert_called_once_with(root)
            if control:
                self.assertIsNone(release)
                body.assert_not_called()
                inspect.assert_not_called()
            else:
                self.assertEqual(release, local_app.Release(
                    binary, '0.1.0', {'LICENSE': license_text,
                                     'THIRD-PARTY-NOTICES.txt': expected_notice},
                    sha256(b'app').hexdigest()))
                inspect.assert_called_once_with(binary)
                body.assert_called_once_with(root)
                self.assertIn(sha256(expected_notice).hexdigest(), self.log.getvalue())
        self.assertEqual(calls, ['render'] if control else
                         ['compile', 'callback', 'verify', 'lint', 'launch', 'render'])

    def test_release_probe_then_separate_native_smoke(self):
        self.trial()
        self.assertIn(f"U87 private launch, quit and payload verified  {sha256(b'app').hexdigest()}",
                      self.log.getvalue())
        self.assertEqual({p.stem for p in self.evidence.iterdir()}, set(pilot.FRAMES))
        self.assertIn('U77 verified 12 native frames', self.log.getvalue())

    def test_control_never_claims_apple_execution(self):
        self.trial(control=True)
        self.assertFalse(self.evidence.exists())
        self.assertIn('No Apple execution', self.log.getvalue())
        self.assertNotIn('U87', self.log.getvalue())
        self.assertNotIn('native frames', self.log.getvalue())

    def test_render_inputs_are_regular_and_exclusive(self):
        with self.assertRaises(FileExistsError):
            self.trial(control=True, issue='existing reference')
        self.assertEqual(self.reference.read_bytes(), b'keep')
        with self.assertRaises(ValueError):
            self.trial(control=True, issue='linked reference')
        self.assertFalse(self.reference.exists())

    def test_failures_publish_no_native_evidence(self):
        for issue in ['debug library', 'debug binary', 'binary digest', 'library', 'source',
                      'probe executable', 'late library', 'late binary', 'late notice', 'empty', 'short',
                      'extra', 'hang', 'abort', 'invalid', 'missing', 'failed quit', 'staged notice',
                      'staged executable', 'unexpected payload', 'license', 'manifest', 'integrity']:
            error = {'hang': subprocess.TimeoutExpired, 'abort': subprocess.CalledProcessError,
                     'failed quit': subprocess.CalledProcessError, 'integrity': subprocess.CalledProcessError}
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
