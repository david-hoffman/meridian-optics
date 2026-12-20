"""U91. Private Debian Xfce child for pilot-deb.py --xfce-menu."""

from contextlib import contextmanager, ExitStack, suppress
import os
from pathlib import Path
import runpy
import select
import signal
import subprocess
import sys
import time


HERE = Path(__file__).resolve().parent
PILOT = runpy.run_path(str(HERE / 'pilot-deb.py'))
SMOKE = runpy.run_path(str(HERE / 'smoke-x11.py'))
check, command, wait_for = PILOT['check'], SMOKE['command'], SMOKE['wait_for']
CONTROL = 'U91 Science menu control'
PREFIX = 'Meridian Optics'


def verify_entries(names, expected):
    check(names.count(CONTROL) == 1, 'Missing or duplicate Science menu control')
    actual = [name for name in names if name.startswith(PREFIX)]
    check(actual == ([expected] if expected else []), f'Unexpected Meridian menu entries {actual}')


def check_selection(selected, expected):
    # The containing Science menu can also be selected. Count only leaf items.
    check(selected == [(expected, True, True)], 'Ambiguous, hidden or inactive menu selection')


def children(node):
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child:
            yield child


def descendants(node):
    for child in children(node):
        yield child
        yield from descendants(child)


def navigate(panel, states, expected):
    def items():
        return [item for item in descendants(panel)
                if item.get_role_name() in ('menu', 'menu item') and item.get_name()]

    def choose(label):
        for index in range(len(items()) + 1):
            command('xdotool', 'key', 'Home' if index == 0 else 'Down')
            time.sleep(0.08)
            selected = [item for item in items() if item.get_state_set().contains(states.SELECTED)]
            if any(item.get_name() == label for item in selected):
                return
        raise RuntimeError(f'Cannot select {label!r} from Applications')

    wait_for(lambda: any(item.get_name() == 'Science' for item in items()), 'No Science menu')
    choose('Science')
    command('xdotool', 'key', 'Right')
    wait_for(lambda: any(item.get_name() == CONTROL for item in items()), 'Science did not open')
    verify_entries([item.get_name() for item in items()], expected)
    if expected is None:
        print('Verified Science menu after removal', flush=True)
        return

    choose(expected)
    current = items()
    verify_entries([item.get_name() for item in current], expected)
    selected = []
    for item in current:
        state = item.get_state_set()
        if item.get_role_name() == 'menu item' and state.contains(states.SELECTED):
            selected.append((item.get_name(), state.contains(states.ENABLED),
                             state.contains(states.SHOWING)))
    check_selection(selected, expected)
    command('xdotool', 'key', 'Return')


def stop(child):
    if child.poll() is None:
        child.terminate()
        try:
            child.wait(timeout=3)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()


@contextmanager
def launched_process(root, pid):
    # The panel owns the child. Only signal an instance of this private
    # executable, through a handle that cannot follow a reused PID.
    fd = os.pidfd_open(pid)
    try:
        proc = Path('/proc') / str(pid)
        check((proc / 'exe').samefile(root / PILOT['EXE']) and proc.stat().st_uid == os.getuid() != 0,
              'Unexpected Xfce launch target')
        poll = select.poll()
        poll.register(fd, select.POLLIN)
        try:
            yield
            check(poll.poll(8000), 'Workbench did not quit')
        finally:
            for sig in (signal.SIGTERM, signal.SIGKILL):
                if poll.poll(0):
                    break
                with suppress(ProcessLookupError):
                    signal.pidfd_send_signal(fd, sig)
                if poll.poll(2000):
                    break
    finally:
        os.close(fd)


def desktop(root, phase, name):
    home = Path.home()
    check(home == Path(os.environ['XDG_RUNTIME_DIR']) == Path(os.environ['TMPDIR'])
          and home.parent == Path('/tmp') and home.name.startswith('meridian-x11-')
          and Path(os.environ['XAUTHORITY']).is_relative_to(home)
          and Path.cwd() == root.parent / 'User files' and root.name == 'Installed optics'
          and os.getuid() == os.geteuid() != 0, 'Expected the private pilot session')
    import gi

    gi.require_version('Atspi', '2.0')
    from gi.repository import Atspi

    # Keep Science populated after removal, even on a desktop with no other science apps.
    apps = home / '.local/share/applications'
    apps.mkdir(parents=True)
    (apps / 'control.desktop').write_text(
        f'[Desktop Entry]\nType=Application\nName={CONTROL}\nExec=/usr/bin/false\nCategories=Science;\n')
    panel = home / '.config/xfce4/xfconf/xfce-perchannel-xml/xfce4-panel.xml'
    panel.parent.mkdir(parents=True)
    panel.write_text("""<channel name="xfce4-panel" version="1.0">
  <property name="configver" type="int" value="2"/>
  <property name="panels" type="array">
    <value type="int" value="1"/>
    <property name="panel-1" type="empty">
      <property name="position" type="string" value="p=6;x=0;y=0"/>
      <property name="plugin-ids" type="array"><value type="int" value="1"/></property>
    </property>
  </property>
  <property name="plugins" type="empty">
    <property name="plugin-1" type="string" value="applicationsmenu"/>
  </property>
</channel>""")
    PILOT['registration'](root, phase, name)
    command('gdbus', 'call', '--session', '--dest', 'org.a11y.Bus', '--object-path',
            '/org/a11y/bus', '--method', 'org.freedesktop.DBus.Properties.Set',
            'org.a11y.Status', 'IsEnabled', '<true>')
    with ExitStack() as cleanup:
        wm = subprocess.Popen(['xfwm4', '--compositor=off'])
        cleanup.callback(stop, wm)
        app = subprocess.Popen(['xfce4-panel', '--disable-wm-check'])
        cleanup.callback(stop, app)
        bus = Atspi.get_desktop(0)
        menu = wait_for(lambda: next((a for a in children(bus) if a.get_process_id() == app.pid
                                     and a.get_name() == 'xfce4-panel'), None), 'No Xfce panel')
        wait_for(lambda: any(i.get_name() == 'Applications' for i in descendants(menu)),
                 'Missing Applications button')
        command('xfce4-popup-applicationsmenu')
        navigate(menu, Atspi.StateType, None if phase == 'removed' else name)
        if phase == 'removed':
            return
        wid, = command('xdotool', 'search', '--sync', '--onlyvisible', '--name',
                       'Meridian Optics').splitlines()
        pid = int(command('xdotool', 'getwindowpid', wid))
        with launched_process(root, pid):
            window = PILOT['keyboard_trial'](root, phase, pid, 'Xfce')
            check(window.id == wid, 'Unexpected workbench window')
            if phase != 'fresh':
                prior = 'fresh' if phase == 'upgrade' else 'upgrade'
                check(Path(f'{prior} focus.json').read_bytes() == Path(f'{phase} focus.json').read_bytes(),
                      'Reopened prescription changed on disk')
            window.key('alt+F4')


if __name__ == '__main__':
    desktop(Path(sys.argv[1]), *sys.argv[2:])
