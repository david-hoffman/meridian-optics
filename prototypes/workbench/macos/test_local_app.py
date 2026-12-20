"""Exercise the U33 packaging policy with small fixtures on any host."""

from hashlib import sha256
import io
import json
from pathlib import Path
import plistlib
import shlex
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import link_map
from local_app import inspect, inspect_commands, stage, verify


LOADS = """
Load command 3
          cmd LC_LOAD_DYLINKER
      cmdsize 32
         name /usr/lib/dyld (offset 12)
Load command 4
      cmd LC_BUILD_VERSION
  cmdsize 32
 platform 1
    minos 11.0
      sdk 15.2
   ntools 1
     tool 3
  version 1115.7.3
"""
LIBS = """A Pilot.app/Contents/MacOS/test:
    /usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1351.0.0)
    /System/Library/Frameworks/AppKit.framework/Versions/C/AppKit (compatibility version 45.0.0, current version 2575.0.0, weak)
"""


class LocalApp(unittest.TestCase):
    def test_macos_metadata(self):
        for platform in ('1', 'MACOS', 'macos'):
            minimum, libs = inspect_commands(LOADS.replace('platform 1', f'platform {platform}'), LIBS)
            self.assertEqual(minimum, '11.0')
            self.assertEqual(len(libs), 2)

    def test_wrong_architecture_or_file_type(self):
        for arch, header in (('x86_64', 'EXECUTE'), ('x86_64 arm64', 'EXECUTE'),
                             ('arm64', 'DYLIB')):
            with self.subTest(arch=arch, header=header), self.assertRaises(ValueError):
                with patch('subprocess.check_output', side_effect=[arch, header, LOADS, LIBS]):
                    inspect(Path('sample'))

    def test_wrong_platform_or_search_path(self):
        for loads in ('', LOADS * 2, LOADS.replace('platform 1', 'platform 2'),
                      LOADS.replace('/usr/lib/dyld', '/tmp/dyld'),
                      LOADS.replace('/usr/lib/dyld', '/usr/lib/dyld foo'),
                      LOADS + '    cmd LC_RPATH\n', LOADS + '  cmd LC_DYLD_ENVIRONMENT\n'):
            with self.subTest(loads=loads), self.assertRaises(ValueError):
                inspect_commands(loads, LIBS)

    def test_external_link_rejected(self):
        for path in ('@loader_path', '@rpath', '/opt/homebrew/lib', '/usr/lib/../local',
                     '/usr/lib-more', '/System/Library/PrivateFrameworks'):
            with self.subTest(path=path), self.assertRaises(ValueError):
                inspect_commands(LOADS, LIBS.replace('/usr/lib', path))
        with self.assertRaises(ValueError):
            inspect_commands(LOADS, 'no libraries:\n')

    def test_inventory_and_existing_destination(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory)
            source = base / 'test'
            source.write_bytes(b'fixture')
            resources = {'LICENSE': b'license', 'THIRD-PARTY-NOTICES.txt': b'notices'}
            bundle = base / 'A Pilot.app'
            info = stage(bundle, source, '0.1.0', '11.0', resources)
            digest = sha256(source.read_bytes()).hexdigest()
            verify(bundle, source, info, resources, release_hash=digest)
            with self.assertRaises(ValueError):
                verify(bundle, source, info, resources, release_hash='0' * 64)
            with self.assertRaises(FileExistsError):
                stage(bundle, source, '0.1.0', '11.0', resources)
            alias = base / 'Alias.app'
            alias.symlink_to(bundle, target_is_directory=True)
            with self.assertRaises(ValueError):
                verify(alias, source, info, resources, release_hash=digest)
            contents = bundle / 'Contents'
            self.assertEqual(plistlib.loads((contents / 'Info.plist').read_bytes()), info)
            self.assertEqual(info['CFBundleExecutable'], source.name)
            self.assertEqual(info['LSMinimumSystemVersion'], '11.0')
            for member in ('Resources/LICENSE', 'Resources/THIRD-PARTY-NOTICES.txt',
                           'MacOS/test', 'Info.plist'):
                file = contents / member
                original = file.read_bytes()
                file.write_bytes(b'changed')
                with self.subTest(member=member), self.assertRaises(ValueError):
                    verify(bundle, source, info, resources)
                file.write_bytes(original)
            license_file = contents / 'Resources/LICENSE'
            license_file.unlink()
            license_file.mkdir()
            with self.assertRaises(ValueError):
                verify(bundle, source, info, resources)
            license_file.rmdir()
            license_file.write_bytes(resources['LICENSE'])
            (contents / 'MacOS/test').unlink()
            (contents / 'MacOS/test').symlink_to(source)
            with self.assertRaises(ValueError):
                verify(bundle, source, info, resources)


