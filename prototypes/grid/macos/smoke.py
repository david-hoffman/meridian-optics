"""Exercise the grid in a real eframe window. All scripted input stays inside the app."""
import argparse
from pathlib import Path
import platform
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib


ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / 'target'
BINARY = 'meridian-grid-probe'
CAPTURES = ('initial', 'last-row', 'invalid', 'narrow')


def build(tmp):
    # Keep the regular binary and checkout intact. Reuse the grid's locked
    # dependency build. Only the temporary crate sees the extra test module.
    project = tmp / 'grid'
    project.mkdir()
    # Keep the relative Cargo override and the nested probe's module path.
    (tmp / 'shared').symlink_to(ROOT.parent / 'shared', target_is_directory=True)
    for name in ('Cargo.toml', 'Cargo.lock'):
        shutil.copyfile(ROOT / name, project / name)
    source = project / 'src/bin' / BINARY
    grid = source / 'grid'
    grid.mkdir(parents=True)
    (grid.parents[1] / 'shared').symlink_to(ROOT.parent / 'shared', target_is_directory=True)
    original = (ROOT / 'src/main.rs').read_text(encoding='utf-8')
    (grid / 'mod.rs').write_text(original + '\npub(crate) mod probe;\n', encoding='utf-8')
    shutil.copyfile(ROOT / 'src/view.rs', grid / 'view.rs')
    shutil.copyfile(ROOT / 'macos/probe.rs', grid / 'probe.rs')
    (source / 'main.rs').write_text(
        '#[allow(dead_code)] mod grid;\nfn main() -> eframe::Result { grid::probe::run() }\n',
        encoding='utf-8',
    )
    subprocess.run(['cargo', 'build', '--offline', '--locked', '--bin', BINARY,
                    '--target-dir', TARGET], cwd=project, check=True)


def png(rgb, width, height):
    def chunk(tag, payload):
        return (struct.pack('>I', len(payload)) + tag + payload
                + struct.pack('>I', zlib.crc32(tag + payload)))
    stride = 3 * width
    rows = b''.join(b'\0' + rgb[i:i+stride] for i in range(0, len(rgb), stride))
    header = struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0)
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', header)
            + chunk(b'IDAT', zlib.compress(rows)) + chunk(b'IEND', b''))


def capture(tmp, name):
    image, = tmp.glob(f'{name}-*.rgb')
    width, height = map(int, image.stem.rsplit('-', 2)[1:])
    rgb = image.read_bytes()
    if len(rgb) != 3 * width * height or min(width, height) < 100:
        raise ValueError(f'Invalid buffer for {name}')
    return png(rgb, width, height)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--linux-control', action='store_true',
                        help='run the same harness on an isolated Linux test display')
    args = parser.parse_args()
    expected_os = 'linux' if args.linux_control else 'darwin'
    if sys.platform != expected_os:
        parser.error(f'expected {expected_os}, found {sys.platform}')
    version = platform.release() if args.linux_control else platform.mac_ver()[0]
    host = f'{platform.system()} {version} {platform.machine()}'
    print(host, flush=True)
    TARGET.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TARGET) as directory:
        tmp = Path(directory)
        build(tmp)
        try:
            result = subprocess.run([TARGET / 'debug' / BINARY], cwd=tmp, timeout=30,
                                    stdout=subprocess.PIPE, encoding='utf-8')
        except subprocess.TimeoutExpired as exc:
            print((exc.stdout or b'').decode('utf-8', errors='replace'))
            raise
        print(result.stdout, end='')
        result.check_returncode()
        if 'Grid probe complete' not in result.stdout:
            raise RuntimeError('Window closed before completing the walkthrough')
        output = TARGET / ('linux-control' if args.linux_control else 'macos-smoke')
        output.mkdir(exist_ok=True)
        for name in CAPTURES:
            (output / f'{name}.png').write_bytes(capture(tmp, name))
        (output / 'probe.txt').write_text(f'{host}\n{result.stdout}', encoding='utf-8')
        print(f'Verified {len(CAPTURES)} native frames in {output}')


if __name__ == '__main__':
    main()
