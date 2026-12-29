"""U49 and U65. Prepare private Linux sources without the two unused KDE clients."""
import argparse
from hashlib import sha256
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[2]
APP = Path("prototypes/workbench")
SHARED = Path("prototypes/shared")
WINIT = SHARED / "winit"
MISC = SHARED / "wayland-protocols-misc"
ATSPI = SHARED / "accesskit_atspi_common"
TARGET = "x86_64-unknown-linux-gnu"
CRATE = "winit-0.30.13"
ARCHIVE_SHA256 = "a6755fa58a9f8350bd1e472d4c3fcc25f824ec358933bba33306d0b63df5978d"
REVISION = "e9809ef54b18499bb4f2cac945719ecc2a61061b"
MISC_CRATE = "wayland-protocols-misc-0.3.12"
MISC_ARCHIVE_SHA256 = "6e9567599ef23e09b8dad6e429e5738d4509dfc46b3b21f32841a304d16b29c8"
MISC_REVISION = "a3d7927d87799b2955bf491b51c7c2a3a82da661"
MISC_SHA256 = "7f416545887fe301a17a111c0f96bb887f7df9815d6feebae5e5ce0f7ae33835"
STOCK_MANIFEST = "6bbf0ee510fca8efa102df573f7234d9c1455dda2494d3063bac7f374c38fb11"
STOCK_LOCK = "ae8e000f85b36cad69c7a09c67752d37fea838adafb59da993bf191bfbd10cf6"
ATSPI_SHA256 = "bc99e0e16ab3fd8e68f8b584b63091ef5f713f1e9eeda536060b448d3c15f776"
MANIFEST_SHA256 = "fc1f1b443ab16b35f94de89e20c599ce8870a4e2b45ed7958b29c2e5e3906a3d"
LOCK_SHA256 = "87b6ed9b56b21d12efc96c5ad28f6d982768ac05a672abe9cfcd968908f5c1cf"
WINIT_SHA256 = "303e06b149b7adedb6942092d0df88f857c17f403c3de4743bf5620a042e1637"
# Pin the project license, local crate manifests and toolchain. First-party
# Rust sources, catalog data and examples come from the trusted checkout.
BUILD_FILES = {
    "LICENSE": "6b7374bc2addd2ed147feb6096f22360ac9795caa84ba4deef107379b4f0a788",
    "rust-toolchain.toml": "c33d1f0b1b8fda448bea32d7dc867aa64947c87169fd9de7122ffccad1dd80f9",
    "crates/meridian-core/Cargo.toml": "7020411a0f0b53ba526146e6b415c2d1861d14e11152eaf40ec40bb6c531c906",
    "crates/meridian-project/Cargo.toml": "63ff682828f61be25cfc7f53a23c81fb24123573f915351325f24ed55922b8b9",
}
APPLICATION_FILES = (
    *map(Path, BUILD_FILES), Path("data/glass/records.csv"), SHARED / "system_fonts.rs",
    Path("examples/blank.json"), Path("examples/crown.json"), Path("examples/singlet.json"),
    Path("examples/achromat.json"),
)
# Unit tests embed this input. Older private release trees did not stage it.
TEST_FILES = (Path("data/validation/critical-angle.json"),)
APPLICATION_TREES = (Path("crates/meridian-core/src"), Path("crates/meridian-project/src"), APP / "src")
WAYLAND = "src/platform_impl/linux/wayland"
CHANGES = f"""Meridian U49 private Linux build. Modified winit 0.30.13.
Source: https://static.crates.io/crates/winit/{CRATE}.crate
Archive SHA-256: {ARCHIVE_SHA256}
Upstream: https://github.com/rust-windowing/winit/tree/{REVISION}
See LICENSE (Apache-2.0) and the W3C notices in src/keyboard.rs.

Cargo.toml and Cargo.toml.orig omit the Plasma dependency and feature edge.
Under {WAYLAND}, types/mod.rs, state.rs and
window/state.rs omit the KWin client, manager, bindings and effect state.
The Wayland set_blur entry point is retained as a no-op.
Omitted files: types/kwin_blur.rs under the same directory, the upstream
development Cargo.lock, example PNGs and documentation SVGs. This source
tree is only for the workbench. Do not package or publish it.
"""

MISC_CHANGES = f"""Meridian U65 private Linux build. Modified wayland-protocols-misc 0.3.12.
Source: https://static.crates.io/crates/wayland-protocols-misc/{MISC_CRATE}.crate
Archive SHA-256: {MISC_ARCHIVE_SHA256}
Upstream: https://github.com/Smithay/wayland-rs/tree/{MISC_REVISION}/wayland-protocols-misc
See LICENSE.txt (MIT) and the notices in the retained XML files.

Removed the KDE server_decoration module from src/lib.rs. Omitted
protocols/server-decoration.xml and the upstream development Cargo.lock.
The GTK primary selection, input method and virtual keyboard protocols
are unchanged. This source tree is only for the workbench. Do not
package or publish it.
"""


