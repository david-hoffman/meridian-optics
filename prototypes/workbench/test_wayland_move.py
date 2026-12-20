"""U89. Validate evidence for a live scale change without a compositor."""

from pathlib import Path
import runpy
import unittest
from unittest.mock import Mock


moved_frame = runpy.run_path(Path(__file__).with_name('smoke-wayland.py'))['moved_frame']
BEFORE = b"""wl_output#5.scale(1)
wl_output#9.scale(1)
wl_output#9.scale(2)
wp_fractional_scale_manager_v1#3.get_fractional_scale(new id wp_fractional_scale_v1#4, wl_surface#10)
"""
MOVE = """wl_surface#10.enter(wl_output#9)
wl_surface#10.leave(wl_output#5)
wp_fractional_scale_v1#4.preferred_scale(240)
wl_shm_pool#25.create_buffer(new id wl_buffer#21, 0, 2560, 1640, 10240, 0)
wl_surface#10.attach(wl_buffer#21, 0, 0)
wl_surface#10.commit()
"""


def observe(events, *, before=BEFORE, popup=False):
    log = Mock()
    log.read_bytes.return_value = before + events.encode()
    return moved_frame(log, len(before), 'wl_surface#10', 2, popup=popup)


class WaylandMove(unittest.TestCase):
    def test_workbench_and_candidate_have_separate_sizes(self):
        self.assertEqual(observe(MOVE), (2560, 1640))
        popup = MOVE.replace('2560, 1640, 10240', '664, 66, 2656')
        self.assertEqual(observe(popup, popup=True), (664, 66))
        with self.assertRaises(RuntimeError):
            observe(popup)

    def test_no_stale_or_partial_redraw(self):
        for line in MOVE.splitlines(keepends=True):
            with self.subTest(removed=line), self.assertRaises(RuntimeError):
                observe(MOVE.replace(line, ''), before=BEFORE + MOVE.encode())

    def test_wrong_output_scale_or_surface(self):
        for old, new in [('enter(wl_output#9)', 'enter(wl_output#5)'),
                         ('leave(wl_output#5)', 'leave(wl_output#9)'),
                         ('v1#4', 'v1#7'), ('(240)', '(120)'),
                         ('attach(wl_buffer#21', 'attach(wl_buffer#22'),
                         ('wl_surface#10.commit', 'wl_surface#11.commit'),
                         ('wl_surface#10.commit', 'wl_surface#10.attach(nil, 0, 0)\nwl_surface#10.commit')]:
            with self.subTest(old=old), self.assertRaises(RuntimeError):
                observe(MOVE.replace(old, new))

    def test_replaced_candidate(self):
        for event in ['wl_surface#10.destroy()', 'zwp_input_method_v2#7.get_input_popup_surface(']:
            with self.subTest(event=event), self.assertRaises(RuntimeError):
                observe(event + '\n' + MOVE, popup=True)


if __name__ == '__main__':
    unittest.main()
