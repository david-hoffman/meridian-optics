"""U60. Opt-in local Debian 13 package test for two trusted Linux builds."""

import io
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import tarfile
import tempfile


HERE = Path(__file__).resolve().parent
PILOT = runpy.run_path(str(HERE / 'pilot-deb.py'))
check, run = PILOT['check'], PILOT['run']
BASE = 'debian:13-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0'
HARNESS = 'xvfb xauth dbus-daemon xdotool xclip python3-gi'
CACHE = '-o Dir::Cache::archives=/var/cache/meridian --no-install-recommends'


def dockerfile():
    # Empty build context. The connected stage sees only public prerequisites.
    return f"""FROM {BASE}
RUN mkdir -p /var/cache/meridian/partial && \\
    apt-get -o Acquire::Retries=1 -o APT::Update::Error-Mode=any update && \\
    apt-get {CACHE} -y --download-only install {' '.join(PILOT['DESKTOP_LIBS'])} {HARNESS} && \\
    useradd -m tester && touch /etc/meridian-u60
""".encode()


# The host has no installation subcommand. Only pass this literal to Docker.
# Debian 13 apt rejects a local .deb with --no-download. The separate network
# namespace enforces isolation while apt installs exclusively from local files.
INSTALL = r"""
test -f /.dockerenv && test -f /etc/meridian-u60 && test "$(id -u)" = 0 &&
    test "$(ls /sys/class/net)" = lo && grep -Eq '^NoNewPrivs:[[:space:]]+1$' /proc/self/status ||
    { echo "Expected an isolated private Debian pilot" >&2; exit 1; }
export DEBIAN_FRONTEND=noninteractive
umask 022
mkdir /pilot
cd /pilot
tar --no-same-owner -xf -
offline() { apt-get """ + CACHE + r""" -o Acquire::Retries=0 -y "$@"; }
for name in cargo rustc cc gcc clang make python3 Xvfb; do
    if command -v "$name"; then exit 1; fi
done
# Match the exact host-verified archives before each installation.
verify() { printf '%s  %s\n' "$1" "$2" | sha256sum -c -; }
verify "$1" /pilot/previous.deb
offline install /pilot/previous.deb
# Check library availability before the display or D-Bus tools can mask gaps.
ldconfig -p > cache
for lib in libEGL.so.1 libGL.so.1 libX11.so.6 libX11-xcb.so.1 libXcursor.so.1 libXi.so.6 \
    libXrender.so.1 libXrandr.so.2 libxcb.so.1 libxkbcommon.so.0 libxkbcommon-x11.so.0 \
    libwayland-client.so.0 libwayland-egl.so.1 libdbus-1.so.3; do
    grep -Fq "$lib " cache || { echo "Missing runtime $lib" >&2; exit 1; }
done
dpkg-query -W libgl1-mesa-dri libegl1 libgl1 meridian-workbench-pilot
offline install """ + HARNESS + r"""
for name in cargo rustc cc gcc clang make; do
    if command -v "$name"; then exit 1; fi
done
projects='/home/tester/User files'
install -d -m 700 -o tester -g tester "$projects" /home/tester/runtime
cd "$projects"
printf 'preserve\n' > unrelated
chown tester:tester unrelated
sha256sum unrelated > /pilot/saved
exercise() {
    runuser -u tester -- env -i HOME=/home/tester PATH=/usr/bin:/bin LANG=C.UTF-8 \
        GSETTINGS_BACKEND=memory XDG_SESSION_TYPE=x11 LIBGL_ALWAYS_SOFTWARE=1 \
        WINIT_X11_SCALE_FACTOR=1 LP_NUM_THREADS=2 XDG_RUNTIME_DIR=/home/tester/runtime \
        timeout 70 xvfb-run -a -s '-screen 0 1560x980x24 -nolisten tcp -r' \
        dbus-run-session -- python3 -I -B -c \
        'import runpy,sys; runpy.run_path("/pilot/prototypes/workbench/clean_debian.py")["phase"](sys.argv[1])' "$1"
    sha256sum -c /pilot/saved
    if test "$1" != removed; then
        saved="$1 focus.json"
        test ! -L "$saved" && test -f "$saved" && test "$(stat -c %U "$saved")" = tester || exit 1
        sha256sum "$saved" >> /pilot/saved
    fi
}
exercise fresh
verify "$2" /pilot/candidate.deb
offline install /pilot/candidate.deb
exercise upgrade
verify "$1" /pilot/previous.deb
offline --allow-downgrades install /pilot/previous.deb
exercise rollback
offline purge meridian-workbench-pilot
exercise removed
cat /pilot/saved
"""