def checked(raw, digest, item):
    if sha256(raw).hexdigest() != digest:
        raise ValueError(f"Unreviewed {item}")
    return raw


def read(path):
    if path.resolve() != path or not path.is_file():
        raise ValueError(f"Expected a regular file at {path}")
    return path.read_bytes()


def archive_files(raw, crate, digest, revision, source_path):
    # Verify before opening. Never extract tar paths, links or file permissions.
    files = {}
    with tarfile.open(fileobj=io.BytesIO(checked(raw, digest, crate)), mode="r:gz") as tar:
        for member in tar:
            path = Path(member.name)
            if (not member.isfile() or path.parts[:1] != (crate,) or ".." in path.parts
                    or path.as_posix() != member.name or len(path.parts) < 2):
                raise ValueError(f"Unexpected {crate} entry {member.name}")
            name = path.relative_to(crate).as_posix()
            if name in files:
                raise ValueError(f"Duplicate {name}")
            if name != "Cargo.lock" and path.suffix not in {".png", ".svg"}:
                files[name] = tar.extractfile(member).read()
    expected = {"git": {"sha1": revision}, "path_in_vcs": source_path}
    if json.loads(files[".cargo_vcs_info.json"]) != expected:
        raise ValueError(f"Unexpected {crate} provenance")
    return files


def upstream(raw):
    return archive_files(raw, CRATE, ARCHIVE_SHA256, REVISION, "")


def patched_misc(raw):
    files = archive_files(raw, MISC_CRATE, MISC_ARCHIVE_SHA256, MISC_REVISION, MISC.name)
    # The final module occupies lines 104–116 of this exact crate.
    del files["protocols/server-decoration.xml"]
    lines = files["src/lib.rs"].splitlines(keepends=True)
    header = b"// Modified by Meridian U65 to omit KDE server decoration. See MERIDIAN-CHANGES.txt.\n"
    files["src/lib.rs"] = header + b"".join(lines[:103])
    files["MERIDIAN-CHANGES.txt"] = MISC_CHANGES.encode()
    return files


def patched(raw):
    files = upstream(raw)
    # Inclusive line ranges in the exact archive above. No fuzzy matching or
    # upstream implementation copied into the preparation tool.
    def change(name, *edits):
        lines = files[name].splitlines(keepends=True)
        for start, stop, replacement in reversed(edits):
            lines[start-1:stop] = [replacement]
        prefix = b"#" if name.startswith("Cargo.") else b"//"
        header = prefix + b" Modified by Meridian U49 to omit KDE blur. See MERIDIAN-CHANGES.txt.\n"
        files[name] = header + b"".join(lines)

    change("Cargo.toml", (103, 103, b""), (290, 294, b""))
    change("Cargo.toml.orig", (66, 66, b""), (278, 280, b""))
    del files[f"{WAYLAND}/types/kwin_blur.rs"]
    change(f"{WAYLAND}/types/mod.rs", (4, 4, b""))
    change(f"{WAYLAND}/state.rs", (32, 32, b""), (109, 110, b""), (179, 179, b""))
    change(f"{WAYLAND}/window/state.rs",
           (8, 8, b"use tracing::warn;\n"), (31, 31, b""), (38, 38, b""),
           (146, 147, b""), (187, 188, b""),
           (1080, 1095, b"    pub fn set_blur(&mut self, _blurred: bool) {}\n"),
           (1152, 1155, b""))
    files["MERIDIAN-CHANGES.txt"] = CHANGES.encode()
    return files


def pair(manifest, lock):
    checked(manifest, STOCK_MANIFEST, "workbench manifest")
    checked(lock, STOCK_LOCK, "workbench lockfile")
    # Retain U30. Replace the two registry sources with private path
    # overrides, then remove Plasma and its sole edge. No re-resolution.
    manifest += b'winit = { path = "../shared/winit" }\n'
    manifest += b'wayland-protocols-misc = { path = "../shared/wayland-protocols-misc" }\n'
    packages = lock.split(b"[[package]]\n")
    packages.remove(next(p for p in packages if p.startswith(b'name = "wayland-protocols-plasma"\n')))
    for name in (WINIT.name, MISC.name):
        i = next(i for i, p in enumerate(packages) if p.startswith(f'name = "{name}"\n'.encode()))
        lines = packages[i].splitlines(keepends=True)
        del lines[2:4]
        if name == WINIT.name:
            lines.remove(b' "wayland-protocols-plasma",\n')
        packages[i] = b"".join(lines)
    return manifest, b"[[package]]\n".join(packages)


def tree_digest(directory):
    digest = sha256()
    for path in sorted(directory.rglob("*")):
        if path.is_symlink() or not (path.is_file() or path.is_dir()):
            raise ValueError(f"Unexpected path {path}")
        if path.is_file():
            name = path.relative_to(directory).as_posix().encode()
            digest.update(name + b"\0" + sha256(path.read_bytes()).digest())
    return digest.hexdigest()


