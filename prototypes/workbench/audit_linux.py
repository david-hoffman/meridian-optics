"""U65 and U69. Check a private Linux preparation and its unstripped executable offline.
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
SERVER_XML = "protocols/server-decoration.xml"
# Pin the full Linux inventory, including the feature sets, attributions,
# change markings, assets, supplements and license texts (not a release file).
INVENTORY_SHA256 = "9fceaa87df9ec75d8d135eb6e7534e6c95884511c157faade1e8976293767cb7"
# U69 pins the complete UTF-8 notice body separately from its per-build first line.
NOTICE_BODY_SHA256 = "34753a58bddf9d05130fff324d0343128aef33e0aba8727545a6cce2bb33d9d0"
EXECUTABLE_LINE = b"Executable SHA-256  "


def verify_application(root: Path, commit: str, *, repository: Path = prep.ROOT) -> int:
    """Compare staged application bytes to Git, separately from the ELF and vendor checks."""
    if not re.fullmatch("[0-9a-f]{40}", commit):
        raise ValueError("Supply a full Git commit ID")
    root = Path(os.path.abspath(root))
    if not root.is_dir() or root.resolve() != root:
        raise ValueError("Expected a prepared source directory without links")

    # Ignore Git's inherited repository and object store overrides. A partial
    # checkout must fail locally if the requested objects are absent.
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_NO_LAZY_FETCH="1", GIT_ALLOW_PROTOCOL="")

    def git(*args):
        return subprocess.check_output(
            ["git", "--no-replace-objects", *args], cwd=repository,
            env=env,
        )

    if git("cat-file", "-t", commit).strip() != b"commit":
        raise ValueError("Expected a commit, not a tag or tree")
    manifest, lock = prep.APP / "Cargo.toml", prep.APP / "Cargo.lock"
    # Older preparations contain only release inputs. Check every staged
    # test fixture against the same commit, including its original bytes.
    tests = [p for p in prep.TEST_FILES if (root / p).exists()]
    fixed = (*prep.APPLICATION_FILES, *tests, manifest, lock)
    rows = git("ls-tree", "-rz", "--full-tree", commit, "--", *fixed, *prep.APPLICATION_TREES)
    expected = {}
    for row in rows.split(b"\0"):
        if not row:
            continue
        metadata, path = row.split(b"\t", 1)
        mode, kind, oid = metadata.split()
        if mode not in (b"100644", b"100755") or kind != b"blob":
            raise ValueError(f"Unexpected Git entry {os.fsdecode(path)}")
        expected[Path(os.fsdecode(path))] = git("cat-file", "blob", oid.decode("ascii"))
    if not set(fixed) <= expected.keys() or any(
            not any(folder in path.parents for path in expected) for folder in prep.APPLICATION_TREES):
        raise ValueError("Missing application inputs in the requested revision")
    expected[manifest], expected[lock] = prep.pair(expected[manifest], expected[lock])

    # The separate inventory verifies all three private dependency trees.
    # Traverse the rest of the preparation, including possible extra build scripts.
    excluded = {prep.WINIT, prep.MISC, prep.ATSPI, prep.APP / "target"}
    pending = [root]
    seen = set()
    while pending:
        for path in pending.pop().iterdir():
            name = path.relative_to(root)
            if path.is_symlink():
                raise ValueError(f"Unexpected link in preparation: {name}")
            if path.is_dir():
                if name not in excluded:
                    pending.append(path)
            elif not path.is_file() or name not in expected:
                raise ValueError(f"Unexpected application input: {name}")
            else:
                seen.add(name)
    different = [str(path) for path in sorted(expected)
                 if path not in seen or prep.read(root / path) != expected[path]]
    if different:
        raise ValueError(f"Missing or changed application inputs at {commit}: {', '.join(different)}")
    return len(expected)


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
        local[n.MISC] = prep.MISC, "MIT"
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
    if stock.get(n.MISC) != {"client,wayland-client"}:
        raise ValueError("Review stock misc protocol selection")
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


def misc_sources(original, directory, checksum):
    # Independently account for every file in this small upstream package.
    # prep.verify also checks the complete staged tree against MISC_SHA256.
    if checksum != prep.MISC_ARCHIVE_SHA256:
        raise ValueError("Unexpected misc archive")
    files = dict(n.archive(original, checksum))
    change = Path("MERIDIAN-CHANGES.txt")
    del files[Path("Cargo.lock")], files[Path(SERVER_XML)]
    present = {p.relative_to(directory) for p in directory.rglob("*") if p.is_file()}
    if present != set(files) | {change}:
        raise ValueError("Unexpected misc file selection")
    # Match the final module by name and XML, independent of line numbers.
    lib = Path("src/lib.rs")
    keep, marker, omitted = files.pop(lib).partition(b"pub mod server_decoration {")
    header, _, body = prep.read(directory / lib).partition(b"\n")
    if (not marker or SERVER_XML.encode() not in omitted or body != keep
            or not header.startswith(b"// Modified by Meridian U65 ")):
        raise ValueError("Unexpected misc module edit or missing change marking")
    for path, raw in files.items():
        if prep.read(directory / path) != raw:
            raise ValueError(f"Unexpected misc modification to {path}")
    vcs = json.loads(files[Path(".cargo_vcs_info.json")])
    notice = prep.read(directory / change).decode()
    if (vcs != {"git": {"sha1": prep.MISC_REVISION}, "path_in_vcs": n.MISC[0]}
            or prep.MISC_REVISION not in notice or checksum not in notice):
        raise ValueError("Missing misc provenance")
    return notice


def inventory(root):
    checksums = n.locked_sources()
    if n.PLASMA[0].encode() in prep.read(root / prep.APP / "Cargo.lock"):
        raise ValueError("Plasma in prepared lockfile")
    prep.verify(root)
    original, old = graph(n.ROOT, False)
    staged, active = graph(root, True)
    compare_features(old, active)
    changes = {
        WINIT: winit_sources(original[WINIT], root / prep.WINIT, checksums[WINIT]),
        n.MISC: misc_sources(original[n.MISC], root / prep.MISC, checksums[n.MISC]),
    }
    checksums[n.ATSPI] = n.ATSPI_SHA256
    collected = {k: n.collect(original[k] if k in changes else pkg, checksums[k])
                 for k, pkg in staged.items() if k[0] not in n.LOCAL}
    shared = {
        "mit": collected["serde", "1.0.230"][0]["LICENSE-MIT"],
        "apache": collected["serde", "1.0.230"][0]["LICENSE-APACHE"],
        "atspi": collected["atspi-common", "0.9.0"][0]["LICENSE-MIT.txt"],
    }
    records = []
    for key in sorted(staged):
        pkg = staged[key]
        if key[0] in n.LOCAL:
            continue
        texts, credits, assets = collected[key]
        if key in changes:
            texts["MERIDIAN-CHANGES.txt"] = changes[key]
        if key == n.MISC:
            # collect verified the stock XML and Git blob. Exclude only
            # this absent source and its Plasma-supplied LGPL supplement.
            blob, source = n.PROTOCOL_FILES[key][SERVER_XML]
            credits.remove(f"{SERVER_XML}  •  Git blob {blob}\n{source}")
            del texts[SERVER_XML]
        else:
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
    return mit, records


SYMBOLS = (b"meridian_workbench::", b"winit::platform_impl::linux::wayland::",
           b"winit::platform_impl::linux::x11::", b"accesskit_unix::", b"accesskit_atspi_common::")
PROTOCOLS = (b"xdg_wm_base", b"XOpenDisplay", b"org.a11y.atspi")
FORBIDDEN = (b"wayland_protocols_plasma", b"wayland-protocols-plasma", b"org_kde_kwin_blur",
             b"kwin_blur", b"KWinBlur", b"org_kde_kwin_server_decoration",
             b"wayland_protocols_misc::server_decoration", b"wayland_protocols_misc17server_decoration",
             b"OrgKdeKwinServerDecoration", b"server-decoration.xml")


def regular_file(path):
    # Normalize relative arguments, but never accept a link or a pipe.
    absolute = Path(os.path.abspath(path))
    if path.is_symlink() or not path.is_file() or path.resolve() != absolute:
        raise ValueError(f"Expected a regular file at {path}")
    return absolute


def misc_rules(root, dep):
    # Pinned rustc 1.90 writes literal output paths and escapes spaces in
    # input names. The three output rules must agree with both input rules.
    if not re.fullmatch(r"wayland_protocols_misc-[0-9a-f]{16}\.d", dep.name):
        return False
    outputs = (dep, dep.with_name(f"lib{dep.stem}.rlib"), dep.with_name(f"lib{dep.stem}.rmeta"))
    sources = [bytes(root / prep.MISC / "src" / name).replace(b" ", b"\\ ")
               for name in ("lib.rs", "protocol_macro.rs")]
    raw = prep.read(dep)
    for order in (sources, sources[::-1]):
        suffix = b": " + b" ".join(order) + b"\n\n"
        rules = b"".join(bytes(path) + suffix for path in outputs)
        if raw == rules + b"".join(name + b":\n" for name in order):
            return True
    return False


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
    # rustc lists only the two Rust sources for misc. Its procedural
    # macro's XML inputs are verified in the pinned source tree above.
    misc = list(deps.glob("wayland_protocols_misc-*.d"))
    if not misc or not all(misc_rules(root, f) for f in misc):
        raise ValueError("Missing or mixed build origins for wayland-protocols-misc")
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
    if prep.read(path) != raw:
        raise ValueError("Executable changed during audit")
    return sha256(raw).hexdigest()


def _notice_body(mit, records):
    index = [
        "Meridian Optics workbench  •  Private Linux notices",
        "Redistribution review pending. Do not distribute this build.",
        f"Target  {prep.TARGET}",
        f"Verified inventory SHA-256  {INVENTORY_SHA256}",
        f"Includes {len(records)} normal and build dependencies and alternative terms where supplied.",
        "Each feature set is a separate Cargo selection. Numbered references lead to the full texts below.",
        "", "Meridian Optics", mit, "Third-party packages",
    ]
    patches = {n.ATSPI: ("U30", prep.ATSPI_SHA256), WINIT: ("U49", prep.WINIT_SHA256),
               n.MISC: ("U65", prep.MISC_SHA256)}
    numbers = {}
    for key, features, checksum, terms, authors, texts, credits, assets in records:
        name, version = key
        index += ["", f"{name} {version}", f"https://crates.io/crates/{name}/{version}",
                  f"Declared terms  {terms}"]
        if key in patches:
            task, tree = patches[key]
            index.append(f"Meridian {task} patched tree SHA-256  {tree}")
        if key == n.ATSPI:
            # U30's inventory checksum covers the vendored tree. Its pinned
            # README records the upstream archive digest separately.
            checksum = "890d241cf51fc784f0ac5ac34dfc847421f8d39da6c7c91a0fcc987db62a8267"
            index.append("Meridian U30 selects MIT and patches the AT-SPI tree read in src/node.rs.")
        index.append(f"Upstream archive SHA-256  {checksum}")
        index.extend("Cargo feature set  " + (selection or "(none)") for selection in features)
        if authors:
            index.append("Cargo authors  " + ", ".join(authors))
        index += credits + assets
        for file, text in sorted(texts.items()):
            number = numbers.setdefault(text, len(numbers) + 1)
            index.append(f"  [{number}] {file}")
    for text, number in numbers.items():
        index += ["", "=" * 72, f"[{number}]", text]
    return ("\n".join(index) + "\n").encode()


def prepared_notices(root: Path, executable: Path) -> bytes:
    """Return notices bound to one verified private build. No release authorization."""
    if root.resolve(strict=True) != Path(os.path.abspath(root)):
        raise ValueError("Expected the prepared source directory without links")
    root = root.resolve()
    mit, records = inventory(root)
    digest = binary(artifact(root, executable))
    body = _notice_body(mit, records)
    prep.checked(body, NOTICE_BODY_SHA256, "prepared Linux notice body")
    return EXECUTABLE_LINE + digest.encode() + b"\n" + body


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prepared", type=Path, help="isolated root created by prepare_linux.py")
    parser.add_argument("executable", type=Path, help="unstripped Linux workbench from that build")
    parser.add_argument("--source-commit", help="also compare application inputs to this full local Git commit ID")
    args = parser.parse_args()
    if args.source_commit is not None:
        count = verify_application(args.prepared, args.source_commit)
        print(f"Matched {count} prepared application inputs to {args.source_commit}.")
    root = args.prepared.resolve(strict=True)
    _, records = inventory(root)
    print(f"Linux inventory {INVENTORY_SHA256}. {len(records) - 3} registry packages, U30, U49 and U65.")
    print("Plasma absent from lock and active graph. KDE server decoration omitted from misc.")
    print("Misc MIT and three XML notices retained alongside winit Apache/W3C notices.")
    digest = binary(artifact(root, args.executable))
    print(f"Unstripped ELF {digest}. Wayland, X11 and AccessKit present.")
    print("No Plasma, KWin blur or server-decoration markers found.")
    print("Private diagnostic only. Redistribution review pending.", file=sys.stderr)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, KeyError, tarfile.TarError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Cannot verify U65. {exc}")
