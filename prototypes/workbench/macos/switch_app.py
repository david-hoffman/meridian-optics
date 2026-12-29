"""U95. Launch both local Apple pilots and rehearse a reversible replacement."""

from contextlib import closing, contextmanager
import fcntl
from hashlib import sha256
import os
from pathlib import Path
import runpy
import select
import signal
import stat
import subprocess
import sys
import tempfile

import apple_notices as notices
import local_app as app
import private_foundation
import smoke


NOTICE = 'THIRD-PARTY-NOTICES.txt'


def replace(live, pending, backup):
    """A two-rename rehearsal in a private, single-writer directory."""
    if backup.exists() or backup.is_symlink():
        raise FileExistsError(backup)
    live.rename(backup)
    try:
        pending.rename(live)
    except OSError:
        backup.rename(live)
        raise


def interrupt_and_recover(live, backup, verify):
    """Rehearse process death during a two-rename switch in the private root."""
    if backup.exists() or backup.is_symlink():
        raise FileExistsError(backup)
    # Do the first rename in a separate process, leaving no exception
    # handler to restore the previous build. Never launch a partial update.
    child = 'import os, sys\nos.rename(sys.argv[1], sys.argv[2])\nos._exit(86)'
    status = subprocess.call([sys.executable, '-I', '-c', child, live, backup], timeout=30)
    if status != 86 or live.exists() or live.is_symlink():
        raise RuntimeError('Expected interruption after moving the live bundle')
    verify(backup)
    backup.rename(live)


def snapshot(work):
    """Bind the U126 reader's checked draft, source and saved copy to their inodes."""
    home = work / 'Home'
    store = home / 'Library/Application Support/meridian-optics/recovery-v1'
    if store.resolve() != store or any(p.stat().st_mode & 0o077 for p in (work, home, store)):
        raise ValueError('Expected an isolated profile without links')
    journal, = store.iterdir()
    if not journal.match('meridian-*.draft') or journal.lstat().st_mode & 0o077:
        raise ValueError('Expected one private recovery journal')

    def identity(path):
        m = path.lstat()
        if not stat.S_ISREG(m.st_mode) or m.st_nlink != 1:
            raise ValueError('Expected regular recovery fixtures without links')
        return m.st_dev, m.st_ino, m.st_mtime_ns, m.st_ctime_ns, sha256(path.read_bytes()).digest()

    return (journal, identity(journal), identity(work / 'Long singlet.json'),
            identity(work / 'Recovered copy.json'))


@contextmanager
def watch_unlock(path):
    # Darwin <sys/event.h> NOTE_FUNLOCK. Python does not always export this flag.
    # Store::inspect takes a nonblocking flock and releases it by closing the file.
    if sys.platform != 'darwin':
        raise RuntimeError('Expected native macOS for the release scan')
    unlock = 0x100
    with (os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW), 'rb') as file,
          closing(select.kqueue()) as queue):
        event = select.kevent(file.fileno(), filter=select.KQ_FILTER_VNODE,
                              flags=select.KQ_EV_ADD | select.KQ_EV_CLEAR, fflags=unlock)
        queue.control([event], 0, 0)

        def observed(timeout):
            events = queue.control([], 1, timeout)
            if not events:
                return False
            change, = events
            if (change.ident != file.fileno() or change.filter != select.KQ_FILTER_VNODE
                    or change.flags & (select.KQ_EV_ERROR | select.KQ_EV_EOF)
                    or change.fflags != unlock):
                raise RuntimeError('Unexpected journal notification')
            return True

        if observed(0):
            raise RuntimeError('Unexpected event before observing the draft')
        yield observed


def check_monitor(directory):
    """Verify the host's actual close notification before testing either app."""
    with tempfile.NamedTemporaryFile(dir=directory) as test:
        path = Path(test.name)
        with watch_unlock(path) as observed:
            path.read_bytes()
            if observed(0):
                raise RuntimeError('Ordinary read triggered a lock event')
            with path.open('rb') as file:
                fcntl.flock(file, fcntl.LOCK_EX | fcntl.LOCK_NB)
            if not observed(2):
                raise RuntimeError('Missing Darwin flock close notification')


def scan_release(binary, record):
    """Interrupt a separate installed instance after it inspected the other build's draft."""
    work, expected = record
    if snapshot(work) != expected:
        raise ValueError('Recovery fixture changed before startup')
    env = {'HOME': str(work / 'Home'), 'TMPDIR': str(work), 'PATH': '/usr/bin:/bin'}
    with watch_unlock(expected[0]) as observed, subprocess.Popen([binary], cwd=work, env=env) as child:
        try:
            if not observed(15) or child.poll() is not None:
                raise RuntimeError('No draft unlock observed with a live release')
        finally:
            # Interrupt only this synthetic process. The normal quit trials are separate.
            child.kill()
            child.wait(timeout=5)
        if child.returncode != -signal.SIGKILL:
            raise RuntimeError('Expected to interrupt the release during recovery startup')
    if snapshot(work) != expected:
        raise ValueError('Recovery fixture changed during release startup')