# Sorted Linux normal/build package, version and feature sets. Cargo can
# report separate host and target features for the same package.
GRAPH_SHA256 = "3de5ddc43b5f150c96ccabeb632f6acba54df78182b1ecf064477ee0a6313c79"


def verify_graph(root):
    locations = {
        "meridian-workbench": APP,
        "meridian-core": Path("crates/meridian-core"),
        "meridian-project": Path("crates/meridian-project"),
        "accesskit_atspi_common": ATSPI,
        "winit": WINIT,
        "wayland-protocols-misc": MISC,
    }
    output = subprocess.check_output(
        ["cargo", "tree", "--locked", "--offline", "--color", "never", "--target", TARGET,
         "--edges", "normal,build", "--prefix", "none", "--format", "{p}\t{f}"],
        text=True, cwd=root / APP,
        env=dict(os.environ, CARGO_HOME=str(cargo_home()), CARGO_TARGET_DIR=str(root / APP / "target")),
    )
    rows = set()
    for line in output.splitlines():
        package, features = line.removesuffix(" (*)").split("\t")
        name, version, *location = package.removesuffix(" (proc-macro)").split(maxsplit=2)
        expected = [f"({root / locations[name]})"] if name in locations else []
        if location != expected:
            raise ValueError(f"Unexpected path for {name}")
        rows.add(f"{name} {version}\t{features}")
    checked("\n".join(sorted(rows)).encode(), GRAPH_SHA256, "Linux dependency graph")


def verify(root):
    checked(read(root / APP / "Cargo.toml"), MANIFEST_SHA256, "Linux manifest")
    checked(read(root / APP / "Cargo.lock"), LOCK_SHA256, "Linux lockfile")
    for name, digest in BUILD_FILES.items():
        checked(read(root / name), digest, name)
    for package, expected in ((WINIT, WINIT_SHA256), (MISC, MISC_SHA256), (ATSPI, ATSPI_SHA256)):
        path = root / package
        if path.resolve() != path or tree_digest(path) != expected:
            raise ValueError(f"Unexpected patched package {package}")
    verify_graph(root)


def stage(root, archive, misc_archive):
    # Only the local sources needed for this application, its tests and
    # the U30 dependency. Never copy a Cargo target, configuration or binary.
    files = [*APPLICATION_FILES, *TEST_FILES]
    for folder in (*APPLICATION_TREES, ATSPI):
        directory = ROOT / folder
        if directory.resolve() != directory or not directory.is_dir():
            raise ValueError(f"Expected source directory {directory}")
        for path in directory.rglob("*"):
            if path.is_symlink() or not (path.is_file() or path.is_dir()):
                raise ValueError(f"Unexpected source path {path}")
            if path.is_file():
                if folder != ATSPI and path.suffix != ".rs":
                    raise ValueError(f"Unexpected application asset {path}")
                files.append(path.relative_to(ROOT))

    def write(name, raw):
        dest = root / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        with dest.open("xb") as handle:
            handle.write(raw)

    for name in files:
        write(name, read(ROOT / name))
    manifest, lock = pair(read(ROOT / APP / "Cargo.toml"), read(ROOT / APP / "Cargo.lock"))
    write(APP / "Cargo.toml", manifest)
    write(APP / "Cargo.lock", lock)
    for name, raw in patched(read(archive)).items():
        write(WINIT / name, raw)
    for name, raw in patched_misc(read(misc_archive)).items():
        write(MISC / name, raw)
    verify(root)


def cargo_home():
    return Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")).resolve()


def prepare(destination):
    if destination.exists() or destination.is_symlink():
        raise ValueError("Choose a new destination")
    dest = destination.resolve()
    cache = cargo_home()
    if dest.is_relative_to(ROOT) or dest.is_relative_to(cache):
        raise ValueError("Choose a destination outside the checkout and Cargo home")

    def archive(crate):
        archives = list(cache.glob(f"registry/cache/*/{crate}.crate"))
        if len(archives) != 1 or not archives[0].is_file():
            raise ValueError(f"Expected one cached {crate}.crate. Fetch the locked Linux target first")
        return archives[0]

    with tempfile.TemporaryDirectory(prefix=".meridian-", dir=dest.parent) as scratch:
        root = Path(scratch) / "source"
        root.mkdir(mode=0o700)
        stage(root, archive(CRATE), archive(MISC_CRATE))
        # An exclusive mkdir protects a destination created during preparation.
        dest.mkdir(mode=0o700)
        try:
            root.replace(dest)
        except OSError:
            dest.rmdir()
            raise
    return dest


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    try:
        result = prepare(args.destination)
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Preparation failed: {exc}")
    print(f"Private Linux source experiment in {result / APP}. Redistribution remains on hold.")
