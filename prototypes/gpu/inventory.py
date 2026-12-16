"""Report the locked development probe's target-specific Cargo licenses."""
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent
TARGETS = ("x86_64-unknown-linux-gnu", "aarch64-apple-darwin")
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


def inventory():
    rows = {}
    for target in TARGETS:
        data = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--offline", "--format-version=1",
             "--filter-platform", target], cwd=ROOT
        ))
        for package in data["packages"]:
            name = package["name"]
            if package["source"] is None and name in {"meridian-core", "meridian-gpu-probe"}:
                continue
            if package["source"] != REGISTRY or not package["license"]:
                raise SystemExit(f"Review source and license for {name}")
            root = Path(package["manifest_path"]).parent
            notices = sorted(
                f.name for f in root.iterdir()
                if f.is_file() and f.name.lower().startswith(
                    ("license", "licence", "notice", "copyright", "copying", "unlicense")
                )
            )
            key = (name, package["version"], package["license"], ",".join(notices) or "-")
            rows.setdefault(key, []).append(target)
    print("crate", "version", "declared", "root notices", "targets", sep="\t")
    for key, targets in sorted(rows.items()):
        print(*key, ",".join(targets), sep="\t")


if __name__ == "__main__":
    inventory()
