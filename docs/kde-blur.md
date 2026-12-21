# U17 · Linux workbench and KDE blur

The workbench does not request a blur effect. Two tested Linux binaries
nevertheless contained generated KDE blur code and bound the version 1
manager when the compositor advertised it. A separate experiment removed
this integration while retaining native Wayland and the accessibility
adapter. The [binary release review](workbench-licenses.md) remains open.

## U49 · Reproduce the private Linux build

The [preparation tool](../prototypes/workbench/prepare_linux.py) creates
a second, private source tree. U49 excludes the KDE blur client. U65 also
excludes the unused server-decoration client in the separate clipboard
dependency. The normal build still uses the original packages. Both
display backends stay enabled in the private variant.

On Linux x86-64 use Python 3.11 or newer, GNU binutils and the pinned
Rust toolchain. Begin at the repository root. Use a trusted checkout,
toolchain, Cargo configuration and package cache. The first fetch needs
network access. Use a private scratch parent outside the repository and
Cargo home. Keep all output under the prepared workbench's own target
directory for the [artifact check](../prototypes/workbench/audit_linux.py).

```bash
set -eu
cargo fetch --locked --manifest-path prototypes/workbench/Cargo.toml \
    --target x86_64-unknown-linux-gnu
python3 -B prototypes/workbench/test_prepare_linux.py -v
python3 -B prototypes/workbench/test_audit_linux.py -v
scratch=$(mktemp -d)
root="$scratch/source"
python3 -B prototypes/workbench/prepare_linux.py "$root"
(
    cd "$root/prototypes/workbench"
    export CARGO_TARGET_DIR="$PWD/target"
    cargo build --release --locked --offline
    cargo test --release --locked --offline
)
app="$root/prototypes/workbench/target/release/meridian-workbench"
python3 -B prototypes/workbench/audit_linux.py "$root" "$app"
AT_SPI_PYTHON=/usr/bin/python3 python3 -B prototypes/workbench/smoke-x11.py --binary "$app"
```

The last command requires the [X11 walkthrough dependencies](../prototypes/workbench/README.md).
CI exercises the preparation and audit tests. Repeat the full diagnostic
build separately after a dependency change.

## U65 · Check the remaining decoration client

The original U49 experiment still compiled the KDE server-decoration
module from `wayland-protocols-misc` through the clipboard dependency.
The linker could drop the unused code, so checking the final executable
alone could miss this input. Use the preparation and audit commands
above to check the current variant.

