"""U51. Compare a native Apple Silicon workbench build with apple-bindings.json.

Inspect the exact library artifacts Cargo reports for this build, including
fresh dependencies. A rustc input does not establish which code survives linking.
"""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tarfile
from urllib.parse import quote

import apple_bindings
import prepare_apple as prep
from notices import HERE, REGISTRY, archive, locked_sources


TARGET = "aarch64-apple-darwin"
APP = "meridian-workbench"


class Drift(ValueError):
    """Only constant, path-free diagnostics may reach the CI log."""


def require(ok, message):
    if not ok:
        raise Drift(message)


def predictions(target):
    # The cross-target predictor checks the full feature graph separately.
    raw = apple_bindings.OUTPUT.read_bytes()
    data = json.loads(raw)
    require(raw == (json.dumps(data, sort_keys=True, indent=2) + "\n").encode()
            and type(data["schema"]) is int and data["schema"] == 1
            and set(data) == {"schema", "targets"}
            and set(data["targets"]) == set(apple_bindings.TARGETS),
            "Invalid prediction format")
    crates = data["targets"][target]
    keys = [(c["crate"], c["version"]) for c in crates]
    require(keys == sorted(apple_bindings.CRATES), "Unexpected Apple package inventory")
    locked = locked_sources()
    for key, crate in zip(keys, crates):
        require(set(crate) == {"crate", "version", "archive_sha256", "packaged", "features", "paths"}
                and crate["archive_sha256"] == locked[key]
                and type(crate["packaged"]) is int and crate["packaged"] > 0
                and crate["features"] == sorted(set(crate["features"]))
                and crate["paths"] == sorted(set(crate["paths"]))
                and "src/generated/mod.rs" in crate["paths"],
                "Invalid locked Apple package prediction")
    return crates


def regular(path):
    require(not path.is_symlink() and path.is_file() and path.stat().st_size > 0,
            "Expected a regular, nonempty compiler input or artifact")


def prerequisites(dep, library, metadata, root):
    # Pinned rustc 1.90 emits three identical prerequisite lists, followed
    # by one empty make rule per input. Target names are literal and input
    # spaces escaped. Do not split paths on spaces or glob other build runs.
    regular(dep)
    text = dep.read_bytes().decode()
    rules = text.split("\n\n")
    if len(rules) == 5:
        # option_env! and target setup may record environment inputs.
        trailer = rules.pop().splitlines()
        require(trailer and all(re.fullmatch(r"# env-dep:[A-Za-z_][A-Za-z0-9_]*(?:=.*)?", line)
                                for line in trailer), "Unexpected rustc dep-info trailer")
    require(len(rules) == 4 and text.endswith("\n"), "Malformed rustc dep-info")
    leaves = rules[-1].splitlines()
    require(leaves and all(x.endswith(":") for x in leaves), "Malformed rustc input rule")
    inputs = [x[:-1] for x in leaves]
    suffix = ": " + " ".join(inputs)
    require(set(rules[:3]) == {str(p) + suffix for p in (dep, library, metadata)},
            "Inconsistent rustc output rules")
    names = set()
    for spelling in inputs:
        name = spelling.replace("\\ ", " ")
        require(name.replace(" ", "\\ ") == spelling and "\\" not in name,
                "Ambiguous rustc input spelling")
        path = Path(name)
        require(path.is_relative_to(root) and str(path) == name, "Unexpected rustc input root")
        relative = path.relative_to(root).as_posix()
        # objc2 0.2.2 includes documentation from src/../examples/*.rs.
        if relative.startswith("src/../examples/"):
            relative = relative.removeprefix("src/../")
        require(".." not in Path(relative).parts and relative not in names
                and path.resolve(strict=True) == root.resolve(strict=True) / relative,
                "Duplicate or redirected rustc input")
        names.add(relative)
    require("src/lib.rs" in names, "Missing library input")
    return names


