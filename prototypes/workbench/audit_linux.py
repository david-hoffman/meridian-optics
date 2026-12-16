"""U49. Check a private Linux preparation and its unstripped executable offline.
Run after the locked build. This diagnostic never authorizes distribution.
"""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile

import notices as n
import prepare_linux as prep


WINIT = ("winit", "0.30.13")
# Pin the full Linux inventory, including the feature sets, attributions,
# change markings, assets, supplements and license texts (not a release file).
INVENTORY_SHA256 = "ba1724d165fbd51f82dbe8c65458ee402beef6132bb855b5ab51ca945df64b9f"


def graph(root, prepared):
    """Use the active target graph, preserving distinct host/build feature sets."""
    def cargo(*args):
        return subprocess.check_output(
            ["cargo", *args, "--locked", "--offline", "--color", "never"],
            cwd=root / prep.APP, text=True, encoding="utf-8",
            env=dict(os.environ, CARGO_HOME=str(prep.cargo_home())),
        )

    data = json.loads(cargo("metadata", "--format-version=1", "--filter-platform", prep.TARGET))
    packages = {(p["name"], p["version"]): p for p in data["packages"]}
    if len(packages) != len(data["packages"]):
        raise ValueError("Ambiguous package origin")
    local = {(k, "0.1.0"): (v.relative_to(n.ROOT), "MIT") for k, v in n.LOCAL.items()}
    local[n.ATSPI] = prep.ATSPI, "MIT"
    if prepared:
        local[WINIT] = prep.WINIT, "Apache-2.0"
    tree = cargo("tree", "--target", prep.TARGET, "--edges", "normal,build",
                 "--prefix", "none", "--format", "{p}\t{f}")
    active = {}
    for row in tree.splitlines():
        identity, features = row.removesuffix(" (*)").split("\t")
        name, version, *_ = identity.split()
        key = name, version.removeprefix("v")
        pkg = packages[key]
        if key in local:
            subdir, license_id = local[key]
            manifest = root / subdir / "Cargo.toml"
            if (pkg["source"] is not None or pkg["license"] != license_id
                    or Path(pkg["manifest_path"]) != manifest or manifest.resolve() != manifest):
                raise ValueError(f"Unexpected local origin or terms for {key}")
        elif pkg["source"] != n.REGISTRY or not pkg["license"]:
            raise ValueError(f"Unexpected source or missing terms for {key}")
        active.setdefault(key, set()).add(features)
    return {key: packages[key] for key in active}, active


def compare_features(stock, staged):
    if (n.PLASMA not in stock
            or not any(n.PLASMA[0] in f.split(",") for f in stock[WINIT])):
        raise ValueError("Review stock Plasma selection")
    if any(name == n.PLASMA[0] for name, _ in staged):
        raise ValueError("Plasma in prepared graph")
    expected = {k: v for k, v in stock.items() if k != n.PLASMA}
    expected[WINIT] = {",".join(f for f in row.split(",") if f != n.PLASMA[0])
                       for row in stock[WINIT]}
    if staged != expected:
        raise ValueError("Unexpected Linux package or feature change")


def winit_sources(original, directory, checksum):
    # The collector reads a checksum-verified original crate. Compare the
    # staged files it covers, including Apache-2.0 and the W3C notices.
    if checksum != prep.ARCHIVE_SHA256:
        raise ValueError("Unexpected winit archive")
    wayland = Path("src/platform_impl/linux/wayland")
    omitted = {Path("Cargo.lock"), wayland / "types/kwin_blur.rs"}
    modified = {Path("Cargo.toml"), Path("Cargo.toml.orig"), wayland / "state.rs",
                wayland / "types/mod.rs", wayland / "window/state.rs"}
    for path, raw in n.archive(original, checksum):
        staged = directory / path
        if path in omitted:
            if staged.exists():
                raise ValueError(f"Unexpected winit file {path}")
            omitted.remove(path)
        elif path in modified:
            if b"Modified by Meridian U49" not in staged.read_bytes().split(b"\n", 1)[0]:
                raise ValueError(f"Missing winit change marking on {path}")
            modified.remove(path)
        elif staged.read_bytes() != raw:
            raise ValueError(f"Unexpected winit modification to {path}")
    if omitted or modified:
        raise ValueError("Unexpected winit file selection")
    change = (directory / "MERIDIAN-CHANGES.txt").read_text(encoding="utf-8")
    if (prep.REVISION not in change or checksum not in change
            or json.loads((directory / ".cargo_vcs_info.json").read_bytes())["git"]["sha1"] != prep.REVISION):
        raise ValueError("Missing winit provenance")
    return change


