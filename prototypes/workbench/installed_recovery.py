"""U125. In the private Debian trial, restore the preceding package's draft."""
from contextlib import suppress
import json
import os
from pathlib import Path
import runpy
import signal

GAPS = {'fresh': '48.93712567890123', 'upgrade': '47.68712567890123'}
# meridian analyze on the example singlet at each gap, 128 rings × 16 azimuths.
SPOTS = {'fresh': 'RMS 25.511 µm', 'upgrade': 'RMS 67.168 µm'}
RAW = '−8.125 mm\t42.8e+ µm'


def check(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def checkpoint(path, source, expected, *, cancelled=False):
    """Check the committed 1.0 model separately from the rejected two-cell paste."""
    check(not path.is_symlink() and path.is_file() and not path.stat().st_mode & 0o077
          and not path.parent.stat().st_mode & 0o077, 'Recovery must stay private')
    record = path.read_bytes()
    magic, metadata, content = record.split(b'\n', 2)
    meta = json.loads(metadata)
    size = meta['model_len']
    paste = b'' if cancelled else RAW.encode()
    check(magic == b'MERIDIAN-RECOVERY-1' and meta['draft'] == (None if cancelled else [1, 0, len(paste)])
          and meta['source'] == (list(os.fsencode(source)) if source else None)
          and (source is not None or meta.get('stamp') is None) and meta.get('beam_len') is None
          and len(content) == size + len(paste) + 8
          and content[size:-8] == paste and json.loads(content[:size]) == expected,
          'Wrong recovery source, model, paste or cell')
    return record


def interrupt(window, smoke, journal, source, expected, executable):
    """Kill only the verified, unreaped child inside the disposable container."""
    before_source, source_stat = source.read_bytes(), source.stat()
    window.gap(smoke['BEST'])
    window.paste(str(expected['surfaces'][1]['gap']))
    window.key('Return')
    window.click(180, 270)
    window.expect('-50')
    window.paste(RAW)
    window.key('Return')
    smoke['await_label']('No cells changed')
    smoke['verify_labels']('No cells changed', smoke['PASTE_ERROR'], entry=smoke['REJECTED_ENTRY'])
    window.key('ctrl+a')
    window.expect(RAW)

    def ready():
        for path in journal.glob('meridian-*.draft'):
            with suppress(FileNotFoundError):
                if RAW.encode() in path.read_bytes():
                    return path

    draft = smoke['wait_for'](ready, 'Missing rejected edit')
    before = checkpoint(draft, source, expected)
    pid = window.process.pid
    check(pid > 1 and Path(f'/proc/{pid}/exe').samefile(executable)
          and os.waitid(os.P_PID, pid, os.WEXITED | os.WNOHANG | os.WNOWAIT) is None,
          'Expected the active installed child')
    os.kill(pid, signal.SIGKILL)
    # The GIO context still owns reaping, even if a later check fails.
    status = os.waitid(os.P_PID, pid, os.WEXITED | os.WNOWAIT)
    check(status.si_code == os.CLD_KILLED and status.si_status == signal.SIGKILL
          and draft.read_bytes() == before, 'Interrupted checkpoint changed')
    check(os.path.samestat(source_stat, source.stat()) and source.read_bytes() == before_source,
          'The interrupted edit reached the original project')
    print('U125 stopped the installed writer after checkpointing', source.name, flush=True)


def restore(window, smoke, journal, source, expected, copy, spot, snapshot):
    wait = smoke['wait_for']

    def paths():
        return set(journal.glob('meridian-*.draft'))

    original, = paths()
    before = checkpoint(original, source, expected)
    untouched = snapshot(source)

    def check_inputs():
        check(snapshot(source) == untouched and original.read_bytes() == before
              and not any(source.parent.glob(source.name + '.meridian-backup-*')),
              'Recovery changed the interrupted project or its checkpoint')

    smoke['await_label']('Recover a session')
    smoke['verify_labels']('Open a copy')
    window.click(415, 455)
    restored, = wait(lambda: paths() - {original}, 'Missing independent recovered session')
    checkpoint(restored, None, expected)
    smoke['verify_labels']('No cells changed', smoke['PASTE_ERROR'], entry=smoke['REJECTED_ENTRY'])
    window.key('ctrl+a')
    window.expect(RAW)
    window.key('Escape')
    window.expect('-50')
    window.gap(expected['surfaces'][1]['gap'])
    wait(lambda: RAW.encode() not in restored.read_bytes(), 'Cancelled paste stayed in the draft')
    checkpoint(restored, None, expected, cancelled=True)
    window.path('ctrl+alt+s', source)
    smoke['await_label']('Save As failed')
    smoke['verify_labels']('Unsaved', spot)
    check_inputs()
    check(paths() == {original, restored}, 'A failed Save As lost the recovered session')
    checkpoint(restored, None, expected, cancelled=True)
    window.gap(expected['surfaces'][1]['gap'])
    check(not os.path.lexists(copy), 'Expected a new recovery destination')
    window.path('ctrl+alt+s', copy)
    wait(copy.is_file, 'No recovered copy')
    wait(lambda: paths() == {original}, 'Expected only the original checkpoint')
    # Publication can precede the frame that relinquishes the Save As dialog.
    smoke['await_label'](copy.name)
    smoke['verify_labels']('Saved', spot, absent=('Unsaved', 'Save As failed'))
    saved = snapshot(copy)
    check(json.loads(saved[-1]) == expected, 'Save As lost the committed edit')
    window.key('ctrl+n')
    smoke['await_label']('Afocal')
    window.path('ctrl+alt+o', copy)
    smoke['await_label'](spot)
    smoke['verify_labels'](copy.name, 'Saved', 'Revision 1', '2048 / 2048 rays', spot)
    window.gap(expected['surfaces'][1]['gap'])
    check(snapshot(copy) == saved and paths() == {original}, 'Reopen changed the copy or journal')
    check_inputs()
    print('U03 refused collision and reopened', copy.name, spot, flush=True)
    print('U125 recovered', copy.name, 'gap', expected['surfaces'][1]['gap'], 'mm', flush=True)


def exercise(pilot, stage, name, snapshot):
    """Run only after clean_debian has checked this stage's installed payload."""
    check(stage in ('fresh', 'upgrade', 'rollback') and Path('/etc/meridian-u60').is_file()
          and Path.cwd() == Path('/home/tester/User files') and os.getuid() == os.geteuid() != 0
          and 'XDG_DATA_HOME' not in os.environ, 'Expected the clean pilot environment')
    smoke = runpy.run_path(str(Path(__file__).with_name('smoke-x11.py')))
    check(smoke['AT_SPI_PYTHON'] == '/usr/bin/python3', 'Expected accessibility checks')
    # Separate profiles let the interrupted entries survive both recoveries.
    try:
        if stage != 'fresh':
            previous = 'fresh' if stage == 'upgrade' else 'upgrade'
            os.environ['XDG_DATA_HOME'] = str(Path.cwd() / f'{previous} data')
            journal, source, expected = profile(previous)
            with pilot['registered_child']('/', stage, name) as pid:
                window = pilot['verified_window']('/', pid, 'GIO', smoke)
                restore(window, smoke, journal, source, expected,
                        Path.cwd() / f'{previous} recovered.json', SPOTS[previous], snapshot)
            del os.environ['XDG_DATA_HOME']
        if stage == 'rollback':
            pilot['desktop']('/', stage, name)
            return
        os.environ['XDG_DATA_HOME'] = str(Path.cwd() / f'{stage} data')

        def writer(window):
            journal, source, expected = profile(stage)
            interrupt(window, smoke, journal, source, expected, Path('/') / pilot['EXE'])

        pilot['desktop']('/', stage, name, after_save=writer)
    finally:
        os.environ.pop('XDG_DATA_HOME', None)


def profile(writer):
    data = Path.cwd() / f'{writer} data'
    check(data == Path(os.environ['XDG_DATA_HOME']), 'Unexpected installed profile')
    source = Path.cwd() / f'{writer} focus.json'
    expected = json.loads(source.read_bytes())
    expected['surfaces'][1]['gap'] = float(GAPS[writer])
    return data / 'meridian-optics/recovery-v1', source, expected