def package_id(name, version, private_root=None):
    # Cargo's path URLs preserve e.g. commas in a temporary directory name.
    if private_root is not None and name in (APP, "objc2-foundation"):
        if name == APP or version == "0.2.2":
            path = private_root / (prep.APP if name == APP else prep.FOUNDATION)
            return f"path+file://{quote(str(path), safe='/,+')}#{name}@{version}"
    return f"{REGISTRY}#{name}@{version}"


def binding(event, predicted, deps, private_root=None):
    name, version = predicted["crate"], predicted["version"]
    target = name.replace("-", "_")
    manifest = Path(event["manifest_path"])
    root = manifest.parent
    private = private_root is not None and (name, version) == ("objc2-foundation", "0.2.2")
    if private:
        require(root == private_root / prep.FOUNDATION and root.resolve() == root
                and predicted["archive_sha256"] == prep.ARCHIVE_SHA256
                and prep.tree_digest(root) == prep.FOUNDATION_SHA256,
                "Unexpected private Foundation sources")
        cached, = prep.cargo_home().glob(f"registry/cache/*/{prep.CRATE}.crate")
        source = prep.patched(prep.read(cached))
        entries = ((Path(name), data) for name, data in source.items())
    else:
        require(root.parents[1].name == "src" and root.parents[2].name == "registry",
                "Expected an Apple registry source")
        entries = archive(event, predicted["archive_sha256"])
    require(manifest.is_file() and not manifest.is_symlink() and str(manifest) == event["manifest_path"]
            and root.is_absolute() and not root.is_symlink() and root.name == f"{name}-{version}"
            and manifest.name == "Cargo.toml"
            and event["target"]["src_path"] == str(root / "src/lib.rs")
            and event["target"]["kind"] == ["lib"]
            and event["profile"]["test"] is False
            and sorted(event["features"]) == predicted["features"],
            "Unexpected Apple crate root, target or features")
    outputs = list(map(Path, event["filenames"]))
    libs = [p for p in outputs if p.suffix == ".rlib"]
    require(len(libs) == 1 and len(outputs) == 2, "Missing or ambiguous Apple library")
    lib = libs[0]
    meta = lib.with_suffix(".rmeta")
    require(list(map(str, outputs)) == event["filenames"]
            and meta in outputs and lib.parent == deps
            and re.fullmatch(f"lib{target}-[0-9a-f]{{16}}", lib.stem),
            "Unexpected Apple library artifact")
    regular(lib)
    regular(meta)
    dep = deps / (lib.stem[3:] + ".d")
    names = prerequisites(dep, lib, meta, root)
    if private:
        require("src/thread.rs" in names, "Missing private Foundation thread implementation")
    files = sorted(n for n in names if n.startswith("src/generated/"))
    require(files == predicted["paths"], "Generated binding inputs differ from prediction")

    # U77 uses handwritten dispatch2 callbacks. Require that route and
    # verify every reported dispatch2 source against the locked archive.
    sources = {"src/lib.rs"}
    if private_root is not None and name == "dispatch2":
        sources = names.difference(files)
        require({"src/main_thread_bound.rs", "src/queue.rs", "src/utils.rs"} <= sources,
                "Missing private dispatch2 callback implementation")
    members = {}
    for path, data in entries:
        if path.as_posix() in sources or path.is_relative_to("src/generated"):
            require(path not in members, "Duplicate binding archive member")
            members[path] = data
    require(len(members) == predicted["packaged"] + len(sources), "Generated package count changed")
    for filename in [*sorted(sources), *files]:
        require((root / filename).read_bytes() == members.get(Path(filename)),
                "Binding source differs from its locked archive")
    return str(lib)


def unique(entries):
    obj = dict(entries)
    require(len(obj) == len(entries), "Duplicate Cargo message key")
    return obj


def release_profile(profile):
    return (isinstance(profile, dict) and profile.get("test") is False and profile.get("opt_level") == "3"
            and profile.get("debug_assertions") is False and profile.get("overflow_checks") is False)


