# U17 · Workbench dispatch replacement options

**Prefer a coordinated stable update.** No compatible one is published in the [crates.io index](https://index.crates.io/config.json) reviewed December 15, 2026. Keep the current lock while evaluating the release gate. The separate SDK provenance review applies to all three options.

## Stable dependency evidence

- [arboard 3.7.0](https://index.crates.io/ar/bo/arboard) already uses objc2 0.6 and Foundation/AppKit 0.3. Its resolved versions 0.6.5 and 0.3.2 are current stable releases, as are arboard and [dispatch2 0.3.1](https://index.crates.io/di/sp/dispatch2). glutin 0.32.3 and rfd 0.17.2 already select the newer dispatch2. A clipboard update or disabling clipboard leaves the old path intact.
- [winit 0.30.13](https://index.crates.io/wi/ni/winit), current stable, requests objc2 ^0.5.2 and objc2-foundation ^0.2.2 with `dispatch` enabled on macOS. [Foundation 0.2.2](https://index.crates.io/ob/jc/objc2-foundation) selects [dispatch ^0.2.0](https://index.crates.io/di/sp/dispatch). There is no newer compatible release of either. Cargo cannot resolve those constraints to Foundation 0.3 or the separately named dispatch2. Feature unification retains the requested feature.
- [eframe](https://index.crates.io/ef/ra/eframe) 0.33.3 is current for Rust 1.90. From 0.34.0 (Rust 1.92) through current 0.38.1 (Rust 1.95), newer macOS bindings coexist with winit ^0.30.13. [glutin-winit 0.5.0](https://index.crates.io/gl/ut/glutin-winit) requires ^0.30.0. [winit-appkit 0.31.0-beta.5](https://index.crates.io/wi/ni/winit-appkit) uses dispatch2, but entails a prerelease window integration outside those constraints. [accesskit_macos](https://index.crates.io/ac/ce/accesskit_macos) 0.22.2 and current 0.27.3 both depend on older Foundation, so fully unifying versions is a separate question.
- Reassess when a stable winit 0.30 backport or a compatible eframe, egui-winit and glutin-winit set lands. Check supported Rust versions, every activated feature, notices and native regressions.

## Isolated contingency probes

Only dependency resolution was tested with Rust 1.90.0 on Linux. No application was built or edited. Compared sorted `cargo tree --locked --offline --target TARGET -e normal,build --prefix none --format '{p} [{f}]'` sets for both Apple architectures and x86_64 Linux.

1. **Prefer upstreaming an isolated winit fix if a backport is needed.** Removing the macOS Foundation `dispatch` feature in a scratch winit manifest and adding existing dispatch2 0.3.1 and aliased objc2 0.6.5 removed exactly the legacy crate and feature from both Mac graphs. Linux package versions and features were unchanged. iOS still keeps the legacy entry in Cargo.lock. A real source backport must adapt keyboard and scale handling in `event.rs` and `monitor.rs`, plus window/delegate ownership, handle access and destruction in `window.rs`. Transfer to dispatch2’s main-thread utilities with independently checked version-specific markers. Avoid casts between objc2 generations. A local winit fork carries additional source, notice and maintenance costs.
2. **Last resort, private adapter.** The sole use in [Foundation](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-foundation/src/thread.rs#L107-L121) is `Queue::main().exec_sync(work)`. A private, unpublished, original Cargo path patch exposing only these methods could forward the closure through [dispatch2::run_on_main](https://github.com/madsmtm/objc2/blob/8852b424193ca41602281b3d7540d7c8ed51e49a/crates/dispatch2/src/main_thread_bound.rs#L29-L46), preserving its return value and borrowing. In a separate scratch graph, explicit lock update to `dispatch 0.2.0+meridian.1` changed only that entry. Other feature sets were identical. This option masquerades under another package name and offers no general queue API. Require strict source pinning, consumer checks and a removal plan if pursued.

For any replacement re-audit provenance, notices and target graph. Exercise synchronous return and borrowed closures from workers with an active event loop, reentrant main-thread handling, window teardown, keyboard layouts, display scaling, accessibility, clipboard and native sheets on a Mac. Graph resolution provides no native execution evidence.

## U77 · Private Foundation build

This optional experiment changes the one synchronous call in the
locked Foundation 0.2.2 source. The production manifest and lockfile
are unchanged. Nothing from the temporary build is installed or
distributed.

[Preparation](../prototypes/workbench/prepare_apple.py) verifies the
upstream archive and stages an unpublished build. It preserves the
public feature and method signatures and all 168 generated Foundation
files. The callback runs through the already locked dispatch2 0.3.1.
Inside the closure Foundation checks its own main-thread marker before
calling the user function. The two objc2 generations retain their own
types. A missing marker fails after return from the dispatch callback.

The package and feature sets must match the originals on Linux and
remove exactly dispatch 0.2.0 on both Apple targets. The release audit
checks Cargo identity, compiler inputs, linker arguments and map
membership. It checks active dispatch2 source files against the locked
archive, including the callback implementation. Unhashed duplicate
archives and references to the legacy Rust library fail the private
check. System dispatch in macOS remains necessary.

From `prototypes/workbench` on Apple Silicon, first fill the cache.
The remaining commands run offline with Rust 1.90.0 and Python 3.11+.

```sh
cargo fetch --locked --target x86_64-unknown-linux-gnu \
  --target aarch64-apple-darwin --target x86_64-apple-darwin
python3 -B test_prepare_apple.py
python3 -B test_verify_apple_inputs.py
python3 -B macos/test_local_app.py
python3 -B macos/test_apple_notices.py
python3 -B macos/test_private_foundation.py
python3 -B macos/private_foundation.py
```

Use a fresh output directory for the [eleven PNGs](../prototypes/workbench/macos/README.md#u82--verify-three-study-exports) in
`target/private-foundation-smoke`. The [runner](../prototypes/workbench/macos/private_foundation.py)
requires a fresh release target and builds the [thread probe](../prototypes/workbench/macos/foundation_probe.rs)
against the exact Foundation archive from that release. It checks
a borrowed callback on a worker, reentry from the main thread, bound
object destruction and explicit run-loop termination. A missing
result, timeout or changed input fails the run. A separate debug
build exercises the prepared sources with the existing native window
checks, including the 200-row lens, saved files and paired study.
The [U83 notice check](workbench-licenses.md#u83--private-apple-silicon-notices)
binds the notice text to the private release executable before the
callback run. The [private release launch](#u87--private-release-launch)
uses those same bytes. Only the rendered frames and CI log remain afterward.

The Linux control runs the same source preparation and window checks
on a private X11 display with `--linux-control`. It cannot exercise
the Apple link or dispatch behavior. Keep U17 open for source and
notice review, native input, teardown, and SDK redistribution terms.
Remove the private patch when the upstream stable dependencies no
longer require the legacy dispatch crate.

### First Apple Silicon link

The [first hosted run](https://github.com/david-hoffman/meridian-optics/actions/runs/50594842096/job/156116476399)
on `2b2edcd` matched 146 compiler inputs across seven binding crates
and all seven expected private link archives. The old dispatch archive
was absent. The dispatch2 archive contributed no separately attributed
rows. Inlining can erase those labels.

The callback probe then failed to link. Its `panic=abort` setting
conflicted with the release libraries using the C-unwind ABI. A small
separate Rust 1.90 C-unwind library reproduced the compiler rejection
on Linux. Using `panic=unwind` for the probe preserved all release
inputs and passed the local link control. The runner test now checks
that setting. Check the hosted callback and rendered frames separately.

The [rerun on 62f325f](https://github.com/david-hoffman/meridian-optics/actions/runs/50595753555/job/156119310680)
verified the same generated inputs and seven archive identities. It
passed the main-thread and worker callbacks, reentry, bound object
destruction and explicit run-loop stop. All nine native frames passed.
The private executable had SHA-256
`d444e8f53ce7c76d1cb1717dfc55082aef7dab88dc8dd5ddb1d91dc3cf7d7ae0`.
This concludes the U77 experiment. Keep the stock graph unchanged and
the redistribution review open under U17.

## U87 · Private release launch

The callback probe exercises the linked Foundation library. The eleven
rendered frames come from a debug build. To check startup of the release
itself, run the U77 commands above from a graphical Apple Silicon session.
The stock local application check and this private check each use a fresh
directory and a separate home.

After the callback returns, the runner reads the version from the verified
private manifest. It checks the prepared project license and stages a
temporary application containing the linked release, its property list,
`LICENSE` and the U83 file as `THIRD-PARTY-NOTICES.txt`. The
[local pilot](macos-local-install.md) inspects the Mach-O architecture,
loader and direct dependencies, verifies the exact inventory and bytes
against the release digest and resources, and lints the property list.

LaunchServices must return the requested application and executable.
The new instance must initialize its recovery store and quit normally.
The pilot checks the inventory, executable digest and resource bytes again
after exit. Match the digest in the U87 log line to the private release
link, then check for the separate U77 frame result. A failed quit or a
changed file stops the run before any frame evidence is published.

The Linux control skips release staging and launch. Portable tests run
the real staging and inventory code with fixtures for Mach-O inspection,
property list lint and LaunchServices. A successful launch does not
establish clean installation, physical input, signing or redistribution
rights. All U17 holds remain in effect.

### Hosted release check

The [Apple Silicon run at `e77fb9b`](https://github.com/david-hoffman/meridian-optics/actions/runs/50602810124/job/156141353393)
launched both the stock and private releases. Each started with a new
home, initialized the recovery store and quit. For the private executable
the U87 check after exit matched the U77 release link. The verified
digests for that run were

| Private payload | SHA-256 |
| --- | --- |
| Executable | `59bca64f761d1df474a812fe796c87e12420f89133c4a0c2d2a9ed4c80cfb2e8` |
| Bound notices | `12896968631d2e0aabe84ba8b2e1b20fc145dd19333c8506695ce4e71d2f243d` |

The separate private debug run verified eleven frames, three study
exports and five RMS radii recalculated from detector hits. No application
or installer was retained.
