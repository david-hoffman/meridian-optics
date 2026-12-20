"""U17. Generate the desktop Cargo notices offline. See docs/workbench-licenses.md."""

import argparse
from collections import defaultdict
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
TARGETS = {"Linux": "x86_64-unknown-linux-gnu", "macOS": "aarch64-apple-darwin"}
LOCAL = {
    "meridian-workbench": HERE,
    "meridian-core": ROOT / "crates/meridian-core",
    "meridian-project": ROOT / "crates/meridian-project",
}
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
MANIFEST_SHA256 = "6bbf0ee510fca8efa102df573f7234d9c1455dda2494d3063bac7f374c38fb11"
LOCK_SHA256 = "ae8e000f85b36cad69c7a09c67752d37fea838adafb59da993bf191bfbd10cf6"
ATSPI = ("accesskit_atspi_common", "0.14.2")
ATSPI_DIR = HERE.parent / "shared" / ATSPI[0]
ATSPI_SHA256 = "bc99e0e16ab3fd8e68f8b584b63091ef5f713f1e9eeda536060b448d3c15f776"
# Pin the actual normal/build graph, SPDX declarations, attributions, selected
# licensed assets and complete text. A dependency update requires a new review.
NOTICES_SHA256 = "a26b29985be8cbc77b5b2049c48566c2d4238770352128d5fc25f70d5d07d868"
OUTPUT = HERE / "target/THIRD-PARTY-NOTICES.txt"
REVIEW = (
    "Review KDE blur protocol bindings derived from LGPL-2.1-or-later XML.",
    "Review objc2 upstream Apple SDK licensing guidance for macOS.",
    "Confirm the original MIT attribution for dispatch 0.2.0.",
)
# Both server-decoration files have the same credit but different XML.
# The Plasma path is a git submodule at the Smithay release revision.
MISC = ("wayland-protocols-misc", "0.3.12")
PLASMA = ("wayland-protocols-plasma", "0.3.12")
SMITHAY = "https://github.com/Smithay/wayland-rs/blob/a3d7927d87799b2955bf491b51c7c2a3a82da661"
KDE = "https://github.com/KDE/plasma-wayland-protocols/blob/3d8327f5c8727702c5b14730c32d70b30e2ae106"
LGPL = "plasma-wayland-protocols/LICENSES/LGPL-2.1-or-later.txt"
PROTOCOL_FILES = {
    MISC: {
        "protocols/server-decoration.xml": (
            "4ed6ab9880d1259b3badf8ebeb960a3b7923f211",
            f"{SMITHAY}/wayland-protocols-misc/protocols/server-decoration.xml",
        ),
    },
    PLASMA: {
        "plasma-wayland-protocols/src/protocols/server-decoration.xml": (
            "b70bec122c8ccd05a5fc9755954944256ff89f3a", f"{KDE}/src/protocols/server-decoration.xml",
        ),
        "plasma-wayland-protocols/src/protocols/blur.xml": (
            "477bd72afb47e3afdbca8f15c4e737d0dabd0796", f"{KDE}/src/protocols/blur.xml",
        ),
        LGPL: ("04bb156e77d5714dc2ee29bd0a37f16532ec741c", f"{KDE}/LICENSES/LGPL-2.1-or-later.txt"),
    },
}
PROTOCOL_NAMES = {name for name, _ in PROTOCOL_FILES}
FONTS = {
    "Hack-Regular.ttf": ("Hack-Regular.txt", "Hack, DejaVu and Bitstream Vera"),
    "NotoEmoji-Regular.ttf": ("OFL.txt", "Noto Emoji"),
    "Ubuntu-Light.ttf": ("UFL.txt", "Ubuntu Light by Dalton Maag"),
    "emoji-icon-font.ttf": ("emoji-icon-font-mit-license.txt", "John Slegers"),
}
EGUI = {"ecolor", "eframe", "egui", "egui-winit", "egui_glow", "emath",
        "epaint", "epaint_default_fonts"}