def compare(records, stream, project, profile, *, release=False, private_root=None):
    app_id = f"path+{project.as_uri()}#{APP}@0.1.0"
    if private_root is not None:
        require(release and project == private_root / prep.APP and project.resolve() == project,
                "Unexpected private workbench project")
        app_id = package_id(APP, "0.1.0", private_root)
    if release:
        require(profile.parts[-2:] == (TARGET, "release")
                and (profile / "deps").resolve() == profile / "deps",
                "Expected the native release artifact directory")
    else:
        require(profile.name == "debug", "Expected the native debug artifact directory")
    verified = {}
    expected = {package_id(c["crate"], c["version"], private_root): c for c in records}
    require(len(expected) == len(records) > 0, "Ambiguous Apple predictions")
    app = finished = False
    for raw in stream.splitlines():
        message = json.loads(raw, object_pairs_hook=unique)
        reason = message["reason"]
        require(not finished, "Messages after build completion")
        if reason == "build-finished":
            require(message["success"] is True, "Failed Cargo build")
            finished = True
        elif reason == "compiler-artifact":
            target = message["target"]
            name = target["name"]
            require(isinstance(name, str) and name, "Malformed Cargo target name")
            binding_target = name == "dispatch2" or (name.startswith("objc2_") and name != "objc2_encode")
            if private_root is not None:
                require(name != "dispatch" and "#dispatch@" not in message["package_id"],
                        "Unexpected original dispatch package")
                if binding_target:
                    require(message["fresh"] is False, "Expected newly compiled Apple bindings")
            if release and (name == APP or binding_target):
                require(release_profile(message["profile"]), "Wrong compiler profile for release inputs")
            if name == APP:
                binary = profile / APP
                require(not app and target["kind"] == ["bin"]
                        and message["profile"]["test"] is False
                        and message["manifest_path"] == str(project / "Cargo.toml")
                        and message["executable"] == str(binary), "Unexpected workbench artifact")
                if release:
                    regular(project / "src/main.rs")
                    require(message["fresh"] is False and message["filenames"] == [str(binary)]
                            and message["package_id"] == app_id
                            and target["src_path"] == str(project / "src/main.rs")
                            and not (project / "Cargo.toml").is_symlink(),
                            "Unexpected release workbench identity")
                regular(binary)
                app = True
            elif binding_target:
                prediction = expected.pop(message["package_id"], None)
                require(prediction and name == prediction["crate"].replace("-", "_"),
                        "Missing, duplicate or unexpected Apple package identity")
                lib = binding(message, prediction, profile / "deps", private_root)
                require(lib not in verified, "Duplicate Apple archive")
                verified[lib] = f"{prediction['crate']} {prediction['version']}"
        else:
            require(reason in ("build-script-executed", "compiler-message"), "Unknown Cargo event")
    require(app and finished and not expected, "Incomplete workbench build evidence")
    return verified


def summary(target, records):
    count = sum(len(c["paths"]) for c in records)
    digest = sha256(json.dumps(records, sort_keys=True).encode()).hexdigest()
    return (f"{target}  verified {count} generated rustc inputs in {len(records)} crates\n"
            f"Matched prediction records SHA-256  {digest}")


def run(target):
    def command(*args):
        return subprocess.check_output(args, cwd=HERE, stderr=subprocess.PIPE)

    require(sys.platform == "darwin" and platform.machine() == "arm64"
            and command("rustc", "--print", "host-tuple").decode().strip() == target == TARGET,
            "Expected a native Apple Silicon build")
    records = predictions(target)
    directory = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
    directory = (HERE / directory).resolve()
    events = command("cargo", "build", "--locked", "--offline", "--bin", APP,
                     "--target-dir", directory, "--message-format=json")
    compare(records, events, HERE, directory / "debug")
    print(summary(target, records))
    print("This check does not determine linked contents or grant redistribution rights.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, choices=[TARGET])
    try:
        run(parser.parse_args().target)
    except Drift as error:
        sys.exit(str(error))
    except (OSError, ValueError, KeyError, TypeError, IndexError, RuntimeError, tarfile.TarError,
            subprocess.CalledProcessError):
        sys.exit("Could not verify the Apple compiler inputs. Check the locked build and cache.")
