# U17 · macOS binding provenance and packaging evidence

**Keep binary redistribution under review.** This engineering audit covers the workbench lockfile with SHA-256 `ae8e000f85b36cad69c7a09c67752d37fea838adafb59da993bf191bfbd10cf6`. Cargo 1.90.0 on Linux resolved both Apple architectures with `cargo tree --locked --offline --target aarch64-apple-darwin -e normal,build` and the corresponding x86_64 target. The active arm64 graph has 143 external packages. That initial Linux resolution used no Apple SDK, accepted no agreement and inspected no binary. The later [Apple Silicon link](#hosted-apple-silicon-results) is recorded separately.

## Which source was shipped upstream

The checksums of 14 active Objective-C, block and dispatch registry archives matched the lock. Their recorded VCS revisions establish the following groups in [objc2](https://github.com/madsmtm/objc2).

| Source revisions | Crates | Cargo declarations |
|---|---|---|
| 4fc083f, 5237cbf, e282618 | objc-sys 0.3.5, block2 0.5.1, objc2 0.5.3, objc2-foundation and objc2-app-kit 0.2.2 | MIT |
| 8d214f5, b4167b5, d7d2fa2, 7b1abfd | objc2-encode 4.1.0, block2 0.6.2, objc2 0.6.5, objc2-foundation 0.3.2 | MIT |
| 7b1abfd, 8852b42 | objc2-app-kit, objc2-core-foundation and objc2-core-graphics 0.3.2, dispatch2 0.3.1 | Zlib OR Apache-2.0 OR MIT |

All three historical revisions’ [LICENSE.txt](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt) matched the notice collector’s MIT text. All five newer revisions’ [LICENSE.md](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md) matched its guidance. The maintainers describe Apple SDK derivation, uncertainty around distributing derived works and the need for SDK linker stubs. That uncertainty survives the SPDX choices.

Checked each framework revision’s [generated submodule](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/.gitmodules) against every packaged file under `src/generated/`. Git blob IDs matched for **1,009 of 1,009** files in seven crates. The pinned trees were [447 earlier framework files](https://github.com/madsmtm/objc2-generated/tree/c6f6833048f7b420a71e0673cf2027b06f2b4db9), [561 newer framework files](https://github.com/madsmtm/objc2-generated/tree/4c2d6fb86d17ed4b4b7e68e80994788b60521987) and [one Dispatch module](https://github.com/madsmtm/objc2-generated/blob/872de032903eec3d718cfd3b35056b010c02e4cb/Dispatch/mod.rs). Those trees have no separate license file. Counts describe package contents. Features, compilation and linking determine what reaches the executable.

Separately, **dispatch 0.2.0** is the MIT-declared [rust-dispatch release](https://github.com/SSheldon/rust-dispatch/tree/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748). Its archive lacks original MIT text and a copyright line. [Issue 18](https://github.com/SSheldon/rust-dispatch/issues/18) contains a request for clarification and no authoritative answer. Retain the documented fallback and pending status in `docs/dispatch.md`. Cargo authorship and another project’s notice cannot establish the missing attribution.

## U51 · Predict generated source inputs

The [reviewed inventory](../prototypes/workbench/apple-bindings.json) lists
**146 of 1,009** generated paths for each of `aarch64-apple-darwin` and
`x86_64-apple-darwin`. Both sets match. From
`prototypes/workbench`, use Python 3.11 or newer and Rust 1.90.0.

```sh
cargo fetch --locked --target aarch64-apple-darwin --target x86_64-apple-darwin
python3 -B apple_bindings.py --check
python3 -B test_apple_bindings.py -v
python3 -B test_verify_apple_inputs.py -v
```

Only the fetch needs network access. Omit `--check` to generate a new
candidate inventory for review after a dependency change.

The [predictor](../prototypes/workbench/apple_bindings.py) reuses the notice
collector’s manifest, lock and crates.io archive checks. It resolves the
normal and build features separately for each target with locked, offline
Cargo. Each record includes crate, version, archive SHA-256, features,
packaged file count and selected paths relative to the crate root.
Each of six framework archives has a `src/generated/mod.rs` root and a flat
block of child modules gated by same-name Cargo features. All 1,002 child
declarations match individual files. The two targets each select 139 children
and seven roots, including Dispatch's single module.

The prediction covers only `src/generated/` in the seven audited archives.
It excludes other bindings, runtime crates and source outside those trees.
Item-level conditions, macro expansion, inlining and linker removal can
change what appears in an executable. These counts establish neither
embedded SDK content nor redistribution clearance.


### Verify the native compiler inputs

On Apple Silicon, run the following commands from the same directory.

```sh
cargo build --locked --offline
python3 -B verify_apple_inputs.py --target aarch64-apple-darwin
```

The [verification script](../prototypes/workbench/verify_apple_inputs.py)
runs the native build with Cargo JSON messages. It matches the workbench
executable, package IDs, features and the exact library artifacts in
that build. From each library it selects the matching rustc dependency
record (`.d`). The recorded generated paths must equal the prediction.
The source bytes must match the registry archive with the locked
checksum. Unrelated older builds in the target directory are ignored.

The parser targets the recorded Cargo and rustc versions. A new compiler
format, duplicate inputs, missing files or ambiguous paths require
review. Local Linux tests exercised dependency files in a directory
with spaces, stale artifacts, mismatched sources and optional environment
entries. On 16 December 2026 the [Apple Silicon job](https://github.com/david-hoffman/meridian-optics/actions/runs/49758651798/job/153287743118)
at `b1eb357` verified all 146 generated rustc inputs in seven crates.
The same job verified eight workbench frames and the private application
launch. The Intel target currently has a prediction only.

## U55 · Interpret the private release link

On an Apple Silicon Mac with Xcode and a graphical login, follow the
[local application pilot](../prototypes/workbench/macos/local_app.py).
From `prototypes/workbench` run the following commands.

```sh
cargo fetch --locked --target x86_64-unknown-linux-gnu --target aarch64-apple-darwin
python3 -B macos/test_local_app.py -v
python3 -B macos/local_app.py
```

The pilot runs one locked offline `cargo rustc --release` for the application.
A unique Apple linker map path forces a new final link. Cargo can reuse
cached dependencies. The [check](../prototypes/workbench/macos/link_map.py) matches
Cargo's package IDs and artifact paths, rustc's driver arguments, the mapped
arm64 output and the executable used to stage the bundle. It checks reported
members of the eight reviewed archives against `ar -t`. Only the summary,
tool versions and SHA-256 digests go to the log. The raw command and map
contain private paths and are removed with the disposable application.

A [hosted Apple Silicon trial](https://github.com/david-hoffman/meridian-optics/actions/runs/49765744702/job/153311594963)
reached the ninth workbench frame, then failed the release output
check. The test required two filenames to identify the same inode.
[Cargo 1.90](https://github.com/rust-lang/cargo/blob/rust-1.90.0/crates/cargo-util/src/paths.rs#L642-L671)
normally copies the executable on macOS to avoid a Gatekeeper race.
It can fall back to a hard link on EAGAIN. The pilot checks both
regular files and compares every byte. The reported binary SHA-256
comes from that same comparison. A different map, duplicate output,
unexpected filename, symlink or changed byte still fails verification.
The pilot also records linker tables and tool versions.

* `input=yes` means the archive appeared as a driver argument. `unknown`
  means that attribution could not be made.
* `objects` counts object rows for that archive. `live` and `dead` count
  rows attributed to those objects in the symbols and dead-stripped
  tables. An object may have both. Entries include data and labels.
* A zero count cannot establish absence. Optimizations, generics and
  inlining can move work to other objects. Archive attribution cannot
  identify the generated source lines present in the executable.

The parser requires the reviewed Cargo release layout and Apple map
tables, including dead-strip records. An unfamiliar layout needs review.
Linux fixtures exercise the parser only.

### Hosted Apple Silicon results

The [16 December 2026 build](https://github.com/david-hoffman/meridian-optics/actions/runs/49768918517/job/153322365265)
of `e988ffc` passed with Rust and Cargo 1.90.0, Xcode 26.6, clang 21.0.0,
SDK 26.5 and ld 1267.0. The pilot found all eight release archives on
the driver command. LaunchServices started a fresh private instance,
which initialized its recovery store and quit. The map attributes six
live rows to **dispatch 0.2.0**. Its missing original MIT attribution
remains a distribution issue. The similarly named dispatch2 is a
different dependency.

| Release archive | Objects | Live rows | Dead rows |
|---|---:|---:|---:|
| dispatch 0.2.0 | 1 | 6 | 63 |
| dispatch2 0.3.1 | 0 | 0 | 0 |
| objc2-app-kit 0.2.2 | 16 | 652 | 5,325 |
| objc2-app-kit 0.3.2 | 10 | 265 | 3,115 |
| objc2-core-foundation 0.3.2 | 0 | 0 | 0 |
| objc2-core-graphics 0.3.2 | 0 | 0 | 0 |
| objc2-foundation 0.2.2 | 13 | 139 | 3,607 |
| objc2-foundation 0.3.2 | 11 | 105 | 3,075 |

The log contains each archive digest. It reports SHA-256
`bde7d11c9da5749f16bcff54cb0a7d57aeb8dae5250355ab6ce98ce6083111c5`
for the binary and
`6e14cbbd80b51cf0daf5aa3edcb2077fdca2a41283bfa4c7cd3cb7aa214a45b0`
for the private map. These identify this run only. The U51 compiler
records came from a separate development build. Keep all U17
distribution questions open.

## U70 · Match release inputs to the private application

Run the [private pilot](macos-local-install.md#run-on-an-apple-silicon-mac)
on Apple Silicon. U51 still checks the debug build independently. In
the release pilot look for a line beginning `U70 release` in the same
log as the U55 binary digest and eight archive entries. Expect 146
generated inputs from seven crates, prediction records SHA-256
`06f51dbe8df32ff92bcd50eada039b0991a0dde9d779153707c99cb1d353cda1`.

One Cargo invocation supplies the release compiler records and final
link. Its unique map path forces a new application link. Dependencies
may be cached. The [input check](../prototypes/workbench/verify_apple_inputs.py)
compares the seven library paths, versions and targets directly with
the release inventory. The eighth archive is dispatch 0.2.0, which
has no generated bindings in this inventory. Every reviewed output
must have one owner. The pilot checks distinct archive and metadata
files, release settings, the application package ID, source path and
executable. It checks file hashes again after the input audit and
verifies the same executable digest when staging the application.

For portable checks from `prototypes/workbench`, run

```sh
python3 -B test_apple_bindings.py -v
python3 -B test_verify_apple_inputs.py -v
python3 -B macos/test_local_app.py -v
```

On Debian 13 all 26 controls passed under Python 3.12 and optimized
3.13. A separate synthetic Cargo trace matched the seven real locked
archives, then rejected an altered generated file in each crate.
Independent checks rejected duplicate file ownership, mixed profiles
and changed executables.

The [hosted Apple Silicon job](https://github.com/david-hoffman/meridian-optics/actions/runs/49776283066/job/153347617121)
on `9c90bee` passed the combined check. Rust and Cargo 1.90.0, Xcode
26.6, clang 21.0.0, SDK 26.5 and ld 1267.0 produced a match for the
146 inputs and all eight archive identities. The pilot validated
the staged application, launched it, then verified five bundled probe
frames and the file workflow. The standard build still has six live
link-map rows for dispatch 0.2.0.

| Evidence from this job | SHA-256 |
| --- | --- |
| Staged executable | `7d0319e1a74ac3d4904cc73c06d66fb3c7385e51d79b62c7494b2e207f038f92` |
| Link map | `5ea7191037ded6550ec706269620b10b46a85b52ddc5394fd87ad864a2344516` |

A match cannot identify which generated source lines survived
optimization or resolve the rights to redistribute the binary.
The [private change](dispatch-updates.md#u77--private-foundation-build)
requires its own evidence.

## Public terms to match to the release

Apple’s [terms index](https://developer.apple.com/support/terms/) links the [Xcode and Apple SDKs Agreement](https://www.apple.com/legal/sla/docs/xcode.pdf), EA2002 dated 06/08/2026, PDF SHA-256 `5e6bd16bcba3dd591bde1c57f7c6f19f08a194c84cdc54485c4660f90e2a26ec`. Sections 1 and 2.2 define SDK contents including headers and APIs and describe testing and development. Section 2.4 expressly addresses distribution of compliant macOS applications and libraries outside the Store and separately requires the developer program agreement for Store distribution. Sections 2.5–2.7 address copies, notices, redistribution and derivative works of Apple Software, including exceptions. Those provisions leave the treatment of these generated bindings for release review.

Compare the actual agreements for the chosen channel. The public [Developer Program License Agreement](https://developer.apple.com/support/terms/apple-developer-program-license-agreement/) dated October 29, 2026 points to the accepted account version. Review §§2.4–2.6 and 7.5–7.6, signing and notarization §§5.1–5.3, and the interaction with Xcode terms in §14.11 and Xcode §8.7. A notarization ticket addresses security checks.

## Evidence still needed

1. Record the release channel, build host, Xcode/SDK versions, applicable agreements and a qualified assessment of generated source versus compiled distribution. Track any SDK-derived constants, inline implementations and documentation separately.
2. Retain the exact target and feature graphs, input checksums and linker map. Inspect the Mach-O load commands and bundle, installer, debug and source payloads for copied SDK headers, stubs, frameworks or generated files. Dynamic framework references alone cannot establish what was embedded.
3. Resolve the dispatch attribution or prove removal, reconcile final contents against reviewed notices and verify the signed release candidate on Apple hardware. Keep the release check pending until each applicable review closes. Linux protocol provenance remains separate.