def rehearse(directory, stock, trial, records):
    directory.mkdir(mode=0o700)
    if (stock.source.name != 'meridian-workbench' or trial.source.name != stock.source.name
            or stock.version != trial.version or stock.digest == trial.digest
            or stock.files != app.resources() or stock.files.keys() != trial.files.keys()
            or stock.files['LICENSE'] != trial.files['LICENSE']):
        raise ValueError('Expected two distinct local builds of the same workbench')
    private = trial.files[NOTICE]
    if notices.bind(trial.source, trial.digest, private.partition(b'\n')[2]) != private:
        raise ValueError('Private notices do not identify the verified executable')

    documents = directory / 'Documents'
    documents.mkdir(mode=0o700)
    fixtures = {name: (app.ROOT.parents[1] / 'examples' / name).read_bytes()
                for name in ('singlet.json', 'achromat.json')}
    for name, data in fixtures.items():
        (documents / name).write_bytes(data)

    installed = directory / 'Applications'
    candidate = directory / 'Candidate'
    backup = directory / 'Previous'
    installed.mkdir(mode=0o700)
    candidate.mkdir(mode=0o700)

    def stage(parent, build):
        return app.bundle_at(parent, build.source, build.version, build.files,
                             release_hash=build.digest)

    live, original = stage(installed, stock)
    pending, update = stage(candidate, trial)

    def check(path, build, info):
        if path.resolve() != path:
            raise ValueError('Unexpected bundle location')
        app.verify(path, build.source, info, build.files, release_hash=build.digest)

    def inspect(updated):
        check(backup if updated else live, stock, original)
        check(live if updated else pending, trial, update)
        if (documents.resolve() != documents or not documents.is_dir()
                or {p.name for p in documents.iterdir()} != fixtures.keys()
                or any(not (documents / k).is_file() or (documents / k).is_symlink()
                       or (documents / k).read_bytes() != v for k, v in fixtures.items())):
            raise ValueError('Local project fixtures changed')

    for step in ('Stock', 'Private', 'Restored'):
        updated = step == 'Private'
        inspect(updated)
        session = directory / step
        session.mkdir(mode=0o700)
        app.launch(session, live)
        inspect(updated)
        print(f'U95 {step} launch, quit, both payloads and two project files verified',
              flush=True)
        if step != 'Stock':
            writer = 'Stock' if updated else 'Private'
            scan_release(live / 'Contents/MacOS/meridian-workbench', records[writer])
            inspect(updated)
            print(f'U03 U05 {step} release unlocked the {writer} probe draft. '
                  'Source, journal and recovered copy unchanged after interruption.', flush=True)
        if step != 'Restored':
            incoming, parked = (backup, pending) if updated else (pending, backup)
            outgoing, info = (trial, update) if updated else (stock, original)
            interrupt_and_recover(live, parked, lambda path: check(path, outgoing, info))
            inspect(updated)
            print(f'R03 {step} recovered after interruption, both builds and projects intact',
                  flush=True)
            replace(live, incoming, parked)


def cross_recovery(directory, stock, trial):
    """U126. Use two test executables. Never inject probe code into a release."""
    def digests():
        result = []
        for path in (stock, trial):
            if path.is_symlink() or not path.is_file() or not os.access(path, os.X_OK):
                raise ValueError('Expected an executable probe file')
            result.append(sha256(path.read_bytes()).hexdigest())
        if result[0] == result[1]:
            raise ValueError('Expected two different recovery probes')
        return result

    before = digests()
    directory.mkdir(mode=0o700)
    long = runpy.run_path(str(app.ROOT.parents[1] / 'tools/long_prescription.py'))
    copies = []
    records = {}
    for label, writer, reader in [('Stock', stock, trial), ('Private', trial, stock)]:
        work = directory / label
        work.mkdir(mode=0o700)
        (work / 'Long singlet.json').write_bytes(long['fixture'](long['INITIAL']))
        failure = smoke.TARGET / f'macos-{label.lower()}-writer-failed-smoke'
        copies.append(smoke.check_recovery(writer, work, long, reader=reader, failure=failure))
        if digests() != before:
            raise ValueError('Recovery probe executable changed')
        records[label] = work, snapshot(work)
    if copies[0] != copies[1]:
        raise ValueError('Recovered copies disagree between builds')
    print('U126 recovery probe SHA-256', *before)
    print('U126 both directions preserved the rejected row 200 gap, source and journal',
          'copy SHA-256', sha256(copies[0]).hexdigest(), flush=True)
    return records


def main():
    # The stock pilot enforces the native host and graphical toolchain
    # requirements. Both pilots still perform their full standalone runs.
    stock = app.main()
    with tempfile.TemporaryDirectory(prefix='Meridian Switch ') as tmp:
        work = Path(tmp).resolve()
        build = work / 'Private'
        build.mkdir(mode=0o700)
        trial = private_foundation.run(build, False)
        records = cross_recovery(work / 'Recovery', smoke.TARGET / 'debug' / smoke.BINARY,
                                 build / 'frames/debug' / smoke.BINARY)
        check_monitor(work)
        rehearse(work / 'Local session', stock, trial, records)
    print('U95 local bundles removed. Redistribution review pending.')


if __name__ == '__main__':
    main()
