# U01 · macOS grid smoke check

Run in a macOS desktop session with WindowServer, OpenGL, Python 3 and the repository toolchain.

```sh
cd prototypes/grid
cargo build --locked
rustfmt --edition 2024 --check macos/probe.rs
python3 macos/smoke.py
```

The [grid workflow](../../../.github/workflows/grid.yml) runs shell steps from `prototypes/grid`. On its macOS runner, run the last two commands after the build. Archive `prototypes/grid/target/macos-smoke/` relative to the checkout root on success. Review the job log and artifacts for the same commit. A build alone gives no evidence of window creation. A missing GUI session, failed OpenGL setup, premature exit or 30-second application timeout fails the check. No privacy changes are needed.

## What the probe measures

`smoke.py` copies the locked manifest and grid sources into a temporary crate under `target/`. It adds a separate binary and builds offline using the dependencies cached by the regular build. That binary runs a real eframe window and calls the original `Grid::update`. The [input hook](https://docs.rs/eframe/0.33.3/eframe/trait.App.html#method.raw_input_hook) supplies scripted egui events inside this process. The probe checks and consumes `CopyText` commands before eframe handles them. It injects no system keystrokes and its scripted copy and paste never use the general pasteboard.

The app requests [framebuffer readback](https://docs.rs/egui/0.33.3/egui/enum.ViewportCommand.html#variant.Screenshot) of its own viewport. `probe.txt` logs the OS, architecture, copy results, reported window rectangles when available, logical content bounds, pixel scale and physical image dimensions. The probe checks framebuffer dimensions against content size times scale within two pixels. It checks for dark header pixels in every frame and a red validation border only in the invalid frame. Color checks allow three levels of rounding per 8-bit channel. Inspect the PNGs for text and selection visibility.

| Capture | Expected result |
| --- | --- |
| `initial.png` | The window requests 1000 × 680 points. The first radius copies as `50`. |
| `last-row.png` | End and Right reveal the row 200 gap. It copies as `12.5`, then as `4.125` after paste and Enter. |
| `invalid.png` | Home and Left return to the first radius. Pasting `8` and pressing Enter leaves the invalid draft and preserves `50`. |
| `narrow.png` | Escape restores `50`. The native window resizes to 640 × 480 points. Tab selects the first gap and it copies as `5`. |

## Limits

The same harness passed on Linux with Mesa and Xvfb at 1× and 2×. On an isolated Linux display, `python3 macos/smoke.py --linux-control` writes to `target/linux-control/`. Linux results cannot establish a macOS pass.

Even a successful macOS run covers only the runner's display, native resize, rendering and application event handling. Repeat the [desktop walkthrough](../README.md) on a physical Mac for Command shortcuts, the system pasteboard, pointer input, IME candidate selection and cancellation, VoiceOver speech and navigation, and moving the window between displays of different densities.
