# U01 · Native prescription grid experiment

**Decision pending.** This standalone Rust prototype tests whether egui can handle a prescription with 200 rows on Linux and macOS. The repeated four-row group is synthetic. Edits live in memory and are lost on exit. The grid checks individual values only. It cannot validate a lens, trace rays, open project files or save edits.

## Run it

Use the repository Rust toolchain, a system linker and an OpenGL-capable desktop. Linux builds support X11 and Wayland. On Debian and Ubuntu the X11 backend also needs the runtime package `libxkbcommon-x11-0` to read keyboard mappings. This directory has its own workspace and lockfile to keep windowing dependencies out of the headless build.

```sh
cd prototypes/grid
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked
```

Cargo needs access to the crates on first build. Subsequent builds can use `--offline`. The app itself needs no network service.

1. Press **Enter** on the first radius. Type `8` and press **Enter** again. The semi-diameter is 10 mm. The draft stays open with an error. Press **Esc** to restore `50`.
2. Press **End**, then **Right**. Confirm row 200 stays visible and its gap reads `12.5`. Paste `4.125` and press **Enter**. Copy the cell and confirm the new value. Use Ctrl on Linux or Command on macOS.
3. Press **Home** and resize to 640 × 480. The constant Sphere column hides to keep the row number and editable columns in view. Double-click a numeric cell to edit it. **Tab** commits and advances. **Shift+Tab** goes back. Enter an accented word in Note with your input method.
4. Use the arrows to move between cells. Only visible rows and a small buffer are built. Long values display as an ellipsis. Hover, copy or open the editor to see the full text. The percentage in the title bar is application zoom, independent of OS display scaling.

## Repeatable X11 check

From this directory, use Linux with Mesa software OpenGL, Xvfb, xauth, xdotool, xclip, setxkbmap, dbus-run-session, GNU timeout and ImageMagick's `import`. The optional accessibility assertion needs gdbus, the AT-SPI service and a Python interpreter with PyGObject and the Atspi 2.0 typelib.

```sh
cargo build --locked
./smoke-x11.sh
SCALE=2 AT_SPI_PYTHON=/usr/bin/python3 ./smoke-x11.sh
```

The script runs a private display, session bus and clipboard. It exercises the native executable, reads copied values back via X11 and captures the initial view, the last row, an invalid edit and the narrow view under `target/x11-1x/` or `target/x11-2x/`. Run from a UTF-8 locale with Cargo's default target directory.

## Repeatable Wayland check

On Linux install Sway, Mesa software OpenGL, wtype, wl-clipboard, grim, dbus-run-session and Python 3. Run in a UTF-8 locale as an unprivileged user. The optional AT-SPI check uses the same packages as on X11.

```sh
cargo build --locked
python3 smoke-wayland.py
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-wayland.py
```

The script starts a private headless Sway compositor, session bus, input devices and clipboard. It disables XWayland and checks that Sway reports the running grid's process ID as the focused `xdg_shell` client. A persistent virtual keyboard and [virtual pointer](https://wayland.app/protocols/wlr-virtual-pointer-unstable-v1) keep both input devices available while the grid subscribes to events. Clipboard checks replace the previous content with a sentinel before requesting a copy. Review the four screenshots and process logs under `target/wayland/` after each run.

## Evidence and remaining tests

On Debian 13 x86-64 with Rust 1.90.0 and eframe 0.33.3, formatting, strict Clippy, the four Rust checks and the X11 checks with AT-SPI passed. Both scales used 1000 × 680 and 640 × 480 logical windows.

| Check | Result |
| --- | --- |
| Navigation and layout | egui event tests located the selected cell after jumping to row 200 at 1×, 1.5× and 2×. Native 1× and 2× screenshots and clipboard checks confirmed the edit, rollback and pointer workflows. |
| Wayland | Sway 1.10.1 and wlroots 0.18.2 passed the row 200 edit and AT-SPI query at 1000 × 680, followed by invalid radius recovery. After switching the running display to 1280 × 960 at 2×, double-click editing changed row 2 to a 61 mm radius in the 640 × 480 logical window. The note `Étalon ± 2 µm` rendered and round-tripped through the native clipboard. |
| Text input | Synthetic IME preedit and commit events produced `Étalon ± 2 µm`. The X11 US international dead key produced `étalon`, confirmed by copying back. A full candidate-list input method remains untested. |
| Accessibility | AccessKit exposed selection, bounds, text input and repair text. The native Linux adapter gave table cells no Value interface, so the description includes the value. AT-SPI reported focus on “Surface 200, Gap (mm)” and the new value `4.125`. The client warned about a missing GetItems cache while direct queries succeeded. Screen reader speech and table navigation remain unverified. |
| Idle | In one Xvfb debug run after a one-second warmup, process user plus system time stayed at 70 ticks over six seconds sampled every two seconds at 100 ticks/s. This only checks for obvious continuous repainting on the static grid. |

Before adoption repeat the walkthrough on macOS and physical Linux desktops. The Wayland check uses software rendering and a single virtual output. Check native IME candidate selection and cancellation, mixed-density monitor moves, missing glyphs, dark mode, Orca and VoiceOver. Measure interaction with live plots and a worker under load and test native file dialogs as described in [the workbench plan](../../docs/workbench.md). This proof covers single-cell editing. The design editor still needs unit conversion, transactions, multi-cell paste, undo and redo.

## Dependencies and redistribution

The code is MIT. No third-party assets are copied into the repository. eframe, egui and AccessKit offer MIT or Apache-2.0 terms. The locked target metadata reviewed for x86-64 Linux and Apple silicon macOS contains permissive terms including MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0 and CC0. For a repeatable inventory run each command in this directory.

```sh
cargo metadata --locked --format-version 1 --filter-platform x86_64-unknown-linux-gnu
cargo metadata --locked --format-version 1 --filter-platform aarch64-apple-darwin
```

The Linux graph also selects both Wayland protocol crates examined in
the [server decoration audit](../../docs/kde-blur.md#server-decoration).
Their XML includes LGPL-2.1-or-later credits. The binary inspection and
notice collector cover the workbench. Review any grid binary separately.

The [default font crate](https://docs.rs/crate/epaint_default_fonts/0.33.3/source/fonts/) embeds Hack, Ubuntu Light, Noto Emoji and the emoji icon font. Keep those fonts unmodified and include the original copyright and license notices, including Bitstream Vera, Ubuntu Font Licence, SIL OFL and MIT, with any redistributed binary. Bundle required dependency licenses and NOTICE material with packaged builds. This experiment distributes source only. Release packaging still needs a final review against the actual bundled files.

See the [macOS frame checks](macos/README.md) for the automated window test and its input limitations.
