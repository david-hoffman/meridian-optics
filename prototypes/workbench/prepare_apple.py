"""U77. Prepare a private workbench with Foundation 0.2.2 using dispatch2, offline."""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from notices import OBJC_MIT
from prepare_linux import (
    APP, ATSPI, ATSPI_SHA256, BUILD_FILES, ROOT, SHARED, STOCK_LOCK, STOCK_MANIFEST,
    TARGET as LINUX, archive_files, cargo_home, checked, read, tree_digest,
)

CRATE = "objc2-foundation-0.2.2"
FOUNDATION = SHARED / CRATE
ARCHIVE_SHA256 = "0ee638a5da3799329310ad4cfa62fbf045d5f56e3ef5ba4149e7452dcf89d5a8"
REVISION = "e282618be4c3a3b9542957e0c8540e9588472ce8"
UPSTREAM = "framework-crates/objc2-foundation"
FOUNDATION_SHA256 = "e4b52af21df017a12a06442adf25d756f5564e8116636d50b745bbeff2d52e0e"
MANIFEST_SHA256 = "b00ce87b2a20830d36bf322ecdab5716cd54fe5a0614115f6a31e8dc6771ed2e"
LOCK_SHA256 = "7a99261477090e73431ecda961572eb655a095ff46509a8fef848eedab694856"
# Both Darwin graphs equal the stock package/feature rows minus dispatch 0.2.0.
APPLE = ("aarch64-apple-darwin", "x86_64-apple-darwin")
APPLE_GRAPH = "4075e4cafd547565cb7eed825528067316b9719dc9968e39f5015349fa292f0a"
LINUX_GRAPH = "2aa5f1e055c349eada504b87e76da17d258ed6f16bfd06a7a831a0a822f0c450"
CHANGES = f"""Meridian U77 private workbench. Do not publish or distribute.
Source: https://static.crates.io/crates/objc2-foundation/{CRATE}.crate
Archive SHA-256: {ARCHIVE_SHA256}
Upstream: https://github.com/madsmtm/objc2/tree/{REVISION}/{UPSTREAM}
LICENSE.txt reproduces the historical objc2 MIT text from the workbench
notices collector. Separate Apple SDK provenance review remains open.

Cargo.toml, Cargo.toml.orig and Cargo.modified.toml keep the dispatch
feature and replace its dispatch 0.2.0 dependency with dispatch2 =0.3.1.
Marked this private crate unpublished and raised its minimum Rust to 1.71.
Omitted the upstream development Cargo.lock. In src/thread.rs, run_on_main
checks the original marker inside the dispatch2 callback. No changes to
generated bindings, public signatures or marker layouts.
"""


def patched(raw):
    files = archive_files(raw, CRATE, ARCHIVE_SHA256, REVISION, UPSTREAM)
    for name in ("Cargo.toml", "Cargo.toml.orig", "Cargo.modified.toml"):
        data = files[name].replace(b'[package]\n', b'[package]\npublish = false\n')
        data = data.replace(b'rust-version = "1.60"', b'rust-version = "1.71"')
        data = data.replace(b'"dep:dispatch"', b'"dep:dispatch2"')
        data = data.replace(b'[dependencies.dispatch]\nversion = "0.2.0"',
                            b'[dependencies.dispatch2]\nversion = "=0.3.1"\n'
                            b'default-features = false\nfeatures = ["alloc", "objc2"]')
        data = data.replace(b'dispatch = { version = "0.2.0",',
                            b'dispatch2 = { version = "=0.3.1", default-features = false, '
                            b'features = ["alloc", "objc2"],')
        files[name] = b"# Modified by Meridian U77. See MERIDIAN-CHANGES.txt.\n" + data

    # Replace only lines 112–121 of the pinned source, inside the existing cfg.
    lines = files["src/thread.rs"].splitlines(keepends=True)
    lines[111:121] = [b"""    // Meridian U77. Ignore the objc2 0.6 marker and check our own.
    // Report failure after returning from the synchronous C callback.
    dispatch2::run_on_main(|_| MainThreadMarker::new().map(f))
        .expect("dispatch2 did not reach the Foundation main thread")
"""]
    files["src/thread.rs"] = b"".join(lines)
    files["LICENSE.txt"] = OBJC_MIT.encode()
    files["MERIDIAN-CHANGES.txt"] = CHANGES.encode()
    return files