class LinkMap(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve() / 'Private, work bench' / 'aarch64-apple-darwin'
        self.binary = self.root / 'release/meridian-workbench'
        deps = self.binary.parent / 'deps'
        deps.mkdir(parents=True)
        self.binary.write_bytes(b'arm64 fixture')
        linked = deps / 'meridian_workbench-0123456789abcdef'
        linked.hardlink_to(self.binary)
        self.linked = str(linked)
        self.log = self.root / 'private.map'
        self.args = ['/usr/bin/clang', self.linked + '.abc.rcgu.o', '-o', self.linked,
                     '-Xlinker', '-map', '-Xlinker', str(self.log)]
        self.events = []
        profile = dict(test=False, opt_level='3', debug_assertions=False, overflow_checks=False)
        self.dispatch = None
        for index, (package, label) in enumerate(link_map.inventory().items()):
            name = label.split()[0].replace('-', '_')
            library = deps / f'lib{name}-{index:016x}.rlib'
            library.write_bytes(b'archive')
            library.with_suffix('.rmeta').write_bytes(b'metadata')
            self.args.append(str(library))
            self.events.append(dict(reason='compiler-artifact', profile=profile,
                                    target=dict(name=name, kind=['lib']), package_id=package,
                                    filenames=[str(library), str(library.with_suffix('.rmeta'))]))
            if label == 'dispatch 0.2.0':
                self.dispatch = str(library)
            if label == 'dispatch2 0.3.1':
                self.new = str(library)
        self.events.extend([
            dict(reason='compiler-artifact', profile=profile, fresh=False,
                 package_id=f'path+{link_map.ROOT.as_uri()}#meridian-workbench@0.1.0',
                 filenames=[str(self.binary)],
                 target=dict(name='meridian-workbench', kind=['bin'],
                             src_path=str(link_map.ROOT / 'src/main.rs')),
                 manifest_path=str(link_map.ROOT / 'Cargo.toml'), executable=str(self.binary)),
            dict(reason='build-finished', success=True),
        ])
        self.text = f"""# Path: {linked}
# Arch: arm64
# Object files:
[  0] linker synthesized
[  1] {linked}.abc.rcgu.o
[  2] {self.dispatch}[3](old.o)
[  3] {self.new}(new.o)
[  4] /usr/lib/swift/libswiftCore.dylib
# Sections:
# Address Size Segment Section
0x100000000 0x00000100 __TEXT __text
# Symbols:
# Address Size File Name
0x100000000 0x00000010 [  1] _main
0x100000010 0x00000004 [  2] private name

# Dead Stripped Symbols:
# Size File Name
<<dead>> 0x00000004 [  3] _dead
"""

    def report(self, text=None):
        stream = b''.join(json.dumps(e).encode() + b'\n' for e in self.events)
        libs = link_map.libraries(stream, self.binary)
        with patch.object(link_map, 'command', return_value=b'old.o\nnew.o\n'):
            return link_map.report((text or self.text).encode(), self.args, self.log, self.binary, libs)

    def test_distinct_archives_stripping_and_private_summary(self):
        self.args[:0] = ['env', '-u', 'IPHONEOS_DEPLOYMENT_TARGET', '-u', 'SDKROOT',
                         'LC_ALL=C', 'PATH=/private path', 'ZERO_AR_DATE=1']
        self.args.pop()  # A compiled crate may have no direct linker input.
        output = self.report()
        self.assertIn('input=unknown', output)
        self.assertIn('dispatch 0.2.0  input=yes  objects=1  live=1  dead=0', output)
        self.assertIn('dispatch2 0.3.1  input=yes  objects=1  live=0  dead=1', output)
        self.assertIn('objc2-app-kit 0.2.2  input=yes  objects=0  live=0  dead=0', output)
        for value in ('private name', 'libswift', 'work bench', str(self.root)):
            self.assertNotIn(value, output)

    def test_cargo_mac_copy_matches_by_content(self):
        # The fixture starts with the EAGAIN hard-link fallback. Cargo
        # normally copies the executable on macOS, even on the same volume.
        linked = Path(self.linked)
        original = linked.read_bytes()
        self.binary.unlink()
        self.binary.write_bytes(original)
        self.assertFalse(linked.samefile(self.binary))
        self.assertIn('U55 binary SHA-256', self.report())
        for wrong in (b'', original[:-1], original[:-1] + b'!', original + b'!'):
            self.binary.write_bytes(wrong)
            with self.subTest(wrong=wrong), self.assertRaises(link_map.Invalid):
                self.report()
        self.binary.write_bytes(original)
        linked.unlink()
        linked.symlink_to(self.binary)
        with self.assertRaises(link_map.Invalid):
            self.report()
        linked.unlink()
        linked.write_bytes(original)
        self.binary.unlink()
        self.binary.symlink_to(linked)
        with self.assertRaises(link_map.Invalid):
            self.report()

    def test_no_lookalike_output_or_stale_map(self):
        linked = Path(self.linked)
        for path in (linked.parent / 'wrong-0123456789abcdef',
                     self.root / linked.name):
            path.write_bytes(self.binary.read_bytes())
            self.args[self.args.index('-o') + 1] = str(path)
            with self.subTest(path=path), self.assertRaises(link_map.Invalid):
                self.report(self.text.replace(self.linked, str(path)))
        self.args[self.args.index('-o') + 1] = self.linked.replace('/deps/', '/./deps/')
        with self.assertRaises(link_map.Invalid):
            self.report()
        self.args[self.args.index('-o') + 1] = self.linked
        self.args.extend(['-o', self.linked])
        with self.assertRaises(link_map.Invalid):
            self.report()
        self.args.pop()
        self.args.pop()
        self.args[self.args.index('-map') + 2] = str(self.log.with_suffix('.old'))
        with self.assertRaises(link_map.Invalid):
            self.report()

    def test_reject_malformed_or_unrelated_map(self):
        for old, new in [
            ('# Path: ', '# Path: /elsewhere'), ('arm64', 'x86_64'),
            ('[  4] ', '[  3] '), ('[  3] _dead', '[  9] _dead'),
            ('# Symbols:', '# Symbols:\n# Symbols:'), ('<<dead>>', '0x0001'),
            ('[  1] _main', '[  0] _main'), ('# Sections:', '# Objects:'),
            (self.dispatch, self.dispatch.replace('deps/', 'other/')),
            ('[  4] ', f'[  5] {self.dispatch}(old.o)\n[  4] '),
            ('[  4] ', f'[  5] {self.linked}.abc.rcgu.o\n[  4] '),
            ('[  0] linker synthesized', '[  8] linker synthesized'),
            ('[  3] _dead', '[  ٣] _dead'),
            (self.dispatch, self.dispatch.replace('deps/', 'deps/.rlib-other/')),
            ('old.o', 'missing.o'), ('old.o', 'wrong/old.o'),
            ('[3](old.o)', '[3](old.o'), ('0x100000010', 'bad-address'),
            ('.abc.rcgu.o', '.other.rcgu.o'), ('# Size File Name', ''),
        ]:
            with self.subTest(change=old), self.assertRaises(ValueError):
                self.report(self.text.replace(old, new))
        with self.assertRaises(ValueError):
            self.report(self.text.split('# Dead')[0])
        for arg in [self.dispatch, self.dispatch.replace('deps/', 'other/')]:
            self.args.append(arg)
            with self.assertRaises(ValueError):
                self.report()
            self.args.pop()
        self.args.insert(0, '/usr/bin/cc')
        with self.assertRaises(ValueError):
            self.report()
        self.args.pop(0)
        self.args.remove(self.dispatch)
        with self.assertRaises(ValueError):
            self.report()

    def private_inputs(self):
        inputs = link_map.inputs
        private = self.root.parent.parent / 'staged, app'
        project = private / inputs.prep.APP
        (project / 'src').mkdir(parents=True)
        (project / 'src/main.rs').write_bytes(b'fn main() {}')
        (project / 'Cargo.toml').write_bytes(b'fixture')
        app = self.events[-2]
        app.update(manifest_path=str(project / 'Cargo.toml'),
                   package_id=inputs.package_id(inputs.APP, '0.1.0', private))
        app['target']['src_path'] = str(project / 'src/main.rs')
        old, = [e for e in self.events[:-2] if e['target']['name'] == 'dispatch']
        self.events.remove(old)
        self.args.remove(self.dispatch)
        for event in self.events[:-2]:
            event['fresh'] = False
        foundation, = [e for e in self.events[:-2] if e['package_id'].endswith('#objc2-foundation@0.2.2')]
        foundation['package_id'] = inputs.package_id('objc2-foundation', '0.2.2', private)
        self.assertIn('staged,%20app/prototypes/shared/objc2-foundation-0.2.2#objc2-foundation@0.2.2',
                      foundation['package_id'])
        self.text = self.text.replace(self.dispatch, foundation['filenames'][0])
        return private, old, foundation

    def test_u77_fresh_release_and_exact_probe_library(self):
        private, _, foundation = self.private_inputs()
        temp = self.root.parent.parent
        directory = temp / 'maps'
        directory.mkdir()
        log = directory / 'release.map'
        self.args[self.args.index(str(self.log))] = str(log)
        self.root.rename(temp / 'pending')

        def command(*args, cwd=None):
            if args[0] == 'rustc':
                return self.root.name.encode()
            if args[0] == 'cargo':
                self.assertEqual(cwd, private / link_map.inputs.prep.APP)
                (temp / 'pending').rename(self.root)
                log.write_text(self.text)
                (directory / 'link-args').write_text(shlex.join(self.args))
                return b''.join(json.dumps(e).encode() + b'\n' for e in self.events)
            self.assertEqual(args[:3], ('xcrun', 'ar', '-t'))
            return b'old.o\nnew.o\n'

        def release():
            return link_map.release(self.root.parent, self.root.name, self.binary.name, directory,
                                    private_root=private)

        with patch.object(link_map, 'command', side_effect=command), \
                patch.object(link_map.sys, 'platform', 'darwin'), \
                patch.object(link_map.inputs.platform, 'machine', return_value='arm64'), \
                patch.object(link_map.inputs.prep, 'verify') as verified, \
                patch.object(link_map.inputs, 'binding', side_effect=lambda e, *_: e['filenames'][0]), \
                patch.object(link_map, 'versions', return_value='fixture') as versions, \
                patch('sys.stdout', io.StringIO()) as output:
            self.assertEqual(release(), (self.binary, sha256(self.binary.read_bytes()).hexdigest(),
                                         Path(foundation['filenames'][0])))
            self.assertEqual(verified.call_count, 2)
            self.assertIn('U77 private release', output.getvalue())
            self.assertNotIn(str(temp), output.getvalue())
            self.assertNotIn('dispatch 0.2.0', output.getvalue())
            for f in directory.iterdir():
                f.unlink()
            with self.assertRaisesRegex(SystemExit, 'fresh target'):
                release()
            self.root.rename(temp / 'pending')
            versions.side_effect = lambda _: log.write_text(self.text.replace('private name', 'stale'))
            with self.assertRaisesRegex(SystemExit, 'Link records changed'):
                release()

    def test_u77_rejects_old_dispatch_wrong_identity_and_stale_link(self):
        private, old, foundation = self.private_inputs()

        def check(events):
            stream = b''.join(json.dumps(e).encode() + b'\n' for e in events)
            libs = link_map.libraries(stream, self.binary, private_root=private)
            with patch.object(link_map.inputs, 'binding', side_effect=lambda e, *_: e['filenames'][0]):
                link_map.release_inputs(stream, self.binary, libs, private_root=private)
            return libs

        libs = check(self.events)
        for events in [[old, *self.events], [foundation, *self.events],
                       [e for e in self.events if e is not foundation]]:
            with self.assertRaises(ValueError):
                check(events)
        registry = link_map.inputs.REGISTRY + '#objc2-foundation@0.2.2'
        for override in [dict(package_id=registry), dict(fresh=True),
                         dict(package_id=foundation['package_id'].replace('staged', 'other'))]:
            with self.assertRaises(ValueError):
                check([e | override if e is foundation else e for e in self.events])
        source = foundation['filenames'][0]
        for args, text in [
            (self.args + [self.dispatch], self.text),
            (self.args + ["/tmp/libobjc2_foundation.rlib"], self.text),
            (self.args, self.text.replace(self.new, "/tmp/libdispatch2.rlib")),
            (self.args + [source], self.text),
            ([p for p in self.args if p != source], self.text),
            (self.args, self.text.replace(source, self.dispatch)),
            (self.args, self.text.replace(source, source.replace('/deps/', '/debug/'))),
            (self.args, self.text.replace(source, '/usr/lib/libSystem.dylib')),
        ]:
            with patch.object(link_map, 'command', return_value=b'old.o\nnew.o\n'), \
                    self.assertRaises(link_map.Invalid):
                link_map.report(text.encode(), args, self.log, self.binary, libs, private=True)

    def test_private_command_and_versions(self):
        def command(*args):
            if args[0] == 'cargo' and args[1] == 'rustc':
                self.assertIn('--locked', args)
                self.assertIn('--offline', args)
                self.assertIn('--release', args)
                self.assertIn(f'link-arg={self.root / "release.map"}', args)
                self.args[self.args.index(str(self.log))] = str(self.root / 'release.map')
                (self.root / 'release.map').write_text(self.text)
                (self.root / 'link-args').write_text(shlex.join(self.args))
                return b''.join(json.dumps(e).encode() + b'\n' for e in self.events)
            return {
                'ar': b'old.o\nnew.o\n', 'otool': LOADS.encode(),
                'rustc': b'rustc 1.90.0 (fixture)', 'cargo': b'cargo 1.90.0 (fixture)',
                'xcodebuild': b'Xcode 16.4\nBuild version 16F6',
                '/usr/bin/clang': b'Apple clang version 17.0.0 (fixture)',
            }[args[1] if args[0] == 'xcrun' else args[0]]

        # Real release stream parser, fixture paths in place of the registry.
        # The dep-info and archive checks run separately in test_verify_apple_inputs.py.
        with patch.object(link_map, 'command', side_effect=command) as calls, \
                patch.object(link_map.inputs, 'binding',
                             side_effect=lambda event, *_: event['filenames'][0]) as checked, \
                patch('sys.stdout', io.StringIO()) as output:
            linked, digest = link_map.release(self.root.parent, self.root.name, self.binary.name, self.root)
            self.assertEqual(linked, self.binary)
            self.assertEqual(digest, sha256(self.binary.read_bytes()).hexdigest())
            self.assertEqual(checked.call_count, 7)
            self.assertEqual(sum(call.args[:2] == ('cargo', 'rustc') for call in calls.call_args_list), 1)
            self.assertIn('verified 146 generated rustc inputs in 7 crates', output.getvalue())
            self.assertIn('SDK 15.2  ld 1115.7.3', output.getvalue())
            self.assertNotIn(str(self.root), output.getvalue())
            with self.assertRaises(SystemExit):  # Reusing files cannot attest a new link.
                link_map.release(self.root.parent, self.root.name, self.binary.name, self.root)

    def test_release_joins_the_seven_generated_archives_by_path_and_identity(self):
        stream = b''.join(json.dumps(e).encode() + b'\n' for e in self.events)
        libs = link_map.libraries(stream, self.binary)
        generated = {path: label for path, label in libs.items() if path != self.dispatch}
        for different in [libs, {k: v for k, v in generated.items() if k != self.new},
                          generated | {self.new: 'dispatch 0.2.0'},
                          {k.replace('/deps/', '/debug/'): v for k, v in generated.items()}]:
            with patch.object(link_map.inputs, 'compare', return_value=different), \
                    self.assertRaises(link_map.Invalid):
                link_map.release_inputs(stream, self.binary, libs)

    def test_release_rejects_redirected_archives_or_swapped_bytes(self):
        stream = b''.join(json.dumps(e).encode() + b'\n' for e in self.events)
        libs = link_map.libraries(stream, self.binary)
        expected = link_map.digests(self.binary, libs)
        for path in [Path(self.new), self.binary]:
            original = path.read_bytes()
            path.write_bytes(original + b'!')
            with patch.object(link_map, 'command', return_value=b'old.o\nnew.o\n'), \
                    self.assertRaises(link_map.Invalid):
                link_map.report(self.text.encode(), self.args, self.log, self.binary, libs,
                                expected=expected)
            path.write_bytes(original)
        for path in [Path(self.new), Path(self.new).with_suffix('.rmeta')]:
            path.unlink()
            path.hardlink_to(self.dispatch)
            with self.assertRaises(link_map.Invalid):
                link_map.libraries(stream, self.binary)
            path.unlink()
            path.write_bytes(b'restored')

    def test_no_driver_details_on_failure(self):
        error = subprocess.CalledProcessError(1, ['cargo', str(self.root)])
        with patch.object(link_map, 'command', side_effect=error), self.assertRaises(SystemExit) as exit:
            link_map.release(self.root.parent, self.root.name, self.binary.name, self.root)
        self.assertNotIn(str(self.root), str(exit.exception))

    def test_exact_release_events(self):
        events = self.events
        unrelated = dict(events[0], target=dict(name='unrelated', kind=['lib']))
        for changes in [events[:-1], events[1:], events[:1] + events,
                        [unrelated] + events,
                        [dict(unrelated, filenames=[str(self.binary)])] + events,
                        events[:-2] + [dict(events[-2], fresh=True), events[-1]],
                        events[:-1] + [dict(events[-1], success=False)],
                        [dict(events[0], target=dict(name=None))] + events[1:],
                        [dict(events[0], profile=dict(test=True, opt_level='3'))] + events[1:],
                        [dict(events[0], package_id='wrong')] + events[1:]]:
            self.events = changes
            with self.assertRaises(ValueError):
                self.report()


if __name__ == '__main__':
    unittest.main()
