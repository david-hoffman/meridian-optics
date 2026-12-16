"""Exercise the U33 packaging policy with small fixtures on any host."""

from pathlib import Path
import plistlib
import tempfile
import unittest
from unittest.mock import patch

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
            verify(bundle, source, info, resources)
            with self.assertRaises(FileExistsError):
                stage(bundle, source, '0.1.0', '11.0', resources)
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
            (contents / 'MacOS/test').unlink()
            (contents / 'MacOS/test').symlink_to(source)
            with self.assertRaises(ValueError):
                verify(bundle, source, info, resources)


if __name__ == '__main__':
    unittest.main()
