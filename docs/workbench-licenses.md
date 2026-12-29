# U17 · Workbench dependency and asset notices

**Binary redistribution is deferred.** M2 uses [local source builds](../prototypes/workbench/README.md#run-from-source).
U17 remains a prerequisite for a binary release candidate under R03.
Preserve the notice and release checks for private package trials. See the [M6 target review](distribution-review.md) for the exact build variants and outstanding rights questions.

The workbench has its own
[manifest](../prototypes/workbench/Cargo.toml) and lockfile. Its notice file
covers the normal and build dependencies of this prototype, including the
12 external packages in the [core workspace](third-party.md).

| Target | Third-party packages | Unique to target |
| --- | ---: | ---: |
| x86_64-unknown-linux-gnu | 222 | 111 |
| aarch64-apple-darwin | 143 | 32 |
| Combined | 254 | 143 |

The two target graphs share 111 packages. Counts distinguish multiple
versions of a crate and exclude Meridian’s three local MIT packages.
Linux has 221 registry packages and one vendored dependency. All 143 macOS
packages come from the registry. Across both targets there are 253 distinct
registry packages and the Linux-only [U30 AccessKit backport](../prototypes/shared/accesskit_atspi_common/README.md).
The grid and workbench share this source. The collector verifies its exact
version, location, target selection and SHA-256 over sorted relative paths
and file hashes, including the MIT and Chromium notices from the original
AccessKit revision. Every other third-party package must be from crates.io.
The [Mac pilot](macos-local-install.md) reproduced the same inventory on
Apple Silicon. A final distribution bundle still needs a separate review.

## Local packaging tests

The [Debian package pilot](debian-pilot.md) and the [Apple Silicon
bundle pilot](macos-local-install.md) stage the full notices in temporary
installation roots. The optional [prepared Linux mode](debian-pilot.md#u69--install-the-private-linux-builds-with-matching-notices)
checks 218 registry records and three local changes and identifies the
exact executable in each notice file. The stock counts above still
apply to ordinary builds. Both modes retain the release check. The [Apple
binding inventory](apple-bindings.md) records the upstream source checks.
The [dispatch dependency review](dispatch-updates.md) identifies the
remaining legacy windowing dependency and the options for its removal.
The [U77 experiment](dispatch-updates.md#u77--private-foundation-build)
builds a modified Foundation only in a temporary directory. Its source
and notice inventory differ from the standard application. No U77
binary or package is approved for distribution.

## U83 · Private Apple Silicon notices

The [private Foundation experiment](dispatch-updates.md#u77--private-foundation-build)
uses **142** normal and build dependencies on Apple Silicon. Compare
its package list to the 143 in the stock Mac build. The private
experiment drops `dispatch 0.2.0`, retains `dispatch2 0.3.1` and
builds a patched `objc2-foundation 0.2.2` from the temporary source
tree. System dispatch is still used.

After filling the locked Linux and both Mac target caches as described
in the experiment, run these checks in `prototypes/workbench`.

```sh
python3 -B macos/test_apple_notices.py -v
python3 -B macos/test_private_foundation.py -v
python3 -B notices.py --check
```

The [collector](../prototypes/workbench/macos/apple_notices.py) verifies the
private lockfile, target feature graph, local origins and patched tree.
It reads 141 checksum-verified registry archives and the staged Foundation
sources, including the upstream MIT text and the change record. It retains
the original archive hash for every package, the patched tree hash,
font credits, SDK guidance, the project license and 108 distinct indexed
texts. The body is 374,937 bytes with SHA-256
`933668689215e8577010ff0fb4dc4882889c176fa34e2663fdb86555b2dc234c`.
Rebuilding in a different directory must give identical bytes. Review
changed origins, feature selection and terms before changing this digest.

The native run checks the release file against the [link evidence](apple-bindings.md#u70--match-release-inputs-to-the-private-application).
It prepends the executable SHA-256 to the reviewed body, creates
`PRIVATE-NOTICES.txt` exclusively in the disposable build directory
and rechecks both files through callback and window testing. The log
reports both notice digests. The combined digest depends on the
executable. The [U87 launch](dispatch-updates.md#u87--private-release-launch)
checks those exact bytes in the temporary application before launch and
after quit. A Linux control cannot establish a native executable match.

The [Apple Silicon run at `884741a`](https://github.com/david-hoffman/meridian-optics/actions/runs/50599138874/job/156129869859)
matched the body above. The executable-bound file had SHA-256
`8fb5d1eb42ce249fc6c4dec38ec63dca4c5421ba14760aa3fd80b7360d5cfb69`
for that build. Both variants passed eleven window checks.
The experiment grants no distribution approval. The standard application
keeps the original notices and all three review items below.

## Open redistribution questions

1. **KDE blur on Linux.** The MIT [Wayland bindings](https://docs.rs/crate/wayland-protocols-plasma/0.3.12/source/src/lib.rs)
   generate a client from [blur.xml](https://docs.rs/crate/wayland-protocols-plasma/0.3.12/source/plasma-wayland-protocols/src/protocols/blur.xml),
   marked LGPL-2.1-or-later by Martin Gräßlin and Marco Martin.
   [winit’s KWin integration](https://docs.rs/crate/winit/0.30.13/source/src/platform_impl/linux/wayland/types/kwin_blur.rs)
   references the generated types. The collector preserves the XML credits
   and LGPL text. The [Linux binary audit](kde-blur.md) found generated
   symbols and a live manager bind. A [private Linux build](kde-blur.md#u49--reproduce-the-private-linux-build)
   omits the unused client and the [separate server-decoration
   input](kde-blur.md#u65--check-the-remaining-decoration-client).
   The default build still selects both. Review
   source and relinking duties before any distribution. A notice
   alone cannot resolve that question.
2. **Apple SDK-derived bindings.** The [objc2 maintainers](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md)
   explicitly identify uncertainty around redistribution of derived SDK work.
   Check the applicable Xcode agreement against the intended signed app,
   including its actual contents. The file retains [the historical MIT
   notice](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt)
   and the newer upstream guidance. The [generated source inventory](apple-bindings.md#u51--predict-generated-source-inputs)
   covers both Apple target graphs and includes a native Apple Silicon check.
3. **Dispatch attribution.** The [dispatch 0.2.0 archive](https://docs.rs/crate/dispatch/0.2.0/source/Cargo.toml.orig)
   declares MIT and names Steven Sheldon. It omits a separate license file.
   The notice file identifies the Cargo author and labels the shared MIT
   text as a fallback. See the [historical attribution review](dispatch.md) and the
   [upstream project](https://github.com/SSheldon/rust-dispatch/tree/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748).

## Generate and check

Use Python 3.11 or newer and the repository Rust toolchain. Run from the
repository root. Only the initial cache fill needs the network.

```sh
cargo fetch --locked --manifest-path prototypes/workbench/Cargo.toml \
  --target x86_64-unknown-linux-gnu --target aarch64-apple-darwin
python3 prototypes/workbench/notices.py --check
python3 prototypes/workbench/notices.py
python3 prototypes/workbench/notices.py --release-check
```

The first Python command verifies the reviewed inventory without writing.
The second writes `prototypes/workbench/target/THIRD-PARTY-NOTICES.txt`
atomically. The last returns failure while the questions above are open.
A future bundle needs the project [LICENSE](../LICENSE) and its verified
notices, plus a separate review of any added runtime libraries, platform
components, installer assets and toolchain artifacts.

Run `python3 -B prototypes/workbench/test_notices.py -v` to check
the command behavior offline. With pending items in the fixture,
both check modes identify each outstanding question and write no file.
Only the release check returns failure. A changed digest must leave
any previous notice file intact. These tests do not resolve the
redistribution questions.

The [collector](../prototypes/workbench/notices.py) uses offline Cargo metadata
for source identity and `cargo tree --edges normal,build` for active packages.
The current eframe configuration uses Glow. Optional wgpu packages can
appear in metadata even though Cargo omits them from this build. The
collector verifies the manifest, lockfile and each selected crates.io archive
by SHA-256. It reads members directly, credits source authors and groups
identical texts under numbered references. The combined file contains 258
distinct texts and has SHA-256
`a26b29985be8cbc77b5b2049c48566c2d4238770352128d5fc25f70d5d07d868`.

For the two Linux Wayland protocol crates the collector also checks the
selected client features and verifies the Git blob IDs of both versions of
`server-decoration.xml`, `blur.xml` and the full LGPL 2.1 text. Both
package entries now point to the shared license text. See the
[protocol sources and binary checks](kde-blur.md#server-decoration)
for what these checks establish.

When changing dependencies, inspect the affected archives and features
for new data, source headers, exceptions and upstream notices. Refresh the
pins only after comparing the old and new inventories. A matching digest
verifies reproducibility for the reviewed inputs. It cannot establish rights
to redistribute additional artifacts.

## Embedded assets and nested terms

[epaint_default_fonts 0.33.3](https://docs.rs/crate/epaint_default_fonts/0.33.3/source/fonts/)
embeds four unmodified fonts. Each entry records the font hash, the supplied
license file and any embedded copyright and trademark strings from the
OpenType name table.

| Asset | Preserved terms |
| --- | --- |
| Hack-Regular.ttf | Hack-Regular.txt includes Source Foundry MIT, DejaVu public domain and Bitstream Vera reserved names |
| NotoEmoji-Regular.ttf | OFL.txt, SIL Open Font License 1.1, Google copyright and Noto trademark |
| Ubuntu-Light.ttf | UFL.txt, Ubuntu Font Licence 1.0, Canonical copyright and trademarks |
| emoji-icon-font.ttf | emoji-icon-font-mit-license.txt, John Slegers MIT |

The collector also records eframe’s native fallback icon under the
[egui repository notice](https://github.com/emilk/egui/blob/44cdd653e2317d300fb8a6c9c36b03f23991e803/LICENSE-MIT).
Meridian supplies both embedded fixtures, the singlet and the single plane in air.

Additional notices include the [Chromium BSD terms in AccessKit](https://github.com/AccessKit/accesskit/blob/5801c4a49ff9b2c9ec3f77b3c31272d0da4c5cd3/LICENSE.chromium),
W3C keyboard and cursor grants, the [MIT/X cursor terms](https://sources.debian.org/src/xcb-util-cursor/0.1.5-1/debian/copyright/),
the rfd portal helper, the Independent JPEG Group acknowledgment, DPI’s
libm notice, Unicode data terms, Wayland protocol notices and Khronos XML
headers. The ANGLE supplement uses the [upstream license](https://github.com/google/angle/blob/main/LICENSE)
identified by Git blob `0f65fd60fd68d465a2283378849f16532f5ee4f1`.
For omitted top-level notices the collector uses the matching upstream
monorepo license or a shared standard text and identifies that choice in
the package index. Alternative grants are retained where supplied.
