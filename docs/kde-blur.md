# U17 · Linux workbench and KDE blur

The workbench does not request a blur effect. Two tested Linux binaries
nevertheless contained generated KDE blur code and bound the version 1
manager when the compositor advertised it. A separate experiment removed
this integration while retaining native Wayland and the accessibility
adapter. The [binary release review](workbench-licenses.md) remains open.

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

**Evidence limits.** The experiment is local only. The isolated build used cached release dependencies and recompiled just winit, accesskit_winit, glutin-winit, egui-winit, eframe and the workbench via rustc at optimization level 2. This is a functional proof. A clean, locked Cargo build of the selected release configuration, complete app tests and target-specific notice audit are still needed. Check the pre-strip binary and final package in CI for forbidden dependencies, symbols and interface strings, alongside positive native Wayland and accessibility checks. Stripping alone can hide symbols.

## If the current generated bindings are retained

Ask the release reviewer whether the generated protocol material is covered, including how [LGPL 2.1](https://www.gnu.org/licenses/old-licenses/lgpl-2.1.en.html) §§0 and 5 apply. The XML's license and the crate's MIT declaration are distinct evidence. Interface names, data layouts and generated code require a scope analysis. Do not assume the limited header provision settles it.

If covered under version 2.1, review §§1, 2 and 4 for source, changes, notices, warranty disclaimers and license copies. For §6, check prominent use notice, license text, any displayed copyright credits and terms permitting user modification for own use and reverse engineering to debug those changes. Review an applicable delivery route such as §6(a) complete corresponding source for covered components and changes, plus relinkable objects or source for the application and necessary data, scripts and utilities. §6(d) addresses equivalent access from the same download location. Other options have conditions including the three-year written offer in §6(c). §6(b) describes a suitable user-replaceable shared-library mechanism. These embedded functions have no such mechanism demonstrated. Test rebuilding with a modified component if using the source route. The existing notice file alone does not establish readiness. The separate Apple and dispatch questions remain unaffected.
