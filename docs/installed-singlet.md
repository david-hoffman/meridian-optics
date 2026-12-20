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
| Lock scale, pin the baseline and choose Best RMS | The comparison retains 39.263 µm for the pin. The current RMS radius is 13.108 µm at a 48.625408 mm gap. |
| Undo, start a new project and open the saved file | The gap is 49.152542372881356 mm. The RMS radius is 39.263 µm. The previous pin is gone. |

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
process. The test reads accessible labels, copies the selected gap,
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

This uses keyboard and pointer input on a virtual display. Physical
desktop checks, an entirely keyboard-driven construction, the macOS
installation trial and U17 redistribution review remain open.
