# Workbench window check on macOS

Run from a macOS graphical session with WindowServer, OpenGL, Python 3 and the repository toolchain.

```sh
cd prototypes/workbench
cargo build --locked
rustfmt --edition 2024 --check macos/probe.rs
python3 macos/smoke.py
```

After a successful run, archive `prototypes/workbench/target/macos-smoke/` in CI. If `CARGO_TARGET_DIR` is set, look for `macos-smoke/` there instead. The application has a 45-second timeout. On an isolated Linux display the same harness can be checked with `python3 macos/smoke.py --linux-control`, which writes separate output to `target/linux-control/`.

The script compiles the actual workbench entry module as a temporary library with one additional child module. The other modules and built-in example come from the checkout. The child drives `Bench::update` in a native eframe window. It supplies focused egui input and shortcuts inside the process, leaves system focus alone, and reads back only the app's own framebuffer. The [grid helper](../../grid/macos/smoke.py) converts RGB data to PNG using Python's standard library.

| Capture | Expected workbench state |
| --- | --- |
| `initial.png` | The CPU worker traced 2,048 rays. The gap is 49.152542373 mm and the RMS radius is 39.262813488 µm. |
| `best-rms.png` | Command + Shift + F applies the 48.625407767 mm gap. Reprojecting cached exits yields 13.108175889 µm. Undo is available and the document has unsaved edits. |
| `undo.png` | Command + Z restores the original gap, RMS radius and saved state. Redo is available. |
| `dark.png` | Command + Option + D changes the panel colors. The same optical result remains current. |
| `narrow.png` | A native resize to 770 × 680 points shows the compact lens view. |

The probe waits for matching editor, worker and plot revisions. It checks the [128-ring reference](../../../docs/validation.md#error-budgets) within 10⁻⁸ mm in gap and 10⁻⁶ µm in RMS radius, allowing for rounding of the tabulated values. It checks for the masthead, panel colors and visible spot samples in the wide view. `probe.txt` records revisions, ray counts, optical results, window geometry and physical pixel sizes. Review all five images for readability.

The run tests the app's shortcut handling with synthetic egui input. Real Command-key translation, desktop focus, native dialogs, clipboard, IME and VoiceOver require separate checks on macOS.
