# U99 · Build a singlet in the installed Linux app

Start from one plane in air, then [build the reference singlet](build-singlet.md)
with the two-row paste. The installed workbench should let you compare
the spot before and after refocusing, undo that change and reopen your
saved lens. The app runs without a compiler or a network connection.

## What to look for

| Step | Expected result |
| --- | --- |
| New | The plane is afocal. The spot radius is 3,535.534 µm. |
| Insert a plane, paste both rows and apply | All 2,048 rays reach the detector. The RMS radius is 39.263 µm. |
| Undo, then Redo | The afocal result returns. Redo restores 39.263 µm. |
| Save As | `installed singlet.json` matches the example with the starter title and source, stop `s1` and surface IDs `s1`, `s2`. |
| Pin the baseline, lock the scale and choose Best RMS | The comparison retains 39.263 µm for the pin. The current RMS radius is 13.108 µm at a 48.625408 mm gap. |
| Undo, start a new project and open the saved file | The gap is 49.152542372881356 mm. The RMS radius is 39.263 µm. The previous pin is gone. |

## Build it with the keyboard

Start in the wide workbench window with a saved project. Use a new
filename in a writable directory.

1. Press **Ctrl+N**. Tab to **+ Insert** and press **Space**.
   Check that the second radius has focus. Press **Home** for the first radius.
2. Copy both rows below, including the tabs. Press **Ctrl+V**, check
   the preview and press **Enter**. Try **Ctrl+Z** and **Ctrl+Shift+Z**.
3. Press **Ctrl+Alt+S**, enter the full path to `installed singlet.json`
   and press **Enter**.
4. Tab to **Pin baseline** and press **Space**. Tab to **Lock scale**
   and press **Space** again. Press **Ctrl+Shift+F** for best focus.
5. Use **Shift+Tab** to reach the second surface’s **Gap** cell.
   **Ctrl+C** copies the gap in millimetres. Press **Ctrl+Z** and
   copy the gap again to check the original setting.
6. Press **Ctrl+N**, then **Ctrl+Alt+O**. Enter the same path, press
   **Enter** and tab to the second gap to check it again.

```text
50	5	1.5	10
-50	49.152542372881356	Air	10
```

## Repeat in a disposable Debian 13 container

Follow the [U60 host and Docker precautions](debian-pilot.md#u60--clean-debian-13-runtime)
and prepare two [private Linux builds](debian-pilot.md#u69--install-the-private-linux-builds-with-matching-notices).
From `prototypes/workbench` run

```sh
/usr/bin/python3 -B test_clean_debian.py -v
/usr/bin/python3 -B clean_debian.py --build-singlet \
    --previous-prepared "$PRIOR" --prepared "$CURRENT"
```

The flag adds the starter fixture and the AT-SPI tools to the test.
Omit it for the original file trial with earlier builds. The current
probe expects the wide window and the pinned revision label.

The new steps run after the upgrade save in the same non-root GIO
process. AT-SPI observes focus and labels. Each search for a control
allows at most 32 Tab or Shift+Tab presses. It checks the role and
name and rejects ambiguous focus. The test copies the selected gap,
checks the entire saved prescription and compares its bytes after
reopening. The container checks the saved files again after rollback
and removal. The readback after rollback uses the earlier focus file.
It verifies preservation of the newly constructed file by checksum.

## Evidence from 20 December 2026

The trial used the private application sources at `647ef9b` and
`945dade` with software OpenGL under Xvfb. The second executable
matched a separate rebuild byte for byte. The saved singlet had
SHA-256 `139cbd2d01cbdc52fae52eba8ed7be33313df5f7d8c6a8783c7e53b724e872bb`.
All three focus files and an unrelated document also survived removal.

The harness focuses the window and parks the pointer on a virtual
display. The construction from New through reopen uses only keyboard
input, including clipboard shortcuts. Physical desktop checks,
the macOS installation trial and U17 redistribution review remain open.
