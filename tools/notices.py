"""Check reviewed Cargo dependencies and emit their redistribution notices."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
WORKSPACE = {"meridian-cli", "meridian-core", "meridian-project"}
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
DUAL = "MIT OR Apache-2.0"
REVIEWED = {
    "itoa": ("1.0.19", DUAL),
    "memchr": ("2.8.4", "Unlicense OR MIT"),
    "proc-macro2": ("1.0.107", DUAL),
    "quote": ("1.0.47", DUAL),
    "serde": ("1.0.230", DUAL),
    "serde_core": ("1.0.230", DUAL),
    "serde_derive": ("1.0.230", DUAL),
    "serde_json": ("1.0.157", DUAL),
    "serde_path_to_error": ("0.1.20", DUAL),
    "syn": ("3.0.10", DUAL),
    "unicode-ident": ("1.0.27", "(MIT OR Apache-2.0) AND Unicode-3.0"),
    "zmij": ("1.0.23", "MIT"),
}

# SHA-256 of the exact reviewed files in the locked crates.io sources.
MIT = "23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3"
MEMCHR_MIT = "0f96a83840e146e43c0ec96a22ec1f392e0680e6c1226e6f3ba87e0740af850f"
UNICODE = "f7db81051789b729fea528a63ec4c938fdcb93d9d61d97dc8cc2e9df6d47f2a1"


def checked_text(path, digest):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"Review changed license text in {path}")
    return data.decode("utf-8")


def notices(metadata):
    sections = ["Meridian Optics third-party notices\n"]
    seen = set()
    for package in sorted(metadata["packages"], key=lambda p: p["name"]):
        name = package["name"]
        version = package["version"]
        manifest = Path(package["manifest_path"])
        if package["id"] in metadata["workspace_members"]:
            if (name not in WORKSPACE or manifest != ROOT / "crates" / name / "Cargo.toml"
                    or package["source"] is not None or package["license"] != "MIT"):
                raise ValueError(f"Review workspace member {name}")
            continue
        if (package["source"] != REGISTRY or name in seen
                or REVIEWED.get(name) != (version, package["license"])):
            raise ValueError(f"Review dependency {name} {version} ({package['license']})")
        seen.add(name)
        source = manifest.parent
        sections.append(f"{name} {version}\nhttps://crates.io/crates/{name}/{version}\n")
        if name == "serde_json":
            sections.append("The lexical module is copyright Alexander Huszagh.\n")
        if name == "zmij":
            sections.append("Rust port of Victor Zverovich's C++ implementation of Żmij.\n")
        digest = MEMCHR_MIT if name == "memchr" else MIT
        sections.append("MIT\n" + checked_text(source / "LICENSE-MIT", digest))
        if name == "unicode-ident":
            sections.append(checked_text(source / "LICENSE-UNICODE", UNICODE))
    if seen != REVIEWED.keys():
        raise ValueError(f"Review removed dependencies {sorted(REVIEWED.keys() - seen)}")
    return "\n".join(sections).encode("utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify without writing notices")
    args = parser.parse_args()
    try:
        result = subprocess.check_output(
            ["cargo", "metadata", "--format-version=1", "--locked", "--offline", "--all-features"],
            cwd=ROOT,
        )
        text = notices(json.loads(result))
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Cannot generate third-party notices. {error}")
    if args.check:
        print(f"Verified licenses for {len(REVIEWED)} locked Cargo dependencies.")
    else:
        sys.stdout.buffer.write(text)
