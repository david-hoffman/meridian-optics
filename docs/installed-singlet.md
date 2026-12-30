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

## U05 · Repeat from a locked Linux source build

Use the [X11 smoke prerequisites](../prototypes/workbench/README.md)
and Debian's `/usr/bin/python3` with the AT-SPI bindings. From
`prototypes/workbench` with the locked dependencies cached, run

```sh
cargo build --locked --offline --release
AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --desktop-only \
    --binary target/release/meridian-workbench
```

The driver opens a private Xvfb display and checks the running process
against that executable. Starting from New, the keyboard steps above
include Undo and Redo. Inspect `keyboard-pinned.png` in the printed
evidence directory. After reopening the original, the driver refocuses,
saves a second file named `Best focus · étude.json`, starts another New
and reopens both by keyboard. Compare both complete files and spot sizes.

The next part uses pointer and keyboard input. It exports an explicit
1.1 copy, replays the study and checks recomputation with a 48 mm gap.
The [Save destination check](#u03--which-file-does-save-replace) exercises
both refusals and then replaces only a separate editable 1.0 project.
The original and focused keyboard copies must retain their identities,
modification times and bytes throughout. This mode does not install any
package or operate a physical display.

### Linux source run on 23 December 2026

Debian 13 amd64, Rust 1.90.0 and software OpenGL at 1× passed the
walkthrough with the locked workbench sources from `5f18921`. The
application reported 2,048 of 2,048 hits on reopening each file at
revision 1. The original gave 39.263 µm. The focused copy gave
13.108 µm. The two spot radii were visible together at ±80 µm.

![Keyboard comparison showing the pinned 39.263 µm spot in gold and the focused 13.108 µm spot in teal](screenshots/linux-m2-keyboard.png)

| Local evidence | SHA-256 |
| --- | --- |
| Locked release executable | `3df5e045c09f7a21087ce64ce633558a6153bb742e6a26b9be6c00c0e18694de` |
| Original singlet | `139cbd2d01cbdc52fae52eba8ed7be33313df5f7d8c6a8783c7e53b724e872bb` |
| Focused copy | `3cb1815bbeb7ebd974f4b70b3945af352c58da4eab2f6bc0231045de5c714ac5` |

The study re-export matched byte for byte. The changed gap and the
separate saved edit each gave 45.825 µm. After both refusals Save
replaced only the editable lens and retained an exact backup. The read-only
study still gave 39.263 µm. The known AT-SPI cache warnings recurred.
These Xvfb inputs leave physical use open.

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

## I04 · Reopen a study after installation

On Debian 13 x86-64 a private dpkg root upgraded a stock release build
from `66622b7` to `786e5a9`. The installed executable matched the
candidate SHA-256 `39b7f1a92961d5d76a0717672bdbe293370a84794ac1c19efb54dec6988c1c01`
before and after each trial. During the upgrade phase of
[`pilot-deb.py`](../prototypes/workbench/pilot-deb.py), a local test
driver ran the following checks against the installed path before
allowing rollback. Use an isolated profile, a trusted local package
and the [workbench prerequisites](../prototypes/workbench/README.md).

```sh
export AT_SPI_PYTHON=/usr/bin/python3
for mode in study lens-study glass
do
    python3 -B smoke-x11.py --binary "$installed" --"$mode"-only || exit 1
done
```

Here `installed` points to `usr/bin/meridian-workbench-pilot` in the
private root. The GIO launcher also opened the app for a keyboard
focus edit at each installation step.

| Field and wavelengths | Crown RMS radius, µm | Achromat RMS radius, µm |
| --- | ---: | ---: |
| On axis, F d C | 20.856 | 1.026 |
| 6°, F d C | 61.419 | 58.092 |
| 6°, F only | 89.363 | 56.981 |
| 6°, F only after moving and reopening the pair | 89.363 | 56.981 |

The study restored both embedded prescriptions and the selected
field and line. The unsaved lens retained its edit. Lens study and
glass trial exports also reopened. Three keyboard-saved designs and
an unrelated file survived rollback and removal. This trial used
Xvfb and host libraries. It predates the single-line spot label fix.
Clean-desktop qualification, macOS and redistribution review remain open.

## I19 · Reopen the same study after rollback

Can the earlier app reproduce a result saved by the upgraded one?
Use two trusted builds that both support **Study this lens** and the
same study format, catalog and reporting conventions. Follow the
[U60 precautions](debian-pilot.md#u60--clean-debian-13-runtime).
From `prototypes/workbench` run

```sh
/usr/bin/python3 -B test_clean_debian.py -v
/usr/bin/python3 -B test_installed_study.py -v
/usr/bin/python3 -B clean_debian.py --study-rollback \
    --previous-prepared "$PRIOR" --prepared "$CURRENT"
```

`--study-rollback` includes the singlet build above, the I19 study
replay and the [U03 Save check](#u03--which-file-does-save-replace)
after upgrade and rollback. For stock builds
with the same audited dependencies and assets use `--previous` and
`--binary` as in U60. The two Python test suites use temporary fixtures
and run without Docker. The last command installs the two packages
inside a temporary container with networking disabled.

1. After reopening the constructed lens, press **Ctrl+Alt+I** to study
   it and **Ctrl+Shift+E** to export to a new folder named `Portable`.
   The editable lens stays at version 1.0. The study embeds a version
   1.1 copy with one on-axis field and the 587.5618 nm d line.
2. In the study view, use **Ctrl+Alt+O** to open `Portable/study.json`.
   Check for **Recomputed from embedded prescriptions**, 2,048 hits and
   **39.263 µm**. Export again to a different folder. Compare the
   manifest, metrics table, prescription, summary and ray table byte for byte.
3. Place a copy of just `study.json` outside the export. In that copy
   change `inputs.current.surfaces[1].gap` to `48` mm. Open it and export
   again. The same count should give **45.825 µm**. Press **Escape**
   and check the previous saved editor and its original gap.
4. After rollback, start from the focused lens, press **Ctrl+Shift+I**
   and repeat steps 2 and 3 with the original study. Escape should now
   restore **13.108 µm**. Check the original five files and the version
   1.0 lens again after removal.

### Independent replay

The [Python reference](../prototypes/workbench/verify_installed_study.py)
uses 80-digit decimal arithmetic for the meridional trace. In millimetres,
intersect the near hemisphere of the +50 mm front sphere at vertex 0,
then the far hemisphere of the −50 mm rear sphere at vertex 5. At each
interface conserve the tangential component of index times direction
and choose the forward transmitted root. Indices are 1, 1.5 and 1.
Project to `z = 5 + gap`. At ring `k` the launch height is
`5 sqrt((2k+1)/256)` mm. Rotate the result through 16 equally spaced
azimuths per ring, starting on +x. Check the chief and 21 signed
y-fan samples separately. Both have zero statistical weight.

Check all 2,070 ray identities, statuses and weights. Allow 10⁻¹² m
absolute error per target and detector coordinate, including fan
offsets. Recompute RMS around the centroid of the 2,048 exported area
hits and compare to the reference ring reduction within 10⁻¹⁵ m.
Check reported radii against the measured RMS within 10⁻¹⁰ relative
error and detector positions within 10⁻¹⁵ m. The d-line tolerance
is 10⁻²⁰ m. These bounds apply to this fixture.

| Gap, mm | Reference RMS, µm | Maximum coordinate difference, m |
| ---: | ---: | ---: |
| 49.152542372881356 | 39.262813488361 | 3.641 × 10⁻¹⁸ |
| 48 | 45.824611764671 | 3.475 × 10⁻¹⁸ |

On 20 December 2026, both private release builds (`59e11a5` and
`bcf29dc`) gave these results on Debian 13 amd64 with Xvfb and software
OpenGL. The five original files survived rollback and removal. The
manifest SHA-256 was `8d2f1a9a99222170e48cb2cb99a55acbe1c492930a002db9e4734c502ac4a757`.
This exercises one on-axis input in two builds of the same format.
The [M2 source alpha](../ROADMAP.md#desktop-alpha-acceptance) subsequently
passed on physical macOS and automated Linux. Physical Linux testing
is a [deferred hardware check](https://github.com/david-hoffman/meridian-optics/issues/414).
This trial leaves multi-field comparisons on clean installations,
schema migration and redistribution review outside its scope.

## U03 · Which file does Save replace?

An editable 1.0 lens and a read-only 1.1 study can describe the
same singlet. After the editor refuses to open the study, **Save**
must still update the lens. **Save As** refuses to overwrite any
existing file, including the study. The [project version rules](project-versions.md)
also guard against a different schema being written to an open file.

The [study rollback trial](#i19--reopen-the-same-study-after-rollback)
now continues in the installed editor after each return from the study.
To follow it manually, use only the disposable working copies.

1. Save a new 1.0 copy. From the editor try to open the exported
   `Portable/current/prescription.json`. The message directs you to
   the multi-field viewer. Check the 1.0 filename and **Saved**.
2. Change the detector gap to 48 mm. Expect **45.825 µm**. Attempt
   **Save As** to the existing 1.1 prescription. Check for the error,
   the original editor filename and **Unsaved**.
3. Choose **Save**. Reopen the 1.0 copy. It should show the same
   48 mm and 45.825 µm, with all 2,048 rays. Open the 1.1 prescription
   in the study workspace. Check **Read-only** and **39.263 µm** at
   its original gap. Escape returns to the edited 45.825 µm result.

The automated trial records file identity, modification time and bytes
before trying either operation. The ordinary Save must atomically
replace the 1.0 file, preserve its entire original contents in one
backup and change only the gap in the model. The study must retain its
identity and contents. Both saved copies and their original backups
must survive package removal. The [storage test](../crates/meridian-project/src/storage.rs)
`cross_version_saves_require_a_separate_destination` separately submits
a different schema for both Save and named recovery in each direction.
Both formats open directly. This exercise checks preservation without
performing a format conversion.

On 21 December 2026 the offline Debian 13 trial used private stock
builds `5c986f0` and `f50f6a5` with Xvfb and software OpenGL. Both
directions reproduced the I19 errors above. The saved lens and backup
hashes matched after removal. The lenses have different starting
surface IDs because one was built in the editor and one came from the
focus example.

| File | SHA-256 |
| --- | --- |
| Upgrade, edited | `7b901873d8b3f54de89766263941e27299b2224e82276cfbc128361e2f3edd11` |
| Upgrade, original and backup | `139cbd2d01cbdc52fae52eba8ed7be33313df5f7d8c6a8783c7e53b724e872bb` |
| Rollback, edited | `f7c3d45b5f0d57a4e9faaf9db336f109154504fe0e2c6a915c3c526229cc88fb` |
| Rollback, original and backup | `3e717c5c628ecff5b44ed62ea4e09bc9b34af62a466da97b7e684844e8854a9c` |
| Preserved study prescription | `cb27e6b05c10b78e159e477be7a194e2bb7cac0b40732aeaffd407bafb4e7097` |