The private copy comes from `wayland-protocols-misc` 0.3.12, archive
SHA-256 `6e9567599ef23e09b8dad6e429e5738d4509dfc46b3b21f32841a304d16b29c8`.
The tool verifies its [upstream revision and XML](#server-decoration).
It drops the last module in `src/lib.rs` (lines 104–116), its
`protocols/server-decoration.xml` and the upstream development lockfile.
It marks the edited source and adds a change record. All ten other
files match upstream. The MIT text and the three remaining XML credits
cover GTK primary selection, virtual keyboard and input method v2.
The private inventory omits only the removed XML, its Git credit and
the accompanying LGPL supplement from the old misc record. The stock
notices and all distribution holds remain in force.

The active Linux graph has 224 packages. Three are Meridian crates,
218 are registry packages and three are path overrides (U30, U49 and
U65). The version and feature sets match U49 exactly. The audit compares
all three compiler output rules and both input rules in the misc
dependency file against the prepared Rust paths. The XML is read by a
procedural macro and absent from that file. The source digest and an
independent comparison against the original archive cover it.

| Debian 13 amd64, Rust 1.90.0 | SHA-256 |
| --- | --- |
| Prepared misc tree | `7f416545887fe301a17a111c0f96bb887f7df9815d6feebae5e5ce0f7ae33835` |
| Private notice inventory | `9fceaa87df9ec75d8d135eb6e7534e6c95884511c157faade1e8976293767cb7` |
| Compiled misc library | `d53cb4f419f50ff3a8f09448588693a9804cbd68b1aa80957addf5e884a510a5` |
| Private workbench | `906cc7a7c75cc8470b1b0b3dc7158070ed51675f60bb36fa47514fbc7f362175` |

The clean release build used application sources from `3c2b250`, also
checked against `cf484bc`. These build hashes identify the tested files.
The tools pin source and inventory hashes across builds. In the stock
release library a byte search found 73 occurrences of
`org_kde_kwin_server_decoration`. The private library contained zero.
Both retained names for the other three protocols. The unstripped
private executable retained X11, Wayland and accessibility markers and
passed the negative symbol and string checks.

The private release passed 146 workbench tests, with two opt-in tests
skipped. Fcitx Pinyin saved the exact singlet as `Étalon光学.json` on X11
and as `lens光学.json` on Sway at 1× and 2×. Both Sway runs checked
candidate cancellation, clipboard readback and AT-SPI focus. Reproduce
with the [private input harness](path-entry.md#reproduce-the-check)
and pass `--binary "$app"` to the native scripts. Recheck on a physical
KWin desktop before qualifying the variant. These diagnostics assume
trusted inputs and build tools. They cannot establish legal clearance.
For a private installation, retain the whole prepared root and use the
[U69 pilot](debian-pilot.md#u69--install-the-private-linux-builds-with-matching-notices)
to include matching notices during upgrade and rollback.

## U145 · Compare the clients under KWin

On Debian 13 amd64, the stock and U65 release builds saved **the same
focused singlet**. All five pairs of screenshots matched byte for byte
in both complete comparisons. The driver checks the detector marks
independently of the text and window border.

The [nested test](../prototypes/workbench/smoke-kwin.py) uses two
disposable profiles. Each has its own D-Bus session and KWin 6.3.6
with Qt 6.8.2 and Breeze decorations. Xvfb hosts the compositor and
receives mouse and keyboard events from XTest. The workbench has no
`DISPLAY`. It connects to KWin over Wayland. XWayland is disabled.

1. Start from the default 128 × 16 singlet and click **Best RMS**.
   With all 2,048 area rays transmitted, the radius falls from 39.263
   to 13.108 µm. The two spot images must differ.
2. Double-click the title bar to maximize and restore. Read the configure
   event and require a fresh buffer of the requested size attached and
   committed on the original surface. The client area goes from 1280 × 820
   to 1460 × 904 and back. Compare the restored detector with the focused one.
3. Undo and refocus by keyboard. Save to a new file, open the blank
   starter and reopen the saved design. The gap was 48.62540776710226 mm,
   within 10⁻⁹ mm of the [independent 128-ring estimate](validation.md#error-budgets).
   All other prescription values must match the example. The 410 × 260
   detector crop must return to the same pixels. The two builds must
   agree on the initial, focused and maximized crops and every saved byte.

The compositor used QPainter. Both clients saw the KDE server-decoration
manager and left it unbound. They used the standard xdg-decoration manager
and received mode 2 (server-side). **Neither session offered blur.** The
previous [registry comparison](#check-a-local-release-build) exercises an
advertised blur manager. A physical KWin desktop with blur enabled remains
a separate check. The accessibility service reported its usual cache
warning. KWin also reported missing menu and PipeWire services. No menu
integration, screencast or speech is assessed here.

To reproduce, first follow [U49](#u49--reproduce-the-private-linux-build)
through the release build, keeping the prepared source tree intact.
Use the [X11 and AT-SPI prerequisites](../prototypes/workbench/README.md)
plus `xwininfo`, `kwin-wayland` and `kwin-style-breeze`. Run from a trusted
checkout with committed application inputs. The driver expects the
Debian 13 title bar geometry, English labels and software rendering.
It checks the private preparation against HEAD, runs the inventory and
binary audits, and builds stock offline with the locked manifest.

```sh
python3 -B prototypes/workbench/test_kwin.py -v
AT_SPI_PYTHON=/usr/bin/python3 python3 -B prototypes/workbench/smoke-kwin.py "$root"
```

The Linux CI job runs the protocol controls. The full nested comparison
is a local diagnostic. Keep the logs, builds and test profiles private.
The test prints the location of its images and protocol logs. The
source comparison and binary audit assume trusted build tools and
artifacts. They do not establish permission to redistribute.

| Input or result at `5c986f0` | SHA-256 |
| --- | --- |
| Stock release | `622ef688ef86af9f8f68108c769306b92c9f81f743a02641d8fcc53086e4850b` |
| U65 release | `81c70d5493642caceb900bfea8bb5802f9193136333cdfa66278da51cffca9a4` |
| Both focused prescriptions | `3e717c5c628ecff5b44ed62ea4e09bc9b34af62a466da97b7e684844e8854a9c` |

## Original U49 evidence

### Source and notices

The tool checks the manifest, lockfile, project license, Rust toolchain
specification, the patched packages and Linux dependency graph. It
reads the original winit 0.30.13 archive after verifying its SHA-256,
applies fixed line ranges to five files and writes a new source copy.
It does not modify the Cargo registry. The copy omits the blur client,
upstream development lockfile, example PNGs and documentation SVGs.
The Wayland blur setter keeps its public signature and has no effect.
The image examples in the private copy are unusable.

Seven archive members matched Git blobs at [winit e9809ef](https://github.com/rust-windowing/winit/tree/e9809ef54b18499bb4f2cac945719ecc2a61061b).
These were the original manifest, the four affected Wayland sources,
LICENSE and the keyboard source. Cargo generated the packaged manifest.
Each modified file carries a change header. The private winit directory
includes `MERIDIAN-CHANGES.txt`, Apache-2.0 terms and the W3C keyboard
credits. The original diagnostic read the pinned Plasma archive to verify
the LGPL text for the separate server-decoration protocol in
`wayland-protocols-misc`.

The verified graph had 224 active packages including three Meridian
crates, 219 registry packages and two path overrides. The only removed
package was Plasma. Its winit feature disappeared too. The prepared
notice inventory digest was
`ba1724d165fbd51f82dbe8c65458ee402beef6132bb855b5ab51ca945df64b9f`.
The normal notices and all three distribution holds remain unchanged.
No separate distribution notice file is produced.

### Executable and display checks

A clean offline release build from `2a95db4` on Debian 13 passed
99 ordinary workbench tests and 36 X11 frames. Two optional timing
and font probes were skipped. The original and modified builds used
identical application sources, glass records and examples.

| Check | Original | Private U49 |
| --- | --- | --- |
| Executable SHA-256 | `a3d8cbd73cced28b921ca214fb5f525d01fed287b52014fb80b809f2091d15b3` | `5d5c64af1229b923766ea2e6ac7b307cad2c09afa61a7eefef24bb72b38d42a6` |
| Defined Plasma symbol matches | 24 | 0 |
| Bound the advertised version 1 blur manager | Yes | No |
| Native Wayland, X11 and AccessKit markers | Present | Present |

A second clean build used application revision `077e777`. After the
selection and speech changes, 103 regular release tests and the X11
walkthrough with 38 captures passed. The new private executable had
SHA-256 `6b7090df7983f2c4d2aad9122d248b7085367561541e632d20d3e7550b61ab8e`.
The inventory hash and active package counts stayed the same. The
artifact check found Wayland, X11 and AccessKit and no blur markers.
The side-by-side Sway and registry tests below cover the earlier
matched pair only.

The checker looks for a matching Cargo executable and dependency files,
then examines the unstripped ELF and demangled symbols. It rejected a
stock executable, stripped copy, wrong architecture, missing accessibility
marker and separate forbidden byte and symbol controls. Tests also
rejected symlinks and named pipes in both supported release layouts.

For the registry trial, advertise wl_compositor 6, wl_subcompositor 1,
wl_shm 1, xdg_wm_base 5 and org_kde_kwin_blur_manager 1. Both clients
bound the four standard globals before their second sync. Only the
original bound the fifth. In separate headless Sway 1.10.1 runs,
disable XWayland, use the same executable basename and compare the
1280 × 820 window and accessibility tree through the following actions.

1. Open the singlet, click its first radius and copy 50. Check 39.263 µm.
2. Press Ctrl+Shift+B. Enter 8 mm and check 19.939 µm. Undo.
3. Press Ctrl+Shift+I. Compare the on-axis crown (20.856 µm), click
   Achromat (1.026 µm), then use Escape to return to the radius cell.

All seven PNG pairs were byte-identical across two trials and all 534
AT-SPI names, roles, descriptions and focus records matched in each
trial. Each application exited normally. The known AT-SPI cache warning
persisted and per-node queries succeeded. A real KWin desktop and
hardware rendering remain untested.

These checks guard against accidental changes and mixed outputs. They
assume trusted first-party inputs, scratch directories and build tools.
They cannot authenticate an arbitrary binary or establish legal clearance.
Keep this experiment private.

## Check a local release build

From `prototypes/workbench`, check the dependency path, symbols before
stripping and the protocol names in read-only data.

```sh
cargo tree --locked --offline --target x86_64-unknown-linux-gnu -e normal,build -i wayland-protocols-plasma
cargo build --release --locked --offline
binary=target/release/meridian-workbench
sha256sum "$binary"
nm -C "$binary" | grep 'wayland_protocols_plasma::blur::'
readelf --string-dump=.rodata "$binary" | grep -oE 'org_kde_kwin_blur(_manager)?' | sort | uniq -c
```

The reference build came from `b7103e1` on Rust 1.90.0, Linux x86-64.
The original lockfile digest was
`a9b901b81c77f239252496beffe9bd0b04157eba466f2532143d4946b8b62499`.
The later U30 patch changes a different dependency.

| Local executable | SHA-256 | Plasma symbols | Bound manager |
| --- | --- | ---: | --- |
| Baseline | `ba48e9dffb94f4b40fcdd0069fe7b4bb8d124648c923cb862c6d6cca6ab36883` | 24 | Yes |
| Dense plot trial | `ad546368a73983547479bd3593e09a7efd609e0a268d19766bfd1a188dfbd787` | 24 | Yes |
| Experimental winit change | `ea02bf4abf026776446c1369661b061503a22b1bdcc14ebe08b7560c29cf6a85` | 0 | No |

The two original executables contained both interface names and symbols
for the generated client, including create, unset, commit and release.
All three retained Wayland and AccessKit symbols. A private registry
fixture offered wl_compositor, wl_subcompositor, wl_shm, xdg_wm_base
and org_kde_kwin_blur_manager. Before the second display sync all three
applications bound the first four globals. Only the unmodified clients
bound the fifth. This checks registry negotiation without a full KWin
compositor.

In a separate private headless Sway session with XWayland disabled, both
the baseline and the experiment opened and focused a native xdg_shell
window and shut down normally. The experimental build activated the
accessibility bus. Sway did not advertise KWin blur.

## Source and feature evidence

- The only direct consumer of `wayland-protocols-plasma 0.3.12` is [winit 0.30.13](https://docs.rs/crate/winit/0.30.13/source/Cargo.toml). Its Wayland feature selects that dependency with the client feature. There is no separate switch for KDE blur in this version.
- In [Wayland state initialization](https://docs.rs/crate/winit/0.30.13/source/src/platform_impl/linux/wayland/state.rs) line 179, winit attempts to construct a [KWinBlurManager](https://docs.rs/crate/winit/0.30.13/source/src/platform_impl/linux/wayland/types/kwin_blur.rs) on startup. A missing global is tolerated. [WindowAttributes](https://docs.rs/crate/winit/0.30.13/source/src/window.rs) defaults blur to false at line 147. egui-winit starts from those defaults. No workbench, egui-winit or eframe blur request was found. [WindowState::set_blur](https://docs.rs/crate/winit/0.30.13/source/src/platform_impl/linux/wayland/window/state.rs) at lines 1080–1095 requires a true request and a manager to create and commit the effect.
- The MIT [bindings crate](https://docs.rs/crate/wayland-protocols-plasma/0.3.12/source/src/lib.rs) passes [blur.xml](https://docs.rs/crate/wayland-protocols-plasma/0.3.12/source/plasma-wayland-protocols/src/protocols/blur.xml) to [Wayland scanner macros](https://docs.rs/crate/wayland-protocols-plasma/0.3.12/source/src/protocol_macro.rs). The XML names two interfaces and five requests. Its copyright block credits Martin Gräßlin and Marco Martin, 2015, and says LGPL-2.1-or-later. The archived XML matches [KDE's upstream file](https://github.com/KDE/plasma-wayland-protocols/blob/3d8327f5c8727702c5b14730c32d70b30e2ae106/src/protocols/blur.xml) at inspection, Git blob `477bd72afb47e3afdbca8f15c4e737d0dabd0796`. wayland-scanner 0.31.11 parses the copyright field but a source search found no use of it by the emitting modules. This does not establish the license status of the generated code.

Each feature experiment used a separate copy, resolving offline and rechecking with `cargo tree --locked --offline --target x86_64-unknown-linux-gnu -e features -i winit`. Counts include normal and build packages and three local packages.

| Copy | Change | Packages | winit Wayland | AccessKit | Plasma |
| --- | --- | ---: | --- | --- | --- |
| stock | Original | 225 | Yes | Yes | Yes |
| native-off | Drop eframe/wayland | 225 | Yes | Yes | Yes |
| no-access | Also drop eframe/accesskit | 157 | No | No | No |
| no-plasma | Local winit change only | 224 | Yes | Yes | No |

[accesskit_winit defaults](https://docs.rs/crate/accesskit_winit/0.29.2/source/Cargo.toml) also request winit/wayland. Removing both features sacrifices functionality. Other Wayland crates remain via clipboard support even in the reduced graph.

## Server decoration

**Locked sources.** Both 0.3.12 archives record
[Smithay revision a3d7927](https://github.com/Smithay/wayland-rs/tree/a3d7927d87799b2955bf491b51c7c2a3a82da661).
Its [Plasma submodule](https://github.com/Smithay/wayland-rs/tree/a3d7927d87799b2955bf491b51c7c2a3a82da661/wayland-protocols-plasma)
points to KDE revision `3d8327f`. Two different XML files carry the same
credit for Martin Gräßlin, 2015, and the same LGPL-2.1-or-later identifier.
The misc copy adds three `enum="mode"` attributes. Both entries in the
workbench notices refer to that credit and the complete LGPL 2.1 text.

| Source in the reviewed archives | Git blob |
| --- | --- |
| [Misc server decoration](https://github.com/Smithay/wayland-rs/blob/a3d7927d87799b2955bf491b51c7c2a3a82da661/wayland-protocols-misc/protocols/server-decoration.xml) | `4ed6ab9880d1259b3badf8ebeb960a3b7923f211` |
| [Plasma server decoration](https://github.com/KDE/plasma-wayland-protocols/blob/3d8327f5c8727702c5b14730c32d70b30e2ae106/src/protocols/server-decoration.xml) | `b70bec122c8ccd05a5fc9755954944256ff89f3a` |
| [Plasma LGPL text](https://github.com/KDE/plasma-wayland-protocols/blob/3d8327f5c8727702c5b14730c32d70b30e2ae106/LICENSES/LGPL-2.1-or-later.txt) | `04bb156e77d5714dc2ee29bd0a37f16532ec741c` |

**Selected features.** On Linux x86-64, the locked workbench and grid each
enable `client` and `wayland-client` on both protocol crates. Neither
package is active on Apple Silicon macOS. The
[misc](https://github.com/Smithay/wayland-rs/blob/a3d7927d87799b2955bf491b51c7c2a3a82da661/wayland-protocols-misc/src/lib.rs#L104-L116)
and [Plasma](https://github.com/Smithay/wayland-rs/blob/a3d7927d87799b2955bf491b51c7c2a3a82da661/wayland-protocols-plasma/src/lib.rs#L194-L199)
crates both generate a decoration client. The clipboard path runs from
egui-winit 0.33.3 through smithay-clipboard 0.7.3 and smithay-client-toolkit
0.20.0 to misc. Removing the winit blur dependency alone leaves that path
active. Recheck the misc credit and retain its full license reference if
the source of the shared license text changes.

To check each lockfile, fetch the targets and run this in each prototype directory.

```sh
for target in x86_64-unknown-linux-gnu aarch64-apple-darwin
do
    tree=$(cargo tree --locked --offline --target "$target" -e normal,build \
        --prefix none --format '{p} [{f}]') || exit 1
    printf '%s\n' "$target" "$tree" | sed -n '1p; /^wayland-protocols-/p'
done
```

**Binary evidence.** The three unstripped workbench executables above had
zero matches for the following decoration symbols and strings. The two
stock binaries had 24 blur symbols each. This inspection covers those
files only. Recheck the final release binary and any source bundle. No
conclusion about generated-code licensing follows from absent symbols.

```sh
nm -C "$binary" | awk '/wayland_protocols_(misc|plasma)::server_decoration::|org_kde_kwin_server_decoration/ {n++} END {print n+0}'
readelf --string-dump=.rodata "$binary" | awk '/org_kde_kwin_server_decoration/ {n++} END {print n+0}'
```

## Mitigation choices

1. **Prefer upstream support for disabling the effect independently.** Ask about an optional feature or explicit licensing clarification for generated bindings. Verify the actual version and feature union before removing the release check. No outreach was made.
2. **A narrow, pinned change during release preparation is feasible.** Build from a verified copy of winit, remove the Plasma feature and dependency, drop the blur manager, client and associated state, and make the Wayland blur setter a no-op. Keep public APIs, Wayland, X11, AccessKit and existing app settings. The experiment uses a local Cargo override and a separate lockfile. Only the experimental workbench lock omits Plasma. The checked-in workbench still includes it. The unused upstream crate's own example lock still mentions it. No other dependency version changed.
3. **Vendoring the modified winit source** permits straightforward offline Cargo builds, source review and a stable path override. The 591 KiB upstream archive expands to about 3 MiB, including examples, PNG and SVG assets, browser code and test data needing source-distribution review. Record the origin, immutable unmodified archive hash, reviewed changes, resulting tree digest and maintainer update process.
4. **Applying the change in a deterministic build preparation script** reduces stored third-party material. Verify the original archive against the locked SHA-256 `a6755fa58a9f8350bd1e472d4c3fcc25f824ec358933bba33306d0b63df5978d`, unpack to an isolated directory, require exact patch matches and resulting content hashes, and fail on drift. Prepare before Cargo resolves dependencies, never edit the registry cache. Use a reviewed release manifest and lock pair, or generate verified identical copies, then build offline and locked. A separate release configuration increases test burden and could accidentally ship the original binary if the preparation step is skipped. Prefer running the same preparation in CI, tests, notice generation and packaging. Pin and revisit on every upstream update.

For either local approach, keep the project's MIT notice, **winit's Apache-2.0 license**, [§4 change markings and pertinent attribution](https://www.apache.org/licenses/LICENSE-2.0#redistribution), plus [W3C keyboard notices](https://docs.rs/crate/winit/0.30.13/source/src/keyboard.rs) at lines 3–70. A distributed patch can itself contain upstream material. Preserve other applicable MIT and third-party credits. No standalone NOTICE file was found in this winit archive. The existing collector rejects unreviewed path dependencies. Extend only for this individually verified source, preserve provenance and notices, and regenerate against the exact release graph. Re-evaluate the Mac graph if the override is shared.

**Earlier experiment.** The initial trial was local only. The isolated build used cached release dependencies and recompiled just winit, accesskit_winit, glutin-winit, egui-winit, eframe and the workbench via rustc at optimization level 2. This is a functional proof. U49 above records the separate clean Cargo build. Recheck the final
package, the actual source distribution and all notices before any release.

## If the current generated bindings are retained

Ask the release reviewer whether the generated protocol material is covered, including how [LGPL 2.1](https://www.gnu.org/licenses/old-licenses/lgpl-2.1.en.html) §§0 and 5 apply. The XML's license and the crate's MIT declaration are distinct evidence. Interface names, data layouts and generated code require a scope analysis. Do not assume the limited header provision settles it.

If covered under version 2.1, review §§1, 2 and 4 for source, changes, notices, warranty disclaimers and license copies. For §6, check prominent use notice, license text, any displayed copyright credits and terms permitting user modification for own use and reverse engineering to debug those changes. Review an applicable delivery route such as §6(a) complete corresponding source for covered components and changes, plus relinkable objects or source for the application and necessary data, scripts and utilities. §6(d) addresses equivalent access from the same download location. Other options have conditions including the three-year written offer in §6(c). §6(b) describes a suitable user-replaceable shared-library mechanism. These embedded functions have no such mechanism demonstrated. Test rebuilding with a modified component if using the source route. The existing notice file alone does not establish readiness. The separate Apple and dispatch questions remain unaffected.
