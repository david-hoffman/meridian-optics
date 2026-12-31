# U17 and R03 · Distribution review

**Source builds and private qualification only.** The channels assessed
here are a Debian amd64 desktop package and a standalone Apple Silicon
application outside the Mac App Store. Neither has release clearance.
Keep the [release check](workbench-licenses.md#generate-and-check)
enabled. The private pilots use disposable installation roots.

## What goes into each build

The offline review on Debian 13 used Rust 1.90.0. Counts include active
normal and build dependencies, excluding the three local crates in each
Rust graph. The two stock desktop graphs share 111 packages.

| Build | External packages | Evidence and selection |
| --- | ---: | --- |
| [CLI](third-party.md) | 12 | MIT texts, Unicode License V3 and nested credits. Keep the project license with the generated notices. |
| [Stock Linux](kde-blur.md) | 222 | Includes generated KDE blur and decoration clients. The XML identifies LGPL-2.1-or-later. The stock binary can bind the blur manager even when blur is disabled. |
| [Prepared Linux](debian-pilot.md#u69--install-the-private-linux-builds-with-matching-notices) | 221 | Prefer this build for private qualification. U49 drops Plasma from winit and U65 removes the separate decoration module from the clipboard dependency. Preserve the U30, U49 and U65 change records. |
| [Stock macOS](dispatch.md) | 143 | The linked dispatch 0.2.0 crate declares MIT. Its archive and tagged sources lack an authoritative copyright notice. The current text identifies the fallback attribution. |
| [Prepared macOS](dispatch-updates.md#u77--private-foundation-build) | 142 | Prefer the U77 pilot. Its patched Foundation uses dispatch2 0.3.1 and excludes dispatch 0.2.0. System dispatch and SDK-derived bindings remain. |

The stock desktop inventory reproduced 253 registry packages, one
vendored dependency and 258 distinct texts. The prepared Linux and
Apple notice bodies reproduced **633,812** and **374,937** bytes
respectively, matching the pinned digests. Use the matching pilot to
prepend the executable digest. Mixing notices across variants loses
the connection between the executable, its licenses and local changes.

The [Python wheel](../python/meridian_build.py) contains one Python
module, the project MIT license and wheel metadata. The CLI is a
separate installation with the workspace obligations above.

- Retain Apache 2.0 terms and modification markings, the nested
  `cfg_aliases` notice, Chromium credits, protocol and Khronos XML
  grants, the fallback icon and [all four font notices](workbench-licenses.md#embedded-assets-and-nested-terms).
  The [optional CJK font](../prototypes/shared/system_fonts.rs) comes
  from the user's machine. Both pilots rely on host desktop libraries.
- The application embeds Meridian's blank, singlet, [crown and
  achromat](achromat.md) prescriptions. The [101 N-series records](glass.md#source-and-rights)
  derive from a CC0 1.0 extract at the pinned database revision.
  Retain the record names, source digests and validity ranges. No
  manufacturer catalog, data sheet or trademark permission is included.
- Before redistribution reconcile the final package with its file list,
  change records and notices. Include the Rust standard library in the
  review. Its separate inventory is in
  `$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html`.
  Recheck any bundled runtime, installer or debugging payload outside
  the reviewed Cargo graphs.

## What remains open

For Linux, verify the **actual** candidate with the [prepared source
and executable audit](kde-blur.md#u49--reproduce-the-private-linux-build)
and [source revision check](debian-pilot.md#u119--check-the-application-source-before-comparing-packages).
For a stock build, resolve the scope of the LGPL terms and any source
and relinking obligations. For a stock Mac build, resolve the original
dispatch attribution. The private variants remove these specific inputs
only from their own builds.

Both Apple variants require an assessment against the
[applicable agreements](apple-bindings.md#public-terms-to-match-to-the-release)
for the actual account and channel. The checked Apple Silicon graph
selects 146 of 1,009 generated source files in seven binding crates.
Check the exact Xcode and SDK versions, compiler inputs and link map
against the final payload, including generated constants and inline code.
A successful launch and system framework references alone cannot settle
the rights to distribute compiled SDK-derived material.

For a future binary release, distinguish a [clean Debian runtime](debian-pilot.md#u60--clean-debian-13-runtime)
from a private prefix on a build host. A [fresh Mac profile](macos-local-install.md)
still runs on a machine with developer tools. Verify a clean Mac and the
[physical Linux workflow](https://github.com/david-hoffman/meridian-optics/issues/414)
separately. Signing, notarization and publication require separate
authorization. Verify the final signed payload, checksums and platform
trust decisions before delivery.

## Repeat the inventory

Prepare the [target caches](workbench-licenses.md#generate-and-check)
first. From the repository root, the first command adds the Intel Mac
graph for the [binding checks](apple-bindings.md). Only the cache fill
needs network access.

```sh
cargo fetch --locked --manifest-path prototypes/workbench/Cargo.toml --target x86_64-apple-darwin
python3 -B tools/notices.py --check
python3 -B data/glass/reference.py
cd prototypes/workbench
python3 -B notices.py --check
python3 -B apple_bindings.py --check
python3 -B test_audit_linux.py
python3 -B macos/test_apple_notices.py
python3 -B notices.py --release-check
```

The last command returned **1** as intended. It identified KDE protocol
rights, Apple SDK terms and dispatch attribution. The glass command
checks the extracted coefficients. Use its `--upstream` option with the
pinned database to recheck the original CC0 statements and hashes.
