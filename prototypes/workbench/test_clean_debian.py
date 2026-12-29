"""Portable U60 controls. No Docker daemon or package installation required."""
from copy import deepcopy
from hashlib import sha256
import io
import json
import os
from pathlib import Path
import tarfile
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import clean_debian as pilot
import installed_recovery as recovery


class CleanDebian(unittest.TestCase):
    def test_singlet_check_compares_the_complete_starter_based_model(self):
        blank = json.loads((pilot.HERE.parents[1] / 'examples/blank.json').read_bytes())
        singlet = json.loads((pilot.HERE.parents[1] / 'examples/singlet.json').read_bytes())
        singlet.update(name=blank['name'], source=blank['source'], stop='s1')
        for row, identifier in zip(singlet['surfaces'], ('s1', 's2')):
            row['id'] = identifier

        def raw(model):
            return json.dumps(model).encode()

        pilot.check_singlet(raw(singlet))
        corrected = deepcopy(singlet)
        corrected['surfaces'][1]['shape']['radius'] = -51
        pilot.check_singlet(raw(corrected), corrected=True)
        moved = deepcopy(corrected)
        moved['surfaces'].reverse()
        pilot.check_singlet(raw(moved), moved=True)

        wrong_stop = deepcopy(singlet)
        wrong_stop['stop'] = 's2'
        wrong_gap = deepcopy(singlet)
        wrong_gap['surfaces'][0]['gap'] = 6
        wrong_medium = deepcopy(singlet)
        wrong_medium['surfaces'][0]['medium']['index'] = 1.6
        for label, model, options in (
                ('stop', wrong_stop, {}), ('gap', wrong_gap, {}),
                ('medium', wrong_medium, {}), ('uncorrected', singlet,
                                                 {'corrected': True}),
                ('unmoved', corrected, {'corrected': True, 'moved': True})):
            with self.subTest(label=label), self.assertRaisesRegex(
                    RuntimeError, 'differs from the singlet'):
                pilot.check_singlet(raw(model), **options)

    def test_installed_save_requires_the_original_schema_model_and_backup(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            target = root / 'editable.json'
            backup = root / 'editable.json.meridian-backup-test.json'
            original = (pilot.HERE.parents[1] / 'examples/singlet.json').read_bytes()
            target.write_bytes(original)
            prior = pilot.project_snapshot(target)
            expected = json.loads(original)
            expected['surfaces'][-1]['gap'] = 48
            saved = json.dumps(expected).encode()
            target.write_bytes(saved)
            backup.write_bytes(original)
            with self.assertRaisesRegex(RuntimeError, 'replace'):
                pilot.check_replacement(target, prior, expected)
            replacement = root / 'new'
            replacement.write_bytes(saved)
            replacement.replace(target)
            pilot.check_replacement(target, prior, expected)
            backup.write_bytes(original + b' ')
            with self.assertRaisesRegex(RuntimeError, 'backup'):
                pilot.check_replacement(target, prior, expected)
            backup.write_bytes(original)
            for change in ('schema', 'medium'):
                wrong = deepcopy(expected)
                if change == 'schema':
                    wrong['schema']['minor'] = 1
                else:
                    wrong['surfaces'][0]['medium']['index'] = 1.6
                target.write_text(json.dumps(wrong))
                with self.assertRaisesRegex(RuntimeError, 'replace'):
                    pilot.check_replacement(target, prior, expected)
            alias = root / 'link'
            alias.symlink_to(target)
            with self.assertRaisesRegex(RuntimeError, 'regular file'):
                pilot.project_snapshot(alias)

    def test_keyboard_traversal_observes_role_and_focus(self):
        keys = []
        window = SimpleNamespace(key=keys.append)
        target = ['Pin baseline', '']
        frames = iter([{'cell': [target]}, {'button': []}, {'button': [target]}])
        pilot.tab_to(window, lambda: ([], next(frames)), 'button', target[0], reverse=True)
        self.assertEqual(keys, ['shift+Tab', 'shift+Tab'])
        keys.clear()
        with self.assertRaisesRegex(RuntimeError, 'Ambiguous focus'):
            pilot.tab_to(window, lambda: ([], {'button': [target, target]}), 'button', target[0])
        self.assertEqual(keys, [])
        with self.assertRaisesRegex(RuntimeError, 'Could not reach'):
            pilot.tab_to(window, lambda: ([target[0]], {'button': []}), 'button', target[0])
        self.assertEqual(keys, ['Tab'] * 32)

    def test_installed_editor_is_opt_in(self):
        builds = ['--previous', 'old', '--binary', 'current']
        paths = (Path('old'), Path('current'), False)
        self.assertEqual(pilot.options(builds), (paths, 'focus'))
        self.assertEqual(pilot.options(builds + ['--build-singlet']), (paths, 'singlet'))
        self.assertEqual(pilot.options(builds + ['--study-rollback']), (paths, 'study'))
        self.assertEqual(pilot.options(builds + ['--pair-rollback']), (paths, 'pair'))
        self.assertEqual(pilot.options(builds + ['--recovery-rollback']), (paths, 'recovery'))
        self.assertEqual(pilot.options(builds + ['--wayland-rollback']), (paths, 'wayland'))
        for options in (['--wayland-rollback', '--pair-rollback'],
                        ['--study-rollback', '--build-singlet'],
                        ['--pair-rollback', '--build-singlet'],
                        ['--pair-rollback', '--study-rollback'],
                        ['--recovery-rollback', '--study-rollback'],
                        ['--recovery-rollback', '--pair-rollback']):
            with self.subTest(options=options), patch('sys.stderr', io.StringIO()), \
                    self.assertRaises(SystemExit):
                pilot.options(builds + options)
        wayland = pilot.dockerfile('wayland')
        self.assertIn(pilot.WAYLAND.encode(), wayland)
        self.assertIn(b'wl-clipboard', wayland)
        self.assertIn(pilot.ACCESSIBILITY.encode(), wayland)
        self.assertNotIn(b'xvfb', wayland)
        self.assertNotIn(b'sway', pilot.dockerfile('study'))
        self.assertNotIn(pilot.ACCESSIBILITY.encode(), pilot.dockerfile())
        self.assertIn(pilot.ACCESSIBILITY.encode(), pilot.dockerfile('study'))
        with patch('sys.stderr', io.StringIO()), self.assertRaises(SystemExit):
            pilot.options(['--build-singlet', '--binary', 'current'])

    def test_missing_accessibility_cannot_pass_the_editor_trial(self):
        with patch.dict(os.environ):
            os.environ.pop('AT_SPI_PYTHON', None)
            with self.assertRaisesRegex(RuntimeError, 'Missing installed accessibility check'):
                pilot.installed_singlet(None)
            with self.assertRaisesRegex(RuntimeError, 'Missing installed accessibility check'):
                pilot.installed_study(None, rollback=True)
            with self.assertRaisesRegex(RuntimeError, 'Missing installed accessibility check'):
                pilot.installed_pair(None, rollback=False)
            with self.assertRaisesRegex(RuntimeError, 'Missing installed accessibility check'):
                pilot.installed_pair(None, rollback=True)

    def test_host_refuses_container_phase(self):
        with patch.dict(pilot.PILOT, desktop=self.fail), self.assertRaises(RuntimeError):
            pilot.phase('fresh')

    def test_checked_launch_runs_only_the_requested_steps(self):
        actions = []

        def launch(root, stage, name, *, after_save=None):
            self.assertEqual((root, stage, name), ('/', step, 'checked launcher'))
            if after_save:
                after_save('window')

        with (patch.dict(os.environ), patch.dict(pilot.PILOT, desktop=launch),
              patch.object(pilot, 'checked_launcher', return_value='checked launcher') as checked,
              patch.object(pilot, 'run') as run,
              patch.object(pilot, 'installed_singlet', lambda window: actions.append('build')),
              patch.object(pilot, 'installed_study',
                           lambda window, *, rollback: actions.append('rollback' if rollback else 'export')),
              patch.object(pilot, 'installed_pair',
                           lambda window, *, rollback: actions.append(
                               'pair-rollback' if rollback else 'pair-upgrade')),
              patch.object(pilot, 'installed_recovery',
                           lambda stage, name: actions.append(('recovery', stage, name)))):
            cases = [
                ('focus', {}),
                ('singlet', {'upgrade': ['build']}),
                ('study', {'upgrade': ['build', 'export'], 'rollback': ['rollback']}),
                ('pair', {'upgrade': ['pair-upgrade'], 'rollback': ['pair-rollback']}),
                ('recovery', {
                    'fresh': [('recovery', 'fresh', 'checked launcher')],
                    'upgrade': [('recovery', 'upgrade', 'checked launcher')],
                    'rollback': [('recovery', 'rollback', 'checked launcher')],
                }),
            ]
            for mode, expected in cases:
                for step in ('fresh', 'upgrade', 'rollback', 'removed'):
                    with self.subTest(mode=mode, step=step):
                        actions.clear()
                        run.reset_mock()
                        pilot.phase(step, mode)
                        checked.assert_called_with(step)
                        self.assertEqual(actions, expected.get(step, []))
                        if mode == 'recovery' and step != 'removed':
                            run.assert_called_once_with(
                                'gdbus', 'call', '--session', '--dest', 'org.a11y.Bus',
                                '--object-path', '/org/a11y/bus', '--method',
                                'org.freedesktop.DBus.Properties.Set', 'org.a11y.Status',
                                'IsEnabled', '<true>')
                        else:
                            self.assertEqual(run.called, bool(actions))

    def test_invalid_image_cannot_start(self):
        with tempfile.TemporaryDirectory() as root:
            def malformed(args, **options):
                Path(args[args.index('--iidfile') + 1]).write_text('untrusted:latest')

            with patch('subprocess.run', side_effect=malformed) as run:
                with self.assertRaises(RuntimeError):
                    pilot.trial(Path(root), Path(root) / 'unused', ['a' * 64, 'b' * 64])
                self.assertEqual(run.call_count, 1)

    def test_private_transport(self):
        for mode in ('focus', 'singlet', 'study', 'pair', 'recovery', 'wayland'):
            with self.subTest(mode=mode):
                self._transport(mode)

    def _transport(self, mode):
        with tempfile.TemporaryDirectory() as root:
            tmp = Path(root)
            archive = tmp / 'input.tar'
            archive.write_bytes(b'private package')
            commands = []
            checksums = ['a' * 64, 'b' * 64]

            def capture(args, **options):
                commands.append(args)
                self.assertTrue(options['check'])
                self.assertIn('--host=unix:///var/run/docker.sock', args)
                self.assertEqual(options['env']['HOME'], str(options['cwd']))
                self.assertNotIn('private-proxy', repr(args))
                if 'build' in args:
                    self.assertNotIn(checksums[0], args)
                    proxies = ['HTTP_PROXY', 'HTTPS_PROXY', 'NO_PROXY']
                    self.assertEqual([args[i + 1] for i, a in enumerate(args) if a == '--build-arg'], proxies)
                    self.assertEqual(set(options['env']), {'HOME', 'PATH', *proxies})
                    self.assertNotIn(b'private-proxy', options['input'])
                    self.assertEqual(list(options['cwd'].iterdir()), [])
                    self.assertEqual(args[-1], '-')
                    self.assertEqual(options['input'], pilot.dockerfile(mode))
                    self.assertNotIn(b'private package', options['input'])
                    self.assertNotIn('-t', args)
                    Path(args[args.index('--iidfile') + 1]).write_text('sha256:' + 'a' * 64)
                else:
                    self.assertEqual(set(options['env']), {'HOME', 'PATH'})
                    self.assertEqual(options['stdin'].read(), b'private package')
                    suffix = ['pilot', *checksums]
                    if mode != 'focus':
                        suffix.append(mode)
                    self.assertEqual(args[-len(suffix):], suffix)
                    self.assertEqual(args[args.index('--network') + 1], 'none')
                    for flag in ('--rm', '--init', '--security-opt=no-new-privileges', '--pull=never'):
                        self.assertIn(flag, args)
                    for flag in ('--mount', '-v', '--privileged'):
                        self.assertNotIn(flag, args)

            with patch.dict(os.environ, DOCKER_CONFIG=str(tmp), DOCKER_HOST='tcp://invalid',
                            HTTP_PROXY='private-proxy', HTTPS_PROXY='private-proxy', NO_PROXY='local'):
                with patch('subprocess.run', side_effect=capture):
                    pilot.trial(tmp, archive, checksums, mode=mode)
            self.assertEqual(len(commands), 2)
            self.assertIn('sha256:' + 'a' * 64, commands[-1])

    def test_only_fixed_regular_members(self):
        with tempfile.TemporaryDirectory() as root:
            tmp = Path(root)
            private = tmp / 'private manuscript'
            private.write_bytes(b'not for Docker')

            def build(_, source, rev, *, root_owner):
                self.assertTrue(root_owner)
                package = tmp / str(rev)
                package.write_bytes(b'package')
                files = {pilot.PILOT['EXE']: source.binary.name}
                return pilot.PILOT['Package'](package, f'0~pilot{rev}', 'pilot', files,
                                              sha256(b'package').hexdigest())

            stock = pilot.PILOT['Source'](private, b'test')
            with patch.dict(pilot.PILOT, build=build):
                with self.assertRaises(RuntimeError):
                    pilot.payload(tmp, (stock, stock))
                inputs = stock, stock._replace(binary=tmp / 'candidate')
                for mode in ('focus', 'singlet', 'study', 'pair', 'recovery', 'wayland'):
                    archive, _ = pilot.payload(tmp, inputs, mode=mode)
                    with self.subTest(mode=mode), tarfile.open(archive) as stream:
                        members = ['previous.deb', 'candidate.deb', 'records.json']
                        fixed = ['examples/singlet.json', 'prototypes/workbench/clean_debian.py',
                                 'prototypes/workbench/pilot-deb.py', 'prototypes/workbench/smoke-x11.py']
                        if mode in ('singlet', 'study', 'wayland'):
                            fixed.append('examples/blank.json')
                        if mode == 'study':
                            fixed.append('prototypes/workbench/verify_installed_study.py')
                        if mode == 'pair':
                            fixed.extend([
                                'examples/crown.json', 'examples/achromat.json',
                                'data/glass/records.csv', 'data/validation/v1/manifest.json',
                                'data/validation/v1/reference.csv.gz',
                                'tools/desktop_pair.py', 'tools/trace_differences.py',
                                'tools/pair_metrics.py', 'tools/achromat_reference.py',
                            ])
                        if mode == 'wayland':
                            fixed.extend(['prototypes/workbench/installed_wayland.py',
                                          'tools/long_prescription.py'])
                        if mode == 'recovery':
                            fixed.append('prototypes/workbench/installed_recovery.py')
                        self.assertCountEqual(stream.getnames(), members + fixed)
                        for member in stream.getmembers():
                            self.assertTrue(member.isfile())
                            self.assertEqual(member.mode, 0o644)
                            data = stream.extractfile(member).read()
                            self.assertNotIn(private.read_bytes(), data)
                            if member.name in fixed:
                                expected = pilot.HERE.parents[1] / member.name
                                self.assertEqual(data, expected.read_bytes())


class WaylandDisplay(unittest.TestCase):
    def test_only_the_verified_installed_stages_open_a_wayland_window(self):
        calls = []

        def launch(checked, stage, name, *, tab_to, check_singlet):
            self.assertIs(tab_to, pilot.tab_to)
            self.assertIs(check_singlet, pilot.check_singlet)
            self.assertIs(checked, pilot.PILOT)
            calls.append((stage, name))

        with (patch.object(pilot, 'checked_launcher', return_value='pilot') as checked,
              patch.dict(pilot.PILOT, desktop=self.fail, registration=lambda *args: calls.append(args)),
              patch.object(pilot.runpy, 'run_path', return_value={'exercise': launch})):
            for stage in ('fresh', 'upgrade', 'rollback', 'removed'):
                pilot.phase(stage, 'wayland')
                checked.assert_called_with(stage)
        self.assertEqual(calls, [('fresh', 'pilot'), ('upgrade', 'pilot'), ('rollback', 'pilot'),
                                 ('/', 'removed', 'pilot')])

    def test_closing_only_the_requested_surface_requires_normal_exit(self):
        import installed_wayland as client

        def run(*args):
            self.assertEqual(args, ('swaymsg', '[con_id=17]', 'kill'))

        for code, status in ((os.CLD_EXITED, 0), (os.CLD_EXITED, 1), (os.CLD_KILLED, 9)):
            result = SimpleNamespace(si_code=code, si_status=status)
            with patch.object(os, 'waitid', return_value=result) as observed:
                def close():
                    client.close_client(56, 17, run, lambda poll, _: poll())
                if status:
                    with self.assertRaisesRegex(RuntimeError, 'Abnormal'):
                        close()
                else:
                    close()
                observed.assert_called_once_with(os.P_PID, 56, os.WEXITED | os.WNOHANG | os.WNOWAIT)

    def test_the_ring_must_follow_the_scale_bar_in_every_quadrant(self):
        from math import cos, sin, tau
        import installed_wayland as client

        def synthetic(radius, bar, stop=360, *, scale=1):
            width = client.WIDTH * scale
            pixels = bytearray(3 * width * client.HEIGHT * scale)

            def point(x, y):
                i = 3 * (width * y + x)
                pixels[i:i + 3] = bytes((225, 225, 225))

            for x in range(519 * scale, 519 * scale + bar + 1):
                for y in ([756] if scale == 1 else [1511, 1512, 1513]):
                    point(x, y)
            center = (762.5, 617) if scale == 1 else (1525.5, 1234.5)
            for i in range(stop):
                point(round(center[0] + radius * cos(i * tau / 360)),
                      round(center[1] + radius * sin(i * tau / 360)))
            return pixels

        client.check_spot(synthetic(62, 79), focused=False)
        client.check_spot(synthetic(55, 84), focused=True)
        client.check_spot(synthetic(124, 160, scale=2), focused=False, scale=2)
        for radius, bar in ((62, 160), (124, 79), (62, 79)):
            with self.assertRaises(RuntimeError):
                client.check_spot(synthetic(radius, bar, scale=2), focused=False, scale=2)
        for pixels in (synthetic(55, 79), synthetic(62, 84), synthetic(55, 84, 270)):
            with self.assertRaises(RuntimeError):
                client.check_spot(pixels, focused=True)

    def test_row_ink_cannot_enter_the_installed_column_heading(self):
        import installed_wayland as client
        pixels = bytearray([255]) * (3 * client.WIDTH * client.HEIGHT)

        def stripe(y, red):
            i = 3 * (client.WIDTH * y + 29)
            pixels[i:i + 425 * 3:3] = bytes([red]) * 425

        for y in (206, 207, 208):
            stripe(y, 235)
        for y in (195, 244):
            with self.assertRaisesRegex(RuntimeError, 'Missing column'):
                client.check_grid(pixels)
            stripe(y, 65)
        client.check_grid(pixels)
        for y in (206, 207, 208):
            for red in (35, 255):
                pixels[3 * (client.WIDTH * y + 144)] = red
                with self.assertRaisesRegex(RuntimeError, 'heading'):
                    client.check_grid(pixels)
            stripe(y, 235)

    def test_only_a_focused_native_window_at_the_expected_size_counts(self):
        import installed_wayland as client
        node = {'pid': 12, 'focused': True, 'id': 7, 'shell': 'xdg_shell',
                'rect': {'width': client.WIDTH, 'height': client.HEIGHT}}
        for key in ('nodes', 'floating_nodes'):
            self.assertEqual(client.surface({key: [node]}, 12), 7)
        for change in ({'pid': 15}, {'shell': 'xwayland'}, {'focused': False},
                       {'rect': {'width': client.WIDTH, 'height': client.HEIGHT - 1}}):
            self.assertIsNone(client.surface({'nodes': [node | change]}, 12))

    def test_empty_or_unpainted_frame_cannot_pass(self):
        import installed_wayland as client
        with patch.object(client, 'WIDTH', 12), patch.object(client, 'HEIGHT', 160):
            header = b'P6\n12 160\n255\n'
            navy = bytes((15, 32, 54))
            pattern = navy * (12 * 40) + b'\xff' * (12 * 120 * 3)
            self.assertEqual(client.rendered(header + pattern), pattern)
            for pixels in (b'', bytes(len(pattern)), pattern[:-1], navy * (12 * 160),
                           b'\xff' * len(pattern)):
                with self.assertRaises(RuntimeError):
                    client.rendered(header + pixels)

    def test_rendered_checks_physical_frame_size_and_paint_at_each_scale(self):
        import installed_wayland as client

        for scale in (1, 2):
            width, height = client.WIDTH * scale, client.HEIGHT * scale
            navy = bytes((15, 32, 54))
            light = bytes((235, 235, 235))
            pixels = navy * (width * 40 * scale) + light * (width * (height - 40 * scale))
            header = f'P6\n{width} {height}\n255\n'.encode()
            self.assertEqual(client.rendered(header + pixels, scale=scale), pixels)

            for frame, wrong_scale in (
                    (header + pixels[:-1], scale),
                    (header + bytes(len(pixels)), scale),
                    (header + pixels, 2 if scale == 1 else 1)):
                with self.subTest(scale=scale, wrong_scale=wrong_scale, size=len(frame)), \
                        self.assertRaises(RuntimeError):
                    client.rendered(frame, scale=wrong_scale)


class InstalledRecovery(unittest.TestCase):
    def test_host_cannot_start_a_recovery_session(self):
        with self.assertRaisesRegex(RuntimeError, 'clean pilot'):
            recovery.exercise({}, 'upgrade', 'unverified', pilot.project_snapshot)

    def test_wrong_profile_or_model_cannot_verify_a_checkpoint(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'interrupted.draft'
            source = Path(tmp) / 'original.json'
            model = {'gap': 48.93712567890123}
            body = json.dumps(model).encode()
            raw = recovery.RAW.encode()
            header = {'model_len': len(body), 'source': list(os.fsencode(source)),
                      'draft': [1, 0, len(raw)]}

            def write(**overrides):
                meta = json.dumps(header | overrides).encode()
                # This harness checks the payload. The actual reader checks the trailer.
                path.write_bytes(b'MERIDIAN-RECOVERY-1\n' + meta + b'\n' + body + raw + bytes(8))
                path.chmod(0o600)

            write()
            self.assertEqual(recovery.checkpoint(path, source, model), path.read_bytes())
            for chosen, expected in [(None, model), (source, {'gap': 48.937126})]:
                with self.assertRaisesRegex(RuntimeError, 'Wrong recovery'):
                    recovery.checkpoint(path, chosen, expected)
            for draft in ([0, 0, len(raw)], [1, 1, len(raw)], [1, 0, len(raw) - 1]):
                write(draft=draft)
                with self.assertRaisesRegex(RuntimeError, 'Wrong recovery'):
                    recovery.checkpoint(path, source, model)
            write(source=None)
            recovery.checkpoint(path, None, model)
            with self.assertRaisesRegex(RuntimeError, 'Wrong recovery'):
                recovery.checkpoint(path, None, model, cancelled=True)
            raw = b''
            write(draft=None)
            with self.assertRaisesRegex(RuntimeError, 'Wrong recovery'):
                recovery.checkpoint(path, None, model, cancelled=True)
            write(source=None, draft=None)
            recovery.checkpoint(path, None, model, cancelled=True)
            path.write_bytes(path.read_bytes()[:-8])
            with self.assertRaisesRegex(RuntimeError, 'Wrong recovery'):
                recovery.checkpoint(path, None, model, cancelled=True)
            for field in ({'beam_len': 0}, {'stamp': {'id': 1}}):
                write(source=None, draft=None, **field)
                with self.assertRaisesRegex(RuntimeError, 'Wrong recovery'):
                    recovery.checkpoint(path, None, model, cancelled=True)
            write(source=None)
            path.chmod(0o644)
            with self.assertRaisesRegex(RuntimeError, 'private'):
                recovery.checkpoint(path, None, model)


class PreparedLinux(unittest.TestCase):
    def test_inputs(self):
        parse = pilot.PILOT['parse']
        old, new = Path('old'), Path('new')
        with patch.dict(os.environ, CARGO_TARGET_DIR='stock'):
            default = Path('stock/release/meridian-workbench')
            self.assertEqual(parse([]), (default, default, False))
            self.assertEqual(parse(['--previous', 'old']), (old, default, False))
            self.assertEqual(parse(['--prepared', 'new']), (new, new, True))
            for clean in (True, False):
                for prepared, flags in [(False, ['--previous', 'old', '--binary', 'new']),
                                        (True, ['--previous-prepared', 'old', '--prepared', 'new'])]:
                    self.assertEqual(parse(flags, clean=clean), (old, new, prepared))
        bad = ['--previous old --prepared new', '--previous-prepared old --binary new',
               '--prepared tree --binary new', '--previous-prepared old',
               '--prep new', '--prepared new --prepared other']
        for clean in (True, False):
            for case in bad + (['', '--prepared new', '--binary new'] if clean else []):
                with self.subTest(case=case, clean=clean), patch('sys.stderr', io.StringIO()):
                    with self.assertRaises(SystemExit):
                        parse(case.split(), clean=clean)

    def setUp(self):
        private = tempfile.TemporaryDirectory()
        self.addCleanup(private.cleanup)
        self.tmp = Path(private.name).resolve()
        self.roots = (self.tmp / 'earlier μ', self.tmp / 'new')
        self.exe = []
        for root in self.roots:
            path = root / 'prototypes/workbench/target/release/meridian-workbench'
            path.parent.mkdir(parents=True)
            path.write_bytes(b'\x7fELF\x02\x01' + bytes(12) + b'\x3e\x00' + root.name.encode())
            path.chmod(0o755)
            self.exe.append(path)
        self.body = b'Pinned text\n'
        self.audit = SimpleNamespace(prepared_notices=self.render, NOTICE_BODY_SHA256=self.sha(self.body))
        mock = patch.dict('sys.modules', audit_linux=self.audit)
        mock.start()
        self.addCleanup(mock.stop)

    @staticmethod
    def sha(data):
        return sha256(data).hexdigest()

    def render(self, root, path):
        self.assertEqual(path, self.exe[self.roots.index(root)])
        return b'Executable SHA-256  ' + self.sha(path.read_bytes()).encode() + b'\n' + self.body

    def sources(self):
        return pilot.PILOT['sources'](*self.roots, True)

    def test_wrong_notices_and_shortcuts(self):
        for wrong in [self.render(self.roots[1], self.exe[1]),
                      self.render(self.roots[0], self.exe[0]) + b'changed']:
            self.audit.prepared_notices = lambda *_: wrong
            with self.assertRaisesRegex(RuntimeError, 'notices'):
                self.sources()
        self.audit.prepared_notices = self.render
        alias = self.tmp / 'alias'
        alias.symlink_to(self.roots[0])
        with self.assertRaises(RuntimeError):
            pilot.PILOT['sources'](alias, self.roots[1], True)
        marker = self.roots[0] / 'prototypes/shared/wayland-protocols-misc/MERIDIAN-CHANGES.txt'
        marker.parent.mkdir(parents=True)
        marker.write_text('Meridian U65 private Linux build. Modified wayland-protocols-misc 0.3.12.')
        with self.assertRaisesRegex(RuntimeError, 'prepared'):
            pilot.PILOT['sources'](self.exe[1], self.exe[0], False)

    def test_swap_after_audit(self):
        previous, candidate = self.sources()
        self.exe[0].write_bytes(self.exe[1].read_bytes())
        with patch('subprocess.run', side_effect=AssertionError('Unexpected packaging')):
            for swapped in (previous, candidate._replace(credits=previous.credits)):
                with self.assertRaisesRegex(RuntimeError, 'changed'):
                    pilot.PILOT['build'](self.tmp, swapped, 1)

    def test_host_license_after_audit(self):
        source, _ = self.sources()
        (self.tmp / 'LICENSE').write_bytes(b'Substituted project license')
        build = pilot.PILOT['build']
        with patch.dict(build.__globals__, HERE=self.tmp / 'prototypes/workbench'), \
                patch('subprocess.run', side_effect=AssertionError('Unexpected packaging')):
            with self.assertRaisesRegex(RuntimeError, 'LICENSE'):
                build(self.tmp, source, 1)

    def test_archive_integrity(self):
        raw = io.BytesIO()
        with tarfile.open(fileobj=raw, mode='w') as output:
            for name, data in [('exe', b'workbench'), ('notice', b'credits')]:
                item = tarfile.TarInfo('./' + name)
                item.size = len(data)
                output.addfile(item, io.BytesIO(data))
        files = {Path('exe'): self.sha(b'workbench'), Path('notice'): self.sha(b'credits')}
        with patch('subprocess.check_output', return_value=raw.getvalue()):
            verify = pilot.PILOT['verify_members']
            verify(b'archive', files)
            for path in files:
                with self.assertRaisesRegex(RuntimeError, 'changed'):
                    verify(b'archive', files | {path: self.sha(b'other')})
        deb = self.tmp / 'checked.deb'
        deb.write_bytes(b'substituted')
        package = pilot.PILOT['Package'](deb, '1', 'pilot', files, self.sha(b'archive'))
        with self.assertRaisesRegex(RuntimeError, 'changed'):
            package.read()

    def test_interruption_rejects_wrong_state_or_changed_files_before_configuring(self):
        resume = pilot.PILOT['interrupted_install']
        deb = self.tmp / 'checked.deb'
        item = Path('workbench')
        expected = {item: self.sha(b'checked')}
        package = pilot.PILOT['Package'](deb, '2', 'pilot', expected, self.sha(b'archive'))
        for status, payload, data in (
                ('install ok installed 2', b'checked', b'archive'),
                ('install ok unpacked 1', b'checked', b'archive'),
                ('install ok unpacked 2', b'changed', b'archive'),
                ('install ok unpacked 2', b'checked', b'changed')):
            with self.subTest(status=status, payload=payload, archive=data):
                (self.tmp / item).write_bytes(payload)
                deb.write_bytes(data)
                with patch('subprocess.run', return_value=SimpleNamespace(
                        returncode=86, stdout=status)) as run:
                    with self.assertRaises(RuntimeError):
                        resume(('private-dpkg',), ('query',), self.tmp, package)
                    self.assertEqual(run.call_count, 2)
                    self.assertEqual(run.call_args.args[0][0], 'query')

    def test_prepared_transport(self):
        def build(tmp, source, rev, *, root_owner):
            self.assertTrue(root_owner)
            deb = tmp / f'{rev}.deb'
            data = source.binary.read_bytes()
            deb.write_bytes(data + source.credits)
            files = {pilot.PILOT['EXE']: self.sha(data), pilot.PILOT['CREDITS']: self.sha(source.credits)}
            return pilot.PILOT['Package'](deb, str(rev), 'pilot', files, self.sha(deb.read_bytes()))

        with patch.dict(pilot.PILOT, build=build):
            previous, candidate = self.sources()
            with self.assertRaisesRegex(RuntimeError, 'two different'):
                pilot.payload(self.tmp, (previous, previous))
            archive, checksums = pilot.payload(self.tmp, (previous, candidate))
        with tarfile.open(archive) as stream:
            records = json.load(stream.extractfile('records.json'))
            for index, role in enumerate(('previous', 'candidate')):
                path = self.exe[index]
                data = path.read_bytes()
                credits = self.render(self.roots[index], path)
                self.assertEqual(stream.extractfile(role + '.deb').read(), data + credits)
                self.assertEqual(checksums[index], self.sha(data + credits))
                self.assertEqual(records[index][2], {
                    str(pilot.PILOT['EXE']): self.sha(data),
                    str(pilot.PILOT['CREDITS']): self.sha(credits),
                })


if __name__ == '__main__':
    unittest.main()