def pair(manifest, lock):
    checked(manifest, STOCK_MANIFEST, "workbench manifest")
    checked(lock, STOCK_LOCK, "workbench lockfile")
    manifest += f'objc2-foundation = {{ path = "../shared/{CRATE}" }}\n'.encode()
    # Change only Foundation 0.2.2. Keep 0.3.2 and the locked dispatch2 intact.
    parts = lock.split(b"[[package]]\n")
    parts.remove(next(p for p in parts if p.startswith(b'name = "dispatch"\n')))
    prefix = b'name = "objc2-foundation"\nversion = "0.2.2"\n'
    i = next(i for i, p in enumerate(parts) if p.startswith(prefix))
    lines = parts[i].splitlines(keepends=True)
    del lines[2:4]  # Registry source and checksum become a pinned path tree.
    lines[lines.index(b' "dispatch",\n')] = b' "dispatch2",\n'
    parts[i] = b"".join(lines)
    return manifest, b"[[package]]\n".join(parts)


def graph(root, target):
    locations = {"meridian-workbench": APP, "meridian-core": Path("crates/meridian-core"),
                 "meridian-project": Path("crates/meridian-project"),
                 "accesskit_atspi_common": ATSPI}
    output = subprocess.check_output(
        ["cargo", "tree", "--locked", "--offline", "--color", "never", "--target", target,
         "--edges", "normal,build", "--prefix", "none", "--format", "{p}\t{f}"],
        cwd=root / APP, text=True, encoding="utf-8",
        env=dict(os.environ, CARGO_HOME=str(cargo_home()), CARGO_TARGET_DIR=str(root / APP / "target")),
    )
    rows = set()
    for line in output.splitlines():
        package, features = line.removesuffix(" (*)").split("\t")
        name, version, *location = package.removesuffix(" (proc-macro)").split(maxsplit=2)
        path = locations.get(name)
        if (name, version) == ("objc2-foundation", "v0.2.2"):
            path = FOUNDATION
        if location != ([f"({root / path})"] if path else []):
            raise ValueError(f"Unexpected path for {name} {version}")
        rows.add(f"{name} {version}\t{features}")
    return rows


def verify(root):
    checked(read(root / APP / "Cargo.toml"), MANIFEST_SHA256, "private manifest")
    checked(read(root / APP / "Cargo.lock"), LOCK_SHA256, "private lockfile")
    for name, digest in BUILD_FILES.items():
        checked(read(root / name), digest, name)
    for package, digest in ((FOUNDATION, FOUNDATION_SHA256), (ATSPI, ATSPI_SHA256)):
        path = root / package
        if path.resolve() != path or tree_digest(path) != digest:
            raise ValueError(f"Unexpected patched package {package}")
    for target in (*APPLE, LINUX):
        expected = LINUX_GRAPH if target == LINUX else APPLE_GRAPH
        checked("\n".join(sorted(graph(root, target))).encode(), expected, f"{target} graph")


def stage(root, archive):
    def write(name, data):
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as output:
            output.write(data)

    # Trusted first-party sources only. Exclude .cargo, targets and private files.
    for name in (*BUILD_FILES, "data/glass/records.csv", SHARED / "system_fonts.rs",
                 "examples/blank.json", "examples/crown.json", "examples/singlet.json",
                 "examples/achromat.json"):
        write(name, read(ROOT / name))
    for folder in ("crates/meridian-core/src", "crates/meridian-project/src", APP / "src", ATSPI):
        source = ROOT / folder
        if source.resolve() != source or not source.is_dir():
            raise ValueError(f"Expected source directory {source}")
        for path in source.rglob("*"):
            if path.is_symlink() or not (path.is_file() or path.is_dir()):
                raise ValueError(f"Unexpected source path {path}")
            if path.is_file():
                if folder != ATSPI and path.suffix != ".rs":
                    raise ValueError(f"Unexpected application asset {path}")
                write(path.relative_to(ROOT), read(path))
    manifest, lock = pair(read(ROOT / APP / "Cargo.toml"), read(ROOT / APP / "Cargo.lock"))
    write(APP / "Cargo.toml", manifest)
    write(APP / "Cargo.lock", lock)
    for name, data in patched(read(archive)).items():
        write(FOUNDATION / name, data)
    verify(root)


def prepare(destination):
    if destination.exists() or destination.is_symlink():
        raise ValueError("Choose a new destination")
    dest = destination.resolve()
    cache = cargo_home()
    if dest.is_relative_to(ROOT) or dest.is_relative_to(cache):
        raise ValueError("Choose a destination outside the checkout and Cargo home")
    archives = list(cache.glob(f"registry/cache/*/{CRATE}.crate"))
    if len(archives) != 1:
        raise ValueError(f"Expected one cached {CRATE}.crate")
    with tempfile.TemporaryDirectory(prefix=".meridian-", dir=dest.parent) as scratch:
        root = Path(scratch) / "source"
        root.mkdir(mode=0o700)
        stage(root, archives[0])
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
    try:
        result = prepare(parser.parse_args().destination)
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Preparation failed: {exc}")
    print(f"Private Apple source experiment in {result / APP}. Redistribution remains on hold.")
