"""Portable U60 controls. No Docker daemon or package installation required."""
import os
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import clean_debian as pilot


class CleanDebian(unittest.TestCase):
    def test_host_refuses_container_phase(self):
        with patch.dict(pilot.PILOT, desktop=self.fail), self.assertRaises(RuntimeError):
            pilot.phase('fresh')

    def test_invalid_image_cannot_start(self):
        with tempfile.TemporaryDirectory() as root:
            def malformed(args, **options):
                Path(args[args.index('--iidfile') + 1]).write_text('untrusted:latest')

            with patch('subprocess.run', side_effect=malformed) as run:
                with self.assertRaises(RuntimeError):
                    pilot.trial(Path(root), Path(root) / 'unused')
                self.assertEqual(run.call_count, 1)

    def test_private_transport(self):
        with tempfile.TemporaryDirectory() as root:
            tmp = Path(root)
            archive = tmp / 'input.tar'
            archive.write_bytes(b'private package')
            commands = []

            def capture(args, **options):
                commands.append(args)
                self.assertTrue(options['check'])
                self.assertIn('--host=unix:///var/run/docker.sock', args)
                self.assertEqual(options['env']['HOME'], str(options['cwd']))
                self.assertNotIn('private-proxy', repr(args))
                if 'build' in args:
                    proxies = ['HTTP_PROXY', 'HTTPS_PROXY', 'NO_PROXY']
                    self.assertEqual([args[i + 1] for i, a in enumerate(args) if a == '--build-arg'], proxies)
                    self.assertEqual(set(options['env']), {'HOME', 'PATH', *proxies})
                    self.assertNotIn(b'private-proxy', options['input'])
                    self.assertEqual(list(options['cwd'].iterdir()), [])
                    self.assertEqual(args[-1], '-')
                    self.assertEqual(options['input'], pilot.dockerfile())
                    self.assertNotIn(b'private package', options['input'])
                    self.assertNotIn('-t', args)
                    Path(args[args.index('--iidfile') + 1]).write_text('sha256:' + 'a' * 64)
                else:
                    self.assertEqual(set(options['env']), {'HOME', 'PATH'})
                    self.assertEqual(options['stdin'].read(), b'private package')
                    self.assertEqual(args[args.index('--network') + 1], 'none')
                    for flag in ('--rm', '--init', '--security-opt=no-new-privileges', '--pull=never'):
                        self.assertIn(flag, args)
                    for flag in ('--mount', '-v', '--privileged'):
                        self.assertNotIn(flag, args)

            with patch.dict(os.environ, DOCKER_CONFIG=str(tmp), DOCKER_HOST='tcp://invalid',
                            HTTP_PROXY='private-proxy', HTTPS_PROXY='private-proxy', NO_PROXY='local'):
                with patch('subprocess.run', side_effect=capture):
                    pilot.trial(tmp, archive)
            self.assertEqual(len(commands), 2)
            self.assertIn('sha256:' + 'a' * 64, commands[-1])

    def test_only_fixed_regular_members(self):
        with tempfile.TemporaryDirectory() as root:
            tmp = Path(root)
            private = tmp / 'private manuscript'
            private.write_bytes(b'not for Docker')

            def build(_, binary, rev, credits, *, root_owner):
                self.assertTrue(root_owner)
                package = tmp / str(rev)
                package.write_bytes(b'package')
                return package, f'0~pilot{rev}', 'pilot', {pilot.PILOT['EXE']: binary.name}

            with patch.dict(pilot.PILOT, build=build, notices=lambda: b'test'):
                with self.assertRaises(RuntimeError):
                    pilot.payload(tmp, private, private)
                archive = pilot.payload(tmp, private, tmp / 'candidate')
            with tarfile.open(archive) as stream:
                self.assertEqual(sorted(stream.getnames()), sorted([
                    'previous.deb', 'candidate.deb', 'records.json', 'examples/singlet.json',
                    'prototypes/workbench/clean_debian.py', 'prototypes/workbench/pilot-deb.py',
                    'prototypes/workbench/smoke-x11.py',
                ]))
                for member in stream.getmembers():
                    self.assertTrue(member.isfile())
                    self.assertEqual(member.mode, 0o644)
                    self.assertNotIn(private.read_bytes(), stream.extractfile(member).read())


if __name__ == '__main__':
    unittest.main()