def phase(stage):
    """Read-only package checks and desktop launch as the disposable user."""
    check(stage in ('fresh', 'upgrade', 'rollback', 'removed')
          and HERE == Path('/pilot/prototypes/workbench') and os.geteuid() == os.getuid() != 0
          and Path('/etc/meridian-u60').is_file() and Path.cwd() == Path('/home/tester/User files'),
          'Expected private test user in a clean container')
    package = PILOT['PACKAGE']
    records = json.loads(Path('/pilot/records.json').read_bytes())
    version, name, files = records[1 if stage == 'upgrade' else 0]
    if stage == 'removed':
        check(package not in run('dpkg-query', '-W', '-f=${Package}\\n').splitlines(),
              'Package still registered')
        check(not any(os.path.lexists(Path('/') / path) for path in files), 'Package files remain')
    else:
        status = run('dpkg-query', '-W', '-f=${Status} ${Version}', package)
        check(status == 'install ok installed ' + version, 'Wrong installed package version')
        installed = [Path(p) for p in run('dpkg-query', '-L', package).splitlines()]
        check({str(p.relative_to('/')) for p in installed if not p.is_dir()} == files.keys(),
              'Unexpected package inventory')
        for path, digest in files.items():
            item = Path('/') / path
            meta = item.lstat()
            mode = 0o755 if Path(path) == PILOT['EXE'] else 0o644
            check(item.is_file() and not item.is_symlink() and meta.st_uid == meta.st_gid == 0
                  and meta.st_mode & 0o7777 == mode and PILOT['digest'](item.read_bytes()) == digest,
                  'Unexpected package file, ownership or permissions')
    PILOT['desktop']('/', stage, name)


def payload(tmp, sources):
    # Stream only these regular files. No checkout, build caches or user projects.
    archive = tmp / 'private.tar'
    records = []
    binaries = set()
    checksums = []
    with tarfile.open(archive, 'w') as tar:
        def add(name, data):
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))

        for rev, source in enumerate(sources, 1):
            package = PILOT['build'](tmp, source, rev, root_owner=True)
            checksums.append(package.checksum)
            files = package.files
            binaries.add(files[PILOT['EXE']])
            add('previous.deb' if rev == 1 else 'candidate.deb', package.read())
            records.append([package.version, package.name,
                            {str(p): digest for p, digest in files.items()}])
        check(len(binaries) == 2, 'Supply two different workbench builds for the upgrade test')
        add('records.json', json.dumps(records).encode())
        add('examples/singlet.json', (HERE.parents[1] / 'examples/singlet.json').read_bytes())
        for script in ('clean_debian.py', 'pilot-deb.py', 'smoke-x11.py'):
            add('prototypes/workbench/' + script, (HERE / script).read_bytes())
    return archive, checksums


def trial(tmp, archive, checksums):
    # Keep user Docker contexts and credentials out of both calls. Pass proxy
    # names only to the networked prerequisite build. Never print their values.
    docker = ['docker', '--host=unix:///var/run/docker.sock']
    empty = tmp / 'build'
    empty.mkdir()
    env = {'PATH': os.environ['PATH'], 'HOME': str(empty)}
    proxies = ('HTTP_PROXY', 'HTTPS_PROXY', 'NO_PROXY')
    build_env = env | {key: os.environ[key] for key in proxies if key in os.environ}
    flags = [arg for key in proxies for arg in ('--build-arg', key)]
    iid = empty / 'image.id'
    subprocess.run([*docker, 'build', *flags, '--iidfile', iid, '-'],
                   cwd=empty, env=build_env, input=dockerfile(), check=True)
    image = iid.read_text().strip()
    check(re.fullmatch(r'sha256:[0-9a-f]{64}', image), 'Invalid local image ID')
    with archive.open('rb') as stream:
        subprocess.run([*docker, 'run', '-i', '--rm', '--pull=never', '--init', '--network', 'none',
                        '--security-opt=no-new-privileges', image, '/bin/sh', '-euc', INSTALL,
                        'pilot', *checksums],
                       cwd=empty, env=env, stdin=stream, check=True)


def main():
    args = PILOT['parse'](clean=True, description=__doc__)
    check(os.getuid() == os.geteuid() != 0 and run('dpkg', '--print-architecture') == 'amd64',
          'Use an ordinary user on Debian amd64')
    with tempfile.TemporaryDirectory(prefix='meridian-clean-') as directory:
        tmp = Path(directory)
        trial(tmp, *payload(tmp, PILOT['sources'](*args)))


if __name__ == '__main__':
    main()
