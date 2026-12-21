"""U145. Validate KWin decoration negotiation and fresh resize buffers."""
from pathlib import Path
import runpy
import unittest

_probe = runpy.run_path(Path(__file__).with_name('smoke-kwin.py'))
check_registry = _probe['check_registry']
resized = _probe['resized']

REGISTRY = '''\
wl_registry#2.global(5, "zxdg_decoration_manager_v1", 1)
wl_registry#2.global(29, "org_kde_kwin_server_decoration_manager", 1)
wl_registry#2.global(30, "org_kde_kwin_blur_manager", 1)
wl_registry#2.bind(5, "zxdg_decoration_manager_v1", 1, new id [unknown]#14)
wl_registry#2.bind(30, "org_kde_kwin_blur_manager", 1, new id [unknown]#35)
zxdg_decoration_manager_v1#14.get_toplevel_decoration(new id zxdg_toplevel_decoration_v1#32, xdg_toplevel#31)
zxdg_toplevel_decoration_v1#32.set_mode(2)
zxdg_toplevel_decoration_v1#32.configure(2)
'''
PREFIX = '''\
wl_compositor#3.create_surface(new id wl_surface#28)
xdg_wm_base#13.get_xdg_surface(new id xdg_surface#30, wl_surface#28)
xdg_surface#30.get_toplevel(new id xdg_toplevel#31)
'''


def frame(width=1280, height=820, buffer=44, surface=28, stride=None):
    stride = stride or width * 4
    return (f'xdg_toplevel#31.configure({width}, {height}, array[8])\n'
            f'wl_shm_pool#49.create_buffer(new id wl_buffer#{buffer}, 0, '
            f'{width}, {height}, {stride}, 0)\n'
            f'wl_surface#{surface}.attach(wl_buffer#{buffer}, 0, 0)\n'
            f'wl_surface#{surface}.commit()\n')


class KWinProtocol(unittest.TestCase):
    def test_registry_negotiation_and_reduced_mode(self):
        self.assertEqual(check_registry(REGISTRY, False), (True, True))
        reduced = ''.join(line for line in REGISTRY.splitlines(True) if 'bind(30,' not in line)
        self.assertEqual(check_registry(reduced, True), (True, False))
        absent = ''.join(line for line in reduced.splitlines(True) if 'global(30,' not in line)
        for private in (False, True):
            self.assertEqual(check_registry(absent, private), (False, False))
        with self.assertRaises(RuntimeError):
            check_registry(REGISTRY, True)
        legacy = 'wl_registry#2.bind(29, "org_kde_kwin_server_decoration_manager", 1, new id [unknown]#36)'
        for bad in (REGISTRY + legacy, reduced,
                    REGISTRY.replace('org_kde_kwin_server_decoration_manager', 'palette_manager'),
                    REGISTRY.replace('bind(5,', 'bind(6,'),
                    REGISTRY.replace('wl_registry#2.bind(5,', 'wl_registry#3.bind(5,'),
                    REGISTRY.replace('configure(2)', 'configure(1)'),
                    REGISTRY.replace('#32.configure', '#33.configure'),
                    REGISTRY.replace('#14.get_toplevel', '#15.get_toplevel')):
            with self.subTest(bad=bad), self.assertRaises(RuntimeError):
                check_registry(bad, False)

    def test_resize_requires_configured_size_fresh_buffer_and_main_surface(self):
        good = PREFIX + frame()
        self.assertTrue(resized(good, 1280, 820))
        # Polling after the click must ignore the initial frame at the same size.
        self.assertFalse(resized(good, 1280, 820, len(good)))
        self.assertTrue(resized(good + frame(), 1280, 820, len(good)))
        for bad in (good.replace('1280, 820, array[8]', '1279, 820, array[8]'),
                    good.replace('0, 1280, 820, 5120, 0', '0, 1279, 820, 5116, 0'),
                    good.replace('wl_buffer#44, 0, 0)', 'wl_buffer#45, 0, 0)'),
                    good.replace('wl_surface#28.attach', 'wl_surface#29.attach'),
                    good.replace('wl_surface#28.commit', 'wl_surface#29.commit'),
                    good.replace('#31.configure', '#32.configure'),
                    good.replace('wl_surface#28.commit()', 'wl_surface#28.attach(nil, 0, 0)\n'
                                 'wl_surface#28.commit()'),
                    PREFIX + 'wl_surface#28.commit()\n' + frame().split('wl_surface#28.commit')[0]):
            with self.subTest(bad=bad):
                self.assertFalse(resized(bad, 1280, 820))


if __name__ == '__main__':
    unittest.main()