def cargo(*args):
    return subprocess.check_output(
        ["cargo", *args, "--locked", "--offline", "--color", "never"], cwd=HERE
    ).decode("utf-8")


def graph():
    # Cargo metadata alone also lists inactive optional edges such as wgpu.
    # Ask Cargo which packages build with the actual manifest features.
    packages = {}
    platforms = defaultdict(list)
    for label, target in TARGETS.items():
        metadata = json.loads(cargo("metadata", "--format-version=1", "--filter-platform", target))
        available = {}
        for pkg in metadata["packages"]:
            key = (pkg["name"], pkg["version"])
            if key in available:
                raise ValueError(f"Ambiguous package identity {key}")
            available[key] = pkg
        tree = cargo("tree", "--target", target, "--edges", "normal,build",
                     "--prefix", "none", "--format", "{p}\t{f}")
        active = set()
        for line in tree.splitlines():
            package, _, features = line.removesuffix(" (*)").partition("\t")
            name, version, *_ = package.split()
            key = (name, version.removeprefix("v"))
            if name in PROTOCOL_NAMES and key not in PROTOCOL_FILES:
                raise ValueError(f"Review Wayland protocol version for {key}")
            if key in PROTOCOL_FILES and set(features.split(",")) != {"client", "wayland-client"}:
                raise ValueError(f"Review Wayland protocol features for {key}")
            active.add(key)
        for key in sorted(active):
            pkg = available[key]
            name, version = key
            if name in LOCAL:
                if (pkg["source"] is not None or version != "0.1.0" or pkg["license"] != "MIT"
                        or Path(pkg["manifest_path"]) != LOCAL[name] / "Cargo.toml"):
                    raise ValueError(f"Review first-party package {name}")
                continue
            if key == ATSPI:
                if (pkg["source"] is not None or pkg["license"] != "MIT"
                        or Path(pkg["manifest_path"]) != ATSPI_DIR / "Cargo.toml"):
                    raise ValueError("Review U30 AccessKit origin and terms")
            elif pkg["source"] != REGISTRY or not pkg["license"]:
                raise ValueError(f"Review source and license for {key}")
            packages[key] = pkg
            platforms[key].append(label)
    for key in PROTOCOL_FILES:
        if platforms.get(key) != ["Linux"]:
            raise ValueError(f"Review Wayland protocol target selection for {key}")
    return packages, platforms


def locked_sources():
    if sha256((HERE / "Cargo.toml").read_bytes()).hexdigest() != MANIFEST_SHA256:
        raise ValueError("Review changed workbench manifest and features")
    raw = (HERE / "Cargo.lock").read_bytes()
    if sha256(raw).hexdigest() != LOCK_SHA256:
        raise ValueError("Review the changed workbench Cargo.lock")
    return {(p["name"], p["version"]): p["checksum"]
            for p in tomllib.loads(raw.decode())["package"] if p.get("source") == REGISTRY}


def atspi_files(expected):
    # Cargo omits checksums for path dependencies. Verify every relative
    # path and file, including both upstream license texts and the U30 fix.
    if ATSPI_DIR.resolve() != ATSPI_DIR:
        raise ValueError("Unexpected AccessKit source location")
    files = []
    digest = sha256()
    for path in sorted(ATSPI_DIR.rglob("*")):
        if path.is_symlink() or not (path.is_dir() or path.is_file()):
            raise ValueError(f"Unexpected AccessKit entry {path}")
        if path.is_file():
            relative, raw = path.relative_to(ATSPI_DIR), path.read_bytes()
            digest.update(relative.as_posix().encode() + b"\0" + sha256(raw).digest())
            files.append((relative, raw))
    if digest.hexdigest() != expected:
        raise ValueError("Review changed U30 AccessKit sources and licenses")
    return files


