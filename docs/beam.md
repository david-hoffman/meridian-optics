# U39 · Change the incident beam

Open the singlet example and leave the detector at the original
49.152542372881356 mm gap. Select **Beam** in the toolbar or press
Command/Control + Shift + B. The value in the field uses the project
length unit and keeps the full stored precision. The toolbar shows a
rounded value. Enter a positive length such as `0.008 m`, `8 mm` or
`8000 µm`. Press Enter or click **Apply diameter**. Escape cancels.

An applied change retraces the launch disk and creates one undo step.
Equivalent lengths leave the revision unchanged. The stop, surface
apertures, indices and detector stay fixed. The geometric image can
therefore change substantially without moving a surface.

| Diameter | Rays reaching the detector | RMS radius about centroid |
| --- | ---: | ---: |
| 10 mm | 2,048 | 39.263 µm |
| 8 mm | 2,048 | 19.939 µm |
| 25 mm | 1,312 | 338.045 µm |

![Overfilled beam. The two clear semi-diameters remain 10 mm and the detector reports 736 rejected rays.](screenshots/beam-overfill.png)

## Why 1,312 rays survive

At 25 mm the beam radius is 12.5 mm. The front clear radius of 10 mm
passes a continuous area fraction of (10 / 12.5)² = 0.64. The example
samples 128 equal-area rings at radial heights
`(diameter / 2) × √((i + 0.5) / 128)`, starting at i = 0. Exactly 82
rings pass, each with 16 azimuths. In this lens all of those rays reach
the detector. The displayed sample fraction is 64.06%. Changing the ring
count changes the approximation at the aperture edge. The spokes visible
in the plot reflect the chosen azimuths.

Independent [meridional traces](../tools/test_reference.py) at the
ring midpoints gave the rounded radii in the table. The desktop check
compares all three readouts at their displayed precision. See the
[reference tests](validation.md) for tighter numerical checks. These
results are geometric and exclude diffraction.

## Invalid input and recovery

An unfinished field leaves the previous result visible. The field
accepts one length with up to 4 KiB of text. A rectangular paste or
oversized value produces an error. Finish or cancel the edit before
saving. Only on-axis constant-index projects in version 1.0 support this
editor. Extremely small or large finite lengths can exceed the range
of the analysis even when the project is valid. A failed solve keeps
the previous plots labelled. Edit the diameter again or undo.

After an interruption, **Open a copy** restores the last
[completed checkpoint](recovery.md). Correct or cancel the pending
diameter and use **Save as**. The Linux test interrupted a private
child process with the text `−6.8e+ µm` after committing 25 mm. It
verified the exact selection, original file contents, identity,
modification time and the unchanged checkpoint.

![Restored pending beam diameter with a validation message and a disabled Apply button](screenshots/beam-restored.png)

## Reproduce the desktop checks

After [building the workbench](../prototypes/workbench/README.md),
run these commands from `prototypes/workbench` with the X11 test dependencies.

```sh
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --beam-only
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --beam-only --ime
```

The optional second run uses Fcitx 5 Pinyin with Classic UI, keyboard-us,
XIM, D-Bus, gdbus and xprop. It assumes a fresh dictionary offering 光学
first for `guangxue`. Escape dismisses the first candidate list without
changing the diameter. Committing 光学 leaves both characters available
for correction. AT-SPI checked focus and error descriptions despite
the known cache warning. A pointer click verified the disabled button.
These tests do not cover audible speech or macOS candidate lists.