def inventory(root):
    checksums = n.locked_sources()
    if n.PLASMA[0].encode() in prep.read(root / prep.APP / "Cargo.lock"):
        raise ValueError("Plasma in prepared lockfile")
    prep.verify(root)
    original, old = graph(n.ROOT, False)
    staged, active = graph(root, True)
    compare_features(old, active)
    change = winit_sources(original[WINIT], root / prep.WINIT, checksums[WINIT])
    checksums[n.ATSPI] = n.ATSPI_SHA256
    # Read Plasma solely as the independently pinned source of the complete
    # LGPL text for the still-active misc server-decoration XML (U42).
    collected = {k: n.collect(original[k] if k == WINIT else pkg, checksums[k])
                 for k, pkg in staged.items() if k[0] not in n.LOCAL}
    plasma = n.collect(original[n.PLASMA], checksums[n.PLASMA])
    shared = {
        "mit": collected["serde", "1.0.230"][0]["LICENSE-MIT"],
        "apache": collected["serde", "1.0.230"][0]["LICENSE-APACHE"],
        "lgpl": plasma[0][n.LGPL],
        "atspi": collected["atspi-common", "0.9.0"][0]["LICENSE-MIT.txt"],
    }
    collected[WINIT][0]["MERIDIAN-CHANGES.txt"] = change
    records = []
    for key in sorted(staged):
        pkg = staged[key]
        if key[0] in n.LOCAL:
            continue
        texts, credits, assets = collected[key]
        n.supplements(key, texts, shared)
        if any(not body.strip() for body in texts.values()):
            raise ValueError(f"Empty notice for {key}")
        records.append([key, sorted(active[key]), checksums[key], pkg["license"],
                        pkg["authors"], texts, credits, assets])
    mit = prep.read(root / "LICENSE").decode()
    payload = json.dumps([mit, records], sort_keys=True, separators=(",", ":")).encode()
    digest = sha256(payload).hexdigest()
    if digest != INVENTORY_SHA256:
        raise ValueError(f"Review changed prepared Linux inventory {digest}")
    print(f"Linux inventory {digest}. {len(records) - 2} registry packages, U30 and U49.")
    print("Plasma absent from lock and active graph. Misc LGPL and winit Apache/W3C notices retained.")


SYMBOLS = (b"meridian_workbench::", b"winit::platform_impl::linux::wayland::",
           b"winit::platform_impl::linux::x11::", b"accesskit_unix::", b"accesskit_atspi_common::")
PROTOCOLS = (b"xdg_wm_base", b"XOpenDisplay", b"org.a11y.atspi")
FORBIDDEN = (b"wayland_protocols_plasma", b"wayland-protocols-plasma", b"org_kde_kwin_blur",
             b"kwin_blur", b"KWinBlur", b"org_kde_kwin_server_decoration",
             b"wayland_protocols_misc::server_decoration")


def regular_file(path):
    # Normalize relative arguments, but never accept a link or a pipe.
    absolute = Path(os.path.abspath(path))
    if path.is_symlink() or not path.is_file() or path.resolve() != absolute:
        raise ValueError(f"Expected a regular file at {path}")
    return absolute


def artifact(root, path):
    """Catch accidental substitutions. Local Cargo output is not an attestation."""
    target = root / prep.APP / "target"
    path = regular_file(path)
    if path not in [base / "release/meridian-workbench" for base in (target, target / prep.TARGET)]:
        raise ValueError("Expected the release executable under this preparation")
    deps = path.parent / "deps"
    if deps.is_symlink() or not deps.is_dir() or deps.resolve() != deps:
        raise ValueError("Expected the local Cargo release/deps directory")
    # Cargo normally hard-links the executable. A symlink back to it is
    # never independent evidence, even though samefile() would succeed.
    candidates = (p for p in deps.glob("meridian_workbench-*")
                  if re.fullmatch(r"meridian_workbench-[0-9a-f]+", p.name)
                  and not p.is_symlink() and p.is_file())
    if not any(p.samefile(path) or prep.read(p) == prep.read(path) for p in candidates):
        raise ValueError("No matching Cargo output in release/deps")
    # Cargo omits transitive patches in the top-level depfile. Check the
    # rustc depfiles too, including roots with Make-escaped spaces.
    for files, source in [([path.with_suffix(".d")], prep.APP / "src/main.rs"),
                          (list(deps.glob("winit-*.d")), prep.WINIT / "src/lib.rs"),
                          (list(deps.glob("accesskit_atspi_common-*.d")), prep.ATSPI / "src/lib.rs")]:
        token = b" " + bytes(root / source).replace(b" ", b"\\ ") + b" "
        if not files or any(f.is_symlink() or token not in prep.read(f).partition(b"\n")[0] + b" "
                            for f in files):
            raise ValueError(f"Missing or mixed build origins for {source}")
    return path


def markers(symbols, raw):
    found = [f"{token.decode()} ({symbols.count(token)} symbol matches, {raw.count(token)} in ELF)"
             for token in FORBIDDEN if token in symbols or token in raw]
    if found:
        raise ValueError("Forbidden protocol evidence: " + ", ".join(found))
    for payload, required in ((symbols, SYMBOLS), (raw, PROTOCOLS)):
        for marker in required:
            if marker not in payload:
                raise ValueError(f"Missing positive evidence for {marker.decode()}")


def binary(path):
    # Read only. Inspect the complete ELF in addition to demangled symbols.
    path = regular_file(path)
    raw = path.read_bytes()
    if (not raw.startswith(b"\x7fELF\x02\x01") or raw[16:18] not in (b"\x02\0", b"\x03\0")
            or raw[18:20] != b"\x3e\0"):
        raise ValueError("Expected a Linux x86-64 executable")
    sections = subprocess.check_output(["readelf", "-SW", path])
    if not re.search(rb"\s\.symtab\s+SYMTAB\s", sections):
        raise ValueError("Missing ELF symbol table. Audit before stripping")
    symbols = subprocess.check_output(["nm", "-C", "--defined-only", path])
    markers(symbols, raw)
    print(f"Unstripped ELF {sha256(raw).hexdigest()}. Wayland, X11 and AccessKit present.")
    print("No Plasma, KWin blur or server-decoration markers found.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prepared", type=Path, help="isolated root created by prepare_linux.py")
    parser.add_argument("executable", type=Path, help="unstripped Linux workbench from that build")
    args = parser.parse_args()
    root = args.prepared.resolve(strict=True)
    inventory(root)
    binary(artifact(root, args.executable))
    print("Private diagnostic only. Redistribution review pending.", file=sys.stderr)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, KeyError, tarfile.TarError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Cannot verify U49. {exc}")