def archive(pkg, expected):
    # Never extract untrusted archive members. Read the upstream assets from
    # the same checksum-pinned crates.io archive on either build host.
    src = Path(pkg["manifest_path"]).parent
    path = src.parents[2] / "cache" / src.parent.name / (src.name + ".crate")
    with path.open("rb") as stream:
        if sha256(stream.read()).hexdigest() != expected:
            raise ValueError(f"Corrupt Cargo archive {path.name}")
        stream.seek(0)
        with tarfile.open(fileobj=stream, mode="r:gz") as crate:
            for m in crate:
                if m.isfile():
                    relative = Path(m.name).relative_to(src.name)
                    if not {"tests", "benches", "examples", "docs"} & set(relative.parts):
                        yield relative, crate.extractfile(m).read()


def font_credits(raw):
    # OpenType name IDs 0 and 7 contain copyrights and trademarks absent
    # from the generic Ubuntu and SIL license texts.
    from struct import unpack_from

    for i in range(unpack_from(">H", raw, 4)[0]):
        tag, _, offset, _ = unpack_from(">4s3I", raw, 12 + 16 * i)
        if tag == b"name":
            _, count, base = unpack_from(">3H", raw, offset)
            for j in range(count):
                platform, _, _, kind, size, pos = unpack_from(">6H", raw, offset + 6 + 12 * j)
                if kind in (0, 7):
                    start = offset + base + pos
                    encoding = "mac_roman" if platform == 1 else "utf-16-be"
                    yield raw[start:start + size].decode(encoding).strip()


# One-based source ranges in the checked archives. Keep W3C short notices,
# upstream attributions, modification statements and separate license grants.
EXCERPTS = {
    ("cursor-icon", "src/lib.rs"): (34, 102),
    ("winit", "src/keyboard.rs"): (3, 70),
    ("x11rb", "src/cursor/find_cursor.rs"): (3, 8),
    ("image", "src/codecs/jpeg/transform.rs"): (1, 52),
    ("utf8_iter", "src/indices.rs"): (1, 18),
    ("uuid", "src/rng.rs"): (212, 245),
    ("dpi", "src/libm.rs"): (1, 10),
}
LICENSE = re.compile(r"(?i)^(?:licen[sc]es?|unlicense|copying|copyright|notices?|patents?|credits|authors)(?:[._-]|$)")
COPYRIGHT = re.compile(
    rb"(?im)^\s*(?://!?\s*|\*\s*(?://\s*)?)?((?:Modifications )?copyright (?!holders?\b|=)[^\r\n]+)"
)


def collect(pkg, checksum):
    key = pkg["name"], pkg["version"]
    files = atspi_files(checksum) if key == ATSPI else archive(pkg, checksum)
    return collect_files(pkg, files)


