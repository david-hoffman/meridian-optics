"""U51. Predict generated Apple binding source paths offline. See docs/apple-bindings.md."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile

import notices


OUTPUT = notices.HERE / "apple-bindings.json"
TARGETS = ("aarch64-apple-darwin", "x86_64-apple-darwin")
CRATES = {
    ("dispatch2", "0.3.1"),
    ("objc2-app-kit", "0.2.2"),
    ("objc2-app-kit", "0.3.2"),
    ("objc2-core-foundation", "0.3.2"),
    ("objc2-core-graphics", "0.3.2"),
    ("objc2-foundation", "0.2.2"),
    ("objc2-foundation", "0.3.2"),
}
# The pinned generators use the same name in the feature, file and module.
CHILD = re.compile(
    r'^#\[cfg\(feature = "(\w+)"\)\]\n#\[path = "\1\.rs"\]\nmod __\1;$', re.MULTILINE
)


def modules(members):
    """Check the complete module layout before taking any feature subset."""
    files = {}
    for path, raw in members:
        if path == Path("src/lib.rs") or path.is_relative_to("src/generated"):
            if path in files:
                raise ValueError(f"Duplicate binding archive member {path}")
            files[path] = raw
    lib = files.pop(Path("src/lib.rs"), b"")
    root = files.pop(Path("src/generated/mod.rs"), None)
    # Some roots allow specific lints. A conditional gate needs fresh review.
    lib = re.sub(rb"^#\[allow\(.*\)\]\n", b"", lib, flags=re.MULTILINE)
    lib = re.sub(rb"^[ \t]*//.*$", b"", lib, flags=re.MULTILINE)
    prefix = lib.partition(b"mod generated;")[0].strip()
    if (root is None or lib.splitlines().count(b"mod generated;") != 1
            or re.search(rb"^\s*#!\[cfg\(", lib + b"\n" + root, flags=re.MULTILINE)
            or (prefix and not prefix.endswith(b";"))):
        raise ValueError("Review binding module root")
    # The six frameworks have one contiguous block of child declarations.
    # Dispatch has just mod.rs. Fail on extra gates or unaccounted files.
    text = root.decode()
    matches = list(CHILD.finditer(text))
    names = {m[1] for m in matches}
    block = "\n".join(m[0] for m in matches)
    before = text[:matches[0].start()].strip() if matches else ""
    # The pinned framework declarations follow an empty linker block.
    if ((before and not before.endswith('extern "C" {}'))
            or len(names) != len(matches) or text.count("#[path") != len(names)
            or text.count("mod __") != len(names)
            or (block and block not in text.strip("\n").split("\n\n"))
            or files.keys() != {Path(f"src/generated/{name}.rs") for name in names}):
        raise ValueError("Review generated binding module declarations and files")
    return names


def enabled(tree):
    """Read each binding's actual target features, excluding inactive metadata edges."""
    result = {}
    for line in tree.splitlines():
        package, _, features = line.removesuffix(" (*)").partition("\t")
        name, version, *_ = package.split()
        key = name, version.removeprefix("v")
        if name == "objc2-encode" or not (name == "dispatch2" or name.startswith("objc2-")):
            continue
        flags = sorted(features.split(",")) if features else []
        if result.setdefault(key, flags) != flags:
            raise ValueError(f"Conflicting feature sets for {key}")
    if result.keys() != CRATES:
        raise ValueError(f"Review changed Apple binding packages {sorted(result.keys() ^ CRATES)}")
    return result


def predict():
    checksums = notices.locked_sources()
    targets = {}
    for target in TARGETS:
        tree = notices.cargo("tree", "--target", target, "--edges", "normal,build",
                             "--prefix", "none", "--format", "{p}\t{f}")
        active = enabled(tree)
        metadata = notices.cargo("metadata", "--format-version=1", "--filter-platform", target)
        records = []
        for pkg in json.loads(metadata)["packages"]:
            key = pkg["name"], pkg["version"]
            if key not in active:
                continue
            if pkg["source"] != notices.REGISTRY:
                raise ValueError(f"Review binding source {key}")
            digest = checksums[key]
            gated = modules(notices.archive(pkg, digest))
            selected = {f"src/generated/{name}.rs" for name in gated.intersection(active[key])}
            records.append({
                "crate": key[0],
                "version": key[1],
                "archive_sha256": digest,
                "features": active[key],
                "packaged": len(gated) + 1,
                "paths": sorted(selected | {"src/generated/mod.rs"}),
            })
        if len(records) != len(active) or {(c["crate"], c["version"]) for c in records} != CRATES:
            raise ValueError(f"Missing or ambiguous binding metadata for {target}")
        targets[target] = sorted(records, key=lambda c: (c["crate"], c["version"]))
    return {"schema": 1, "targets": targets}


def write_or_check(path, data, check):
    if check:
        if path.read_bytes() != data:
            raise ValueError(f"Review changed prediction in {path.name}")
    else:
        with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
            pending = Path(tmp) / path.name
            pending.write_bytes(data)
            pending.replace(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare without writing")
    args = parser.parse_args()
    prediction = predict()
    data = (json.dumps(prediction, indent=2, sort_keys=True) + "\n").encode()
    write_or_check(OUTPUT, data, args.check)
    for target, crates in prediction["targets"].items():
        count = sum(len(c["paths"]) for c in crates)
        total = sum(c["packaged"] for c in crates)
        print(f"{target}  predicted {count} of {total} generated files in {len(crates)} crates")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, tarfile.TarError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Cannot verify Apple binding prediction. {exc}")
