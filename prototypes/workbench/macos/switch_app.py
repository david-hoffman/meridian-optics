"""U95. Launch both local Apple pilots and rehearse a reversible replacement."""

from hashlib import sha256
import os
from pathlib import Path
import runpy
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


def rehearse(directory, stock, trial):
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
        if step == 'Stock':
            replace(live, pending, backup)
        elif updated:
            replace(live, backup, pending)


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
    for label, writer, reader in [('Stock', stock, trial), ('Private', trial, stock)]:
        work = directory / label
        work.mkdir(mode=0o700)
        (work / 'Long singlet.json').write_bytes(long['fixture'](long['INITIAL']))
        copies.append(smoke.check_recovery(writer, work, long, reader=reader))
        if digests() != before:
            raise ValueError('Recovery probe executable changed')
    if copies[0] != copies[1]:
        raise ValueError('Recovered copies disagree between builds')
    print('U126 recovery probe SHA-256', *before)
    print('U126 both directions preserved the rejected row 200 gap, source and journal',
          'copy SHA-256', sha256(copies[0]).hexdigest(), flush=True)


def main():
    # The stock pilot enforces the native host and graphical toolchain
    # requirements. Both pilots still perform their full standalone runs.
    stock = app.main()
    with tempfile.TemporaryDirectory(prefix='Meridian Switch ') as tmp:
        work = Path(tmp).resolve()
        build = work / 'Private'
        build.mkdir(mode=0o700)
        trial = private_foundation.run(build, False)
        cross_recovery(work / 'Recovery', smoke.TARGET / 'debug' / smoke.BINARY,
                       build / 'frames/debug' / smoke.BINARY)
        rehearse(work / 'Local session', stock, trial)
    print('U95 local bundles removed. Redistribution review pending.')


if __name__ == '__main__':
    main()