def collect_files(pkg, files):
    """Collect notices from a verified package file stream."""
    name = pkg["name"]
    texts, credits, assets = {}, set(), []
    required = PROTOCOL_FILES.get((name, pkg["version"]), {})
    pending = required.copy()
    for path, raw in files:
        file = path.as_posix()
        if file in required and file not in pending:
            raise ValueError(f"Duplicate Wayland source in {name}: {file}")
        if ((path.suffix != ".rs" and LICENSE.match(path.name)) or "LICENSES" in path.parts
                or (name == "epaint_default_fonts" and path.suffix == ".txt")):
            texts[file] = raw.decode()
        if name == "epaint_default_fonts" and path.suffix == ".ttf":
            license_file, title = FONTS[path.name]
            credits.update(font_credits(raw))
            assets.append(f"{file} ({title})  •  fonts/{license_file}  •  SHA-256 {sha256(raw).hexdigest()}")
        if name == "eframe" and file == "data/icon.png":
            assets.append(f"{file} (native fallback icon)  •  SHA-256 {sha256(raw).hexdigest()}")
        if (name, file) in EXCERPTS:
            start, end = EXCERPTS[name, file]
            texts[f"{file} lines {start}–{end}"] = "".join(raw.decode().splitlines(True)[start - 1:end])
        elif path.suffix in {".rs", ".c", ".h"} or file == "README.md":
            if b"opyright" in raw:
                for line in COPYRIGHT.findall(raw):
                    credits.add(line.decode().strip().removesuffix(" See the COPYRIGHT"))
        if name.startswith("wayland-") and path.suffix == ".xml":
            tagged = re.findall(rb"<copyright>(.*?)</copyright>", raw, re.S)
            if tagged:
                texts[file] = b"\n".join(tagged).replace(b"<![CDATA[", b"").replace(b"]]>", b"").decode().strip()
        if file in pending:
            expected, source = pending.pop(file)
            # Git object IDs establish provenance. The complete crate has
            # already passed the independent SHA-256 check in archive().
            blob = sha1(f"blob {len(raw)}\0".encode() + raw, usedforsecurity=False).hexdigest()
            if blob != expected or not texts.get(file):
                raise ValueError(f"Review changed Wayland source or missing notice for {file}")
            credits.add(f"{file}  •  Git blob {blob}\n{source}")
        if name == "khronos_api" and path.suffix == ".xml" and not file.startswith("api_webgl/"):
            header = re.search(rb"(?:<comment>|<!--)(.*?)(?:</comment>|-->)", raw, re.S)
            if header and b"opyright" in header[1]:
                texts[file] = header[1].decode().strip()
    if pending:
        raise ValueError(f"Missing Wayland notices in {name}: {sorted(pending)}")
    if name == "image":
        credits.add("This software is based in part on the work of the Independent JPEG Group.")
    if name == "zmij":
        credits.add("Rust port of Victor Zverovich's C++ implementation of Żmij.")
    if name == "epaint_default_fonts":
        if len(assets) != len(FONTS) or any(f"fonts/{f}" not in texts for f, _ in FONTS.values()):
            raise ValueError("Review missing font assets or license files")
    return texts, sorted(credits), sorted(assets)


def supplements(key, texts, shared):
    """Fill omissions in monorepo archives and account for nested grants."""
    name, version = key
    if key == ATSPI:
        if not {"LICENSE-MIT", "LICENSE.chromium"} <= texts.keys():
            raise ValueError("Missing upstream notices in U30 AccessKit")
    elif key == MISC:
        texts["protocols/server-decoration.xml (full LGPL-2.1-or-later text from Plasma)"] = shared["lgpl"]
    elif name.startswith("accesskit"):
        texts["Apache-2.0 (shared standard text)"] = shared["apache"]
        if name != "accesskit_winit":
            texts["MIT (AccessKit LICENSE-MIT)"] = shared["mit"]
        if name not in {"accesskit_winit", "accesskit_unix"}:
            texts["AccessKit LICENSE.chromium"] = CHROMIUM
    elif name in EGUI:
        texts["egui LICENSE-MIT"] = EGUI_MIT
    elif name in {"gl_generator", "khronos_api", "profiling"}:
        texts["Apache-2.0 (shared standard text)"] = shared["apache"]
        if name == "khronos_api":
            texts["ANGLE XML extensions, upstream BSD license"] = ANGLE
    elif name == "x11rb":
        texts["libxcb-cursor MIT/X (src/cursor/find_cursor.rs)"] = MIT_X
    elif name == "atspi-proxies":
        texts["atspi-common LICENSE-MIT.txt (same source revision)"] = shared["atspi"]
    elif name.startswith("objc") or name in {"block2", "dispatch2"}:
        texts["objc2 historical LICENSE.txt"] = OBJC_MIT
        if version not in {"0.5.1", "0.5.3", "0.2.2", "0.3.5"}:
            texts["objc2 LICENSE.md and Xcode guidance"] = OBJC_GUIDANCE
    elif name == "dispatch":
        texts["MIT (shared text, author from Cargo.toml, original attribution pending)"] = shared["mit"]
    if not texts:
        raise ValueError(f"Missing license text for {key}")


def notices():
    sources = locked_sources()
    packages, platforms = graph()
    if platforms[ATSPI] != ["Linux"]:
        raise ValueError("Review U30 AccessKit target selection")
    sources[ATSPI] = ATSPI_SHA256
    collected = {key: collect(pkg, sources[key]) for key, pkg in packages.items()}
    shared = {
        "mit": collected["serde", "1.0.230"][0]["LICENSE-MIT"],
        "apache": collected["serde", "1.0.230"][0]["LICENSE-APACHE"],
        "lgpl": collected[PLASMA][0][LGPL],
        "atspi": collected["atspi-common", "0.9.0"][0]["LICENSE-MIT.txt"],
    }
    index = [
        "Meridian Optics workbench  •  Third-party notices",
        "Normal and build dependencies for " + " and ".join(TARGETS.values()),
        "Includes build-time tools and alternative terms where supplied.",
        "The numbered references identify original texts reproduced below.",
        *(["Redistribution review pending"] if REVIEW else []),
        *["  •  " + item for item in REVIEW],
    ]
    return render(index, packages, platforms, collected, shared)


def render(index, packages, platforms, collected, shared):
    """Index the reviewed packages and reproduce identical texts once."""
    numbers = {}
    for key in sorted(packages):
        name, version = key
        pkg = packages[key]
        texts, credits, assets = collected[key]
        supplements(key, texts, shared)
        index += [
            "", f"{name} {version}  •  {', '.join(platforms[key])}",
            f"https://crates.io/crates/{name}/{version}",
            f"Declared terms  {pkg['license']}",
        ]
        if key == ATSPI:
            index.append("Meridian U30 uses the MIT option and patches the Linux tree read.")
        if pkg["authors"]:
            index.append("Cargo authors  " + ", ".join(pkg["authors"]))
        index += credits + assets
        for file, body in sorted(texts.items()):
            if not body.strip():
                raise ValueError(f"Empty notice for {name} {file}")
            number = numbers.setdefault(body, len(numbers) + 1)
            index.append(f"  [{number}] {file}")
    for body, number in numbers.items():
        index += ["", "=" * 72, f"[{number}]", body]
    return ("\n".join(index) + "\n").encode(), len(packages), len(numbers)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true", help="verify without writing")
    mode.add_argument("--release-check", action="store_true", help="also reject outstanding review items")
    args = parser.parse_args()
    data, packages, count = notices()
    digest = sha256(data).hexdigest()
    if digest != NOTICES_SHA256:
        raise ValueError(f"Review changed workbench notices, SHA-256 {digest}")
    print(f"Verified {packages - 1} registry packages, 1 vendored dependency and {count} distinct texts. SHA-256 {digest}")
    if REVIEW:
        print("Redistribution review pending", *REVIEW, sep="\n  •  ", file=sys.stderr)
        if args.release_check:
            return 1
    if not (args.check or args.release_check):
        OUTPUT.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=OUTPUT.parent) as tmp:
            pending = Path(tmp) / OUTPUT.name
            pending.write_bytes(data)
            pending.replace(OUTPUT)
        print(f"Wrote {OUTPUT}")
    return 0


# Supplementary terms missing from the .crate archives.
# https://github.com/AccessKit/accesskit/blob/5801c4a49ff9b2c9ec3f77b3c31272d0da4c5cd3/LICENSE.chromium
CHROMIUM = """// Copyright 2015 The Chromium Authors. All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
//    * Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//    * Redistributions in binary form must reproduce the above
// copyright notice, this list of conditions and the following disclaimer
// in the documentation and/or other materials provided with the
// distribution.
//    * Neither the name of Google Inc. nor the names of its
// contributors may be used to endorse or promote products derived from
// this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
// "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
// LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
// A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
// OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
// LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
// DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
// THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
// OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
"""

# https://github.com/emilk/egui/blob/44cdd653e2317d300fb8a6c9c36b03f23991e803/LICENSE-MIT
EGUI_MIT = """Copyright (c) 2018-2021 Emil Ernerfeldt <emil.ernerfeldt@gmail.com>

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
"""

# https://github.com/google/angle/blob/main/LICENSE
# Git blob 0f65fd60fd68d465a2283378849f16532f5ee4f1
ANGLE = """// Copyright 2018 The ANGLE Project Authors.
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions
// are met:
//
//     Redistributions of source code must retain the above copyright
//     notice, this list of conditions and the following disclaimer.
//
//     Redistributions in binary form must reproduce the above
//     copyright notice, this list of conditions and the following
//     disclaimer in the documentation and/or other materials provided
//     with the distribution.
//
//     Neither the name of TransGaming Inc., Google Inc., 3DLabs Inc.
//     Ltd., nor the names of their contributors may be used to endorse
//     or promote products derived from this software without specific
//     prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
// "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
// LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
// FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
// COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
// INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
// BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
// LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
// CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
// LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
// ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
// POSSIBILITY OF SUCH DAMAGE.
"""

# https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt
OBJC_MIT = """MIT License

Copyright (c) Steven Sheldon

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"""

# https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md
OBJC_GUIDANCE = """# License

The licensing of these crates is a bit complicated:
- The crates `objc2`, `block2`, `objc2-foundation` and `objc2-encode` are
  [currently][#23] licensed under [the MIT license][MIT].
- All other crates are trio-licensed under the [Zlib], [Apache-2.0] or [MIT]
  license, at your option.

Furthermore, the crates are (usually automatically) derived from Apple SDKs,
and that may have implications for licensing, see below for details.

[#23]: https://github.com/madsmtm/objc2/issues/23
[MIT]: https://opensource.org/license/MIT
[Zlib]: https://zlib.net/zlib_license.html
[Apache-2.0]: https://www.apache.org/licenses/LICENSE-2.0


## Apple SDKs

These crates are derived from Apple SDKs shipped with Xcode. You can obtain a
copy of the Xcode license at:

https://www.apple.com/legal/sla/docs/xcode.pdf

Or by typing `xcodebuild -license` in your terminal.

From reading the license, it is unclear whether distributing derived works
such as these crates are allowed?

But in any case, to practically use these crates, you will have to link, and
that only works when you have the correct Xcode SDK available to provide the
required `.tbd` files, which is why we choose to still use the normal SPDX
identifiers in the crates (Xcode is required to use the crates, and when using
Xcode you have already agreed to the Xcode license).
"""


# https://sources.debian.org/src/xcb-util-cursor/0.1.5-1/debian/copyright/
# MIT/X paragraph without Debian control-file indentation and blank-line markers.
MIT_X = """Permission is hereby granted, free of  charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction,  including without limitation the rights
to use,  copy, modify,  merge, publish,  distribute, sublicense,  and/or sell
copies  of the  Software,  and to  permit  persons to  whom  the Software  is
furnished to do so, subject to the following conditions:

The above  copyright notice and this  permission notice shall be  included in
all copies or substantial portions of the Software.

THE SOFTWARE  IS PROVIDED "AS IS",  WITHOUT WARRANTY OF ANY  KIND, EXPRESS OR
IMPLIED,  INCLUDING BUT  NOT LIMITED  TO THE  WARRANTIES OF  MERCHANTABILITY,
FITNESS FOR A  PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO  EVENT SHALL THE
AUTHORS BE  LIABLE FOR ANY CLAIM,  DAMAGES OR OTHER LIABILITY,  WHETHER IN AN
ACTION OF CONTRACT, TORT OR OTHERWISE,  ARISING FROM, OUT OF OR IN CONNECTION
WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

Except  as contained  in  this notice,  the  names of  the  authors or  their
institutions shall  not be used  in advertising  or otherwise to  promote the
sale,  use  or  other  dealings   in  this  Software  without  prior  written
authorization from the authors.
"""


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, tarfile.TarError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Cannot verify workbench notices. {exc}")
