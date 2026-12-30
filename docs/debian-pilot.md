# U32 · Local Debian installation pilot

**Binary distribution stays blocked by [U17](workbench-licenses.md).** The
[pilot](../prototypes/workbench/pilot-deb.py) tests a trusted, locally built
workbench under a disposable package root. It has no export or publication
mode. The desktop launcher, package database and application files stay
inside the test directory. Each launch uses its own temporary display,
clipboard and session bus. The pilot gives the workbench a fresh home
directory and removes the temporary profile when the run ends.

## Repeat on Debian amd64

Run as an ordinary user. The test needs Python 3.11 or newer with
`python3-gi`, `gir1.2-glib-2.0`, dpkg and dpkg-dev, desktop-file-utils,
Xvfb, xauth, xdotool, xclip, dbus-daemon and the workbench's desktop
libraries, including libxkbcommon-x11-0 and software OpenGL. Allow about
200 MiB of temporary storage in a filesystem that permits executing files.
The install root follows `TMPDIR`. The X11 session uses a separate short
private directory under `/tmp` so that spaces in the install path cannot
break X authority or socket names.

From the repository root, prepare the matching workbench and the two
target caches needed by the notice audit. If the build and cache already
exist, only the last line is needed inside `prototypes/workbench`.

```sh
cd prototypes/workbench
cargo fetch --locked --target x86_64-unknown-linux-gnu --target aarch64-apple-darwin
cargo build --release --locked --offline
/usr/bin/python3 pilot-deb.py
```

The default tests two package versions around the same release executable.
To check different builds, supply both trusted binaries from the **same
audited dependency graph and embedded assets**. The audit verifies the
checkout. It cannot recover an executable's provenance from its ELF header.

```sh
/usr/bin/python3 pilot-deb.py --previous "$EARLIER_BUILD" --binary "$CURRENT_BUILD"
```

## What is checked

1. Regenerate notices offline, compare the pinned SHA-256 and display the
   pending release questions. Each package contains four files. They are
   the workbench, a validated desktop entry, Meridian's MIT license and
   `/usr/share/meridian-workbench-pilot/THIRD-PARTY-NOTICES.txt`. This
   location keeps the notices available when minimal systems filter most
   files under `/usr/share/doc`. No icon, installer scripts, bundled shared
   libraries or services are added.
2. Build each temporary archive twice with `dpkg-deb` and a fixed timestamp.
   Require equal bytes on the same host and account. The unprivileged
   archive deliberately records the caller's UID and GID. Expect dpkg's
   unusual-owner warning. A distribution build would need its own reviewed
   ownership and permissions.
3. Use `dpkg --root` with a private database, log and triggers disabled.
   The database records the selected host libraries' installed versions.
   Check the package status, file inventory and hashes after fresh install,
   upgrade and downgrade. Both the installation root and project paths
   contain spaces.
4. Discover the desktop entry through GIO on a private Xvfb display and
   D-Bus session. Confirm the process image and unprivileged user. On
   fresh install press Ctrl+Shift+F to focus the singlet, then Ctrl+Alt+S
   to save it. Reopen the previous version's file with Ctrl+Alt+O and
   save a new copy on upgrade and again on rollback. Require every field
   other than the detector gap to match the [singlet](../examples/singlet.json).
   Check the gap against 48.625408 mm within 0.000001 mm and require each
   reopened model to match the previous save. The harness terminates its
   own child after each save. A 60-second launch timeout or interruption
   ends the private process group before cleanup.
5. Purge with dpkg. Confirm that the application files, registered package
   and launcher are gone, all three user documents retain their exact
   bytes and an unrelated file remains. Remove the temporary test directory.

## R03 · Interrupt upgrade and rollback

After the fresh install the private root pilot stops the installer
process after `dpkg --unpack` returns and before configuration. The
supervisor requires the expected unpacked status, version and file
hashes, rechecks the archive and completes `dpkg --configure`.
It checks the earlier user files before relaunch, reopens the lens and
performs the same interruption on rollback. This boundary leaves a
consistent package database. It does not test power failure during a
database write. The separate [clean runtime](#u60--clean-debian-13-runtime)
uses normal offline installation and removal.

## Evidence from 15 December 2026

Debian 13 amd64, dpkg 1.22.22, Python 3.13.5, GIO 2.84.4, UID/GID
1000:1000 and software OpenGL. The earlier build included the U30 tree
read fix. The second also included the U26 and U29 changes. Fresh
installation, upgrade and rollback each yielded **48.62540776710226 mm**
for the saved detector gap. Purge removed the launcher and preserved the
projects and unrelated file.

| Local version | Workbench SHA-256 | Repeated archive SHA-256 |
| --- | --- | --- |
| 0~pilot1 | `3748a49d8635fb070f2bf1151f71a84fca6f4a795d4619e8ee122f66f5c9cf7a` | `abf7089e17e0985e1d1184298fcc3fa96bd84db50717223399371bac3cfe4d8a` |
| 0~pilot2 | `2a6eeb67815f2a117e77e6210d3f4693b46c80284a16f35b65f2862e38726dd9` | `f429dea164f446eb642650505aa38ea60c648f27201dc96448c36d5c69c1f76c` |

Those pilot archives used the earlier notice digest
`7cdd39f66dbdee251f1df7ebac9d6ad8c19f430e8ac993ac992b75e9844c683b`.
The [current notices](workbench-licenses.md#generate-and-check) include
additional Wayland source references, so new archive hashes will differ.
`dpkg-shlibdeps` reported libc6 ≥ 2.39 and libgcc-s1 ≥ 4.2, with a
loader diversion warning on this merged-/usr system. Runtime-loaded
libraries are listed separately in the script. The program uses the
existing host libraries through this staged prefix. Dependency installation
on a clean machine, a physical desktop menu, native file choosers, graceful
shutdown, Wayland and macOS packaging remain outside this test.

A repeat in an outer temporary directory containing spaces and µ
reproduced both archive hashes. Interruption and timeout trials left
no X11 session processes or user profiles. A deliberately altered beam
diameter failed the whole-document check even with the correct detector
gap. Ubuntu CI uses its existing debug executable as both versions for
an additional installation and launcher check. The different-build
comparison above uses release binaries.

The [Ubuntu 24.04 runner](https://github.com/david-hoffman/meridian-optics/actions/runs/49732961774/job/153203197741)
at `a6242d2` also passed all three launches, saves and the purge check
with its debug build. Each save retained 48.62540776710226 mm.

## U60 · Clean Debian 13 runtime

The private prefix above can see libraries already installed by the
developer. On a clean Debian 13 slim image, installing the original
package without recommended dependencies left two gaps. Glutin loads
`libwayland-egl.so.1` for Wayland, and the file dialog can load
`libdbus-1.so.3`. Both evade a check of directly linked libraries.
The pilot now depends on `libwayland-egl1` and `libdbus-1-3`. It checks
the runtime library cache **before** adding Xvfb or D-Bus tools.

### Repeat the trial

Use an ordinary Debian amd64 account with access to a trusted, local
Docker daemon on `/var/run/docker.sock`. Docker access is privileged.
Use only trusted builds from the same dependency and asset inventory.
Prepare the host packaging tools and notices cache as above. The two
executable digests must differ. For example, keep a copy of the debug
build from `55f4eb7` and use the one from `4ba8088` as the candidate.
From `prototypes/workbench`, run the portable controls and then the
[opt-in trial](../prototypes/workbench/clean_debian.py).

Allow space for both the host archives and the temporary container
filesystem. During an integration replay with cached dependencies,
less than 1 GiB free led to an unpacking failure. The same two debug
builds passed with 3.3 GiB free. A cold cache may need more space.

```sh
python3 -B test_clean_debian.py -v
python3 -B clean_debian.py --previous "$EARLIER_BUILD" --binary "$CURRENT_BUILD"
```

1. The host creates each disposable archive twice with root ownership
   recorded in the package. Only the container installs it. The ordinary
   prefix test continues to record the caller's identity.
2. Docker prepares a public dependency cache from a digest-pinned
   `debian:13-slim` image and Debian's signed package indexes. The
   empty-context build receives only the Dockerfile and standard
   `HTTP_PROXY`, `HTTPS_PROXY` and `NO_PROXY` settings if present. It
   can reuse the local build cache. Repository versions can change.
3. A separate container with networking disabled, no host mounts and
   no new privileges receives two packages, their expected metadata,
   the test scripts and the public singlet over standard input. Verify
   there is no Rust toolchain, C compiler, Python or Xvfb before the
   first install. Check the desktop libraries, add the test tools from
   the local cache, then check file owners, modes, hashes and versions.
4. A disposable non-root user opens the launcher under Xvfb and follows
   the same keyboard sequence as U32. Check earlier file contents at
   every stage. Verify removal of the package, launcher and application
   files. Docker removes the test container. The public build cache can
   remain on the host.

For the [installed editor trial](installed-singlet.md) add
`--build-singlet`. For the [study rollback trial](installed-singlet.md#i19--reopen-the-same-study-after-rollback)
use `--study-rollback` alone. Both add the public blank prescription
and AT-SPI tools. The second also sends the independent Python
reference and reads the study with both installed versions.

### U146 · Focus and reopen on native Wayland

The dashed RMS circle shrinks only slightly after focusing this lens.
Its RMS radius in micrometres drops by two thirds. **Read the scale bar** when
comparing these two installed views. The workbench fits each spot to
the available space.

[Before focus](screenshots/installed-wayland-start.png) ·
[After Ctrl + Shift + F](screenshots/installed-wayland-focus.png) ·
[Reopened by the upgraded app](screenshots/installed-wayland-upgrade.png)

| Detector | Gap (mm) | RMS radius (µm) | Range in y (µm) | Bar | Measured radius (px) |
| --- | ---: | ---: | ---: | --- | ---: |
| Initial | 49.152542 | 39.263 | ±80 | 50 µm in 79 px | 62.050 |
| Focused or reopened | 48.625408 | 13.108 | ±30 | 20 µm in 84 px | 55.274 |

To repeat on Debian 13 amd64, use the [clean pilot prerequisites](#repeat-the-trial)
and two different trusted builds. In `prototypes/workbench` run

```sh
python3 -B test_clean_debian.py -v
python3 -B clean_debian.py --wayland-rollback \
  --previous "$EARLIER_BUILD" --binary "$CURRENT_BUILD"
```

The [driver](../prototypes/workbench/installed_wayland.py) uses a
separate non-root session inside the offline container at each stage.
After checking the installed libraries, the pilot adds Sway, wtype, grim, wl-clipboard,
D-Bus and accessibility tools from the local cache. It rejects Xvfb,
Xorg and XWayland. Sway uses a headless Pixman output at 1280 × 820
with XWayland disabled. The app receives no X display.

1. Launch the registered desktop entry through GIO. Match the focused
   native `xdg_shell` window to the installed executable, user and child
   process. Verify 2,048 rays and the starting and predicted RMS radii.
2. Use **Ctrl + Shift + F** on the first installation. Use **Ctrl + Alt + S**
   to save. On upgrade and rollback use **Ctrl + Alt + O** to open
   the preceding save. Check the focused image before saving under a
   new name. Verify the entire prescription against the public singlet
   with only the detector gap changed, to 10⁻⁹ mm. Require identical
   bytes after reopening.
3. [Check row 200](#u147--reopen-the-200-row-project) in the same window.
4. [Build and reorder a singlet](#u148--build-and-reorder-a-lens-at-2)
   on upgrade. Reopen the result after rollback.
5. Request closure through Sway on that window. Require a normal
   zero exit before cleanup. After purge, verify the package and
   launcher are gone and all projects and the unrelated file survive.

At 1×, the initial and focused plots span 126.5 px from the centroid to
either vertical limit. Check the measured bar length to one pixel.
For an RMS radius *r* and bar length *b* in µm, the expected radius is
*r* × (bar span in px) / *b*. Locate the white dashes independently
of the teal samples and central marker. Each quadrant needs at least
30 pixels and a median radius within 1.5 px of the prediction. These
tolerances cover rasterization and ruler endpoint rounding. The
[optical reference](optics.md) and file checks provide the underlying
numerical comparison. The frame check is specific to this size,
light theme and example. Controls reject a stale circle, stale bar,
missing quadrant, blank frame, wrong client and abnormal exit.

The Debian 13 run used Sway 1.10.1 and the [two stock release
builds](#repeat-with-the-i36-release-build). The three files shared
SHA-256 `3e717c5c628ecff5b44ed62ea4e09bc9b34af62a466da97b7e684844e8854a9c`.
The linked frames come from a separate replay with PNG capture enabled
for this public example. The standard check keeps pixels in memory.
Physical display, portal approvals, listening and U17 review remain open.

### U147 · Reopen the 200-row project

Use the [same command](#u146--focus-and-reopen-on-native-wayland)
with a candidate that includes U147. The earlier build may predate
the viewport fix. The payload adds the public [fixture generator](../tools/long_prescription.py).
The test uses wl-clipboard only inside the disposable Wayland session.

After the singlet check, open the original 200-row project on the
first install and the preceding stage’s saved copy on each subsequent
install. Focus the first radius through AT-SPI. Press **End** and
**Right**. Require the focused row, the complete gap, 128 detector hits
and the [independent RMS](long-prescription.md#reproduce-the-optical-check).
Put a sentinel on the clipboard before **Ctrl + C**. Compare all bytes
of the resulting number.

On the first install paste **48.93712567890123 mm**, then Undo and
Redo. On upgrade paste the original **49.152542372881356 mm** and
repeat the history check. Undo once more to restore the imported
value. Check the displayed RMS after each change, 2.463 µm at the
original gap and 3.769 µm at the edited gap. Save under a new name
at each stage. Require the same [42,266 canonical bytes](long-prescription.md#u100--check-a-saved-copy-without-a-toolchain)
and preserve the original, all six saves and the unrelated file through purge.

On the upgraded build, inspect the [scrolled grid](screenshots/wayland-long-upgrade.png).
At this scale the last three lines of the heading are y = 206…208.
Require the red channel to stay in 220…245 across x = 29…453, away
from the rounded corners. Require at least 100 dark pixels (red below
180) in each of the caption and first complete row bands. In the
original failing frame, 50, 60 and 73 dark pixels from row 194
entered those last three lines. The [X11 test](long-prescription.md#u147--where-the-rows-start-and-stop)
also checks the corresponding drop and saved order.

### U148 · Build and reorder a lens at 2×

Run the [Wayland command](#u146--focus-and-reopen-on-native-wayland)
above. The candidate must support mixed units and keyboard reordering.
The earlier build must read the resulting 1.0 project. On upgrade
the same installed app moves from 1× to 2× after saving row 200.
Sway reports 1280 × 820 logical pixels. The captured frame must be
2560 × 1640 pixels. AT-SPI observes focus. Use only the keyboard
from **New** through the last **Save**.

1. Press **Ctrl + N**. Tab to **+ Insert**, press **Space**, then
   **Home**. Paste the two rows below with tabs between the four
   columns. Press **Enter**. The [last cell turns red](screenshots/wayland-paste.png).
   The draft stays open. Both surfaces remain planes at revision 2.
2. Select the draft with **Ctrl + A** and replace it with the same
   block ending in **10 mm**. Press **Enter**. Verify 2,048 hits,
   [39.263 µm RMS](screenshots/wayland-built.png) and the saved lens.
   Undo once and save. Compare every field with the two planes.
   Redo and save. Require the exact original singlet bytes.
3. Press **End**. Use [Esc, Tab and Space](editing.md#u135--correct-a-rejected-row-move)
   for **Move up**. At −50 mm, check the launch-plane error,
   unchanged file, rear radius focus and revision 5. Paste **−51 mm**
   into that cell, commit and save. Verify 13.004 µm RMS.
4. Move up again. Verify 3421.323 µm RMS. Surface `s1` remains the
   stop on row 2, followed by 5 mm of glass. Save, Undo, save, Redo
   and save. The corrected and moved files must each reproduce their
   own bytes. After rollback at 1× verify the moved order, all 2,048
   hits and RMS. Verify the file checksum again after purge.

```text
0.05 m	5000 µm	1.5	10 mm
−50 mm	0.049152542372881356 m	Air	1 cm
```

On Debian 13 with Sway 1.10.1 the 50 µm bar spanned 160 physical
pixels on each of three scanlines. The median dashed radius was
124.107 physical pixels. Apply the same ruler and quadrant tolerances
in logical pixels as at 1×. The two images are from a separate run
of this public input through step 2. These checks cannot establish
physical monitor behavior, IME operation or speech intelligibility.

| Executable or saved file | SHA-256 |
| --- | --- |
| Earlier stock release at `5c986f0` | `622ef688ef86af9f8f68108c769306b92c9f81f743a02641d8fcc53086e4850b` |
| Candidate release at `7987e4d` | `e67dfefa3f87d6d6a5bbf20520d25c6429c217af07dc89a9e41e98dc9e86cfa8` |
| Reordered `2x lens.json` | `a07d79227fc62ba2ba1c0d3db81254578fd409265b4a4d5030bf6e02e623494e` |

### U125 · Recover an interrupted edit

Run the [two-direction recovery check](recovery.md#u125--recover-after-an-installed-upgrade-or-rollback)
from `prototypes/workbench` with the trusted builds and host
prerequisites above. Use this option on its own.

```sh
python3 -B clean_debian.py --recovery-rollback \
    --previous "$EARLIER_BUILD" --binary "$CURRENT_BUILD"
```

This option adds AT-SPI and the recovery harness to the clean pilot.
Both desktop launchers start through GIO. The first process saves the
refocused lens, changes a detector gap and rejects a two-cell paste.
After the journal publishes the edit, the harness verifies the running
executable and its parentage before sending SIGKILL to that child.
The newly installed build restores a copy. In a separate profile,
repeat with the newer writer and the previous reader after rollback.

Choose **Open a copy**, check the rejected paste and press Escape.
The independent checkpoint must now contain the valid gap with no
draft or source. Try **Save As** over the original. Require refusal,
the unsaved status, the expected spot, both checkpoints, the original
file identity and no backup. Save to a new name. Wait for the editor
to show the new name and Saved before pressing New. Reopen by path and
check revision 1, the full prescription, gap and all 2,048 rays.
Check the saved files and both interrupted journals again after
package removal. The profiles stay in the disposable container.

On Debian 13 amd64, the private release builds for [U124](https://github.com/david-hoffman/meridian-optics/pull/281)
and [I23](https://github.com/david-hoffman/meridian-optics/pull/290)
retained the precise detector edits in both directions. The SHA-256
of the earlier writer's recovered file was
`45e8256fcf99f8f10c90e4ed9d629fc95db57e0afc78ccca4e67128457da23a7`.
The later writer's recovered file had
`26b5e542b211a53f06ce907628fd15df2dbfc41aed5115617a587fd49ec3d251`.
A second pair, I23 and the [W18 build](https://github.com/david-hoffman/meridian-optics/pull/294),
reproduced both saved files byte for byte.
A repeat with the [U146 pair](#u146--focus-and-reopen-on-native-wayland)
preserved 48.93712567890123 mm on upgrade and 47.68712567890123 mm
on rollback.

Separately, a disposable variant of this pilot on 23 December used
`dpkg --unpack` on each verified replacement. It observed
`install ok unpacked 0~pilot2` on upgrade and `install ok unpacked 0~pilot1`
on rollback. Checksums matched before and after `dpkg --configure`.
Both recovered files reproduced the digests above after purge. The
normal command continues to use apt. No package manager was killed.
Installer interruption, clean-machine distribution and power loss
remain outside this application recovery check.

### I21 · Reopen a spectral pair after rollback

Use two trusted builds that display the same glass examples and support
the same study format. Follow the host and isolation instructions above.
The commands below use stock executables with matching dependencies and
assets. For prepared builds use the [U69 directory arguments](#u69--install-the-private-linux-builds-with-matching-notices)
instead. Run from `prototypes/workbench`.

```sh
python3 -B test_clean_debian.py -v
python3 -B clean_debian.py --pair-rollback \
    --previous "$EARLIER_BUILD" --binary "$CURRENT_BUILD"
```

Choose just one mode per run. The pair mode uses the existing focus
files and adds the Crown and Achromat examples, glass table, v1 manifest,
compressed reference and four [verification scripts](trace-evidence.md#i20--check-the-desktop-comparison)
to the offline test container. The application packages are unchanged.
AT-SPI observes keyboard focus, roles and measurements.

1. Start in the upgraded editor with the saved best-focus singlet.
   Press **Ctrl+Shift+I** to open Crown, then **Ctrl+Shift+R** to pin it.
   Tab to **Achromat** and press **Space**. Expect 20.856 and 1.026 µm
   at 0°. Press **Ctrl+Right** twice to reach +6°.
2. Check 61.419 and 58.092 µm for All. Press **Ctrl+Down** for F.
   The reference and current radii should be 89.363 and 56.981 µm.
   Their signed y shifts are −2.453 and +0.273 µm. Each chart should
   show 512 marks from 512 hits at ±200 µm. The detector is at
   z = 103.39 mm.
3. Press **Ctrl+Shift+E** and enter a new folder. Switch to +3°
   and All. Copy only `study.json` into a new, empty folder. Use
   **Ctrl+Alt+O** to open that copy. Verify the recomputation message
   and both +6° F charts, then export to a fresh folder. Press
   **Escape** to restore the saved editor at 13.108 µm.
4. After reverting to the earlier build, start in the focused editor,
   open Crown and repeat the standalone copy, reopen and re-export.
   Verify the same eight files in the new export. Check all original
   files once more after package removal.

On 20 December 2026 the Debian 13 amd64 trial upgraded from application
sources at `bcf29dc` to `d0d304c` and back. Both versions reproduced
the original eight study files byte for byte. All 12,816 ray records
and 32 metric rows passed the I20 comparison. The three focused projects
and unrelated file also survived removal. See [#284](https://github.com/david-hoffman/meridian-optics/issues/284)
for the run details. This covers a single format and shared catalog
under Xvfb. Mac installation, physical use and redistribution remain
separate checks.

### Repeat with the I36 release build

On 21 December, the same isolated Debian 13 amd64 trial passed using
the [stock U145 release](kde-blur.md#u145--compare-the-clients-under-kwin)
and the workbench with [study focus](imaging-study.md#i36--focus-a-study-copy).
Both use the same locked dependencies and embedded assets. Each
executable produced the same archive twice. No package was published.

| File | SHA-256 |
| --- | --- |
| I36 executable | `39e92c89f38e170233f645009d9ac7fbb50f1f88a21ff8065048ca321bfc117c` |
| Earlier package | `7bf76d106967e6b44b20737f9f41365ea428fa1d2157d7b1a8e604d6b568e06b` |
| Upgraded package | `126d8a73bc165fd1a77726dd42f7e887feffdbde3ea750483b17692687a391b8` |

The upgraded and rolled-back apps each reopened the detached pair
and reproduced all eight files. For the 12,816 rays and 32 metric rows,
the largest differences from the independent checks were 2.602 × 10⁻¹⁷ m
and 6.939 × 10⁻¹⁷ m. The three copies of the focused singlet had the
same 48.62540776710226 mm gap and identical bytes after package purge.
The package tool reported the Debian libc loader diversion and the
accessibility client logged cache warnings. The installed libraries,
window checks, new snapshots and saved files all passed. This run used
Xvfb. It exercises the existing portable pair, independent of the new
focus controls.

### Evidence from 16 December 2026

On Debian 13.8 amd64 with Mesa 25.0.7, software OpenGL and two distinct
debug builds, the three launches saved **48.62540776710226 mm**.
Each saved project had SHA-256
`3e717c5c628ecff5b44ed62ea4e09bc9b34af62a466da97b7e684844e8854a9c`.
All three digests and the unrelated file survived package removal.
The unprivileged U32 pilot also passed with these binaries.

| Build | Executable SHA-256 | Repeated root-owned archive SHA-256 |
| --- | --- | --- |
| U58 | `66b8a54111aa9290209d53fc6b3f585a289ff749e8f58a95f8452db69e7e8f7c` | `b886d06489f8077ac9cbdb8156afc2fd005c01bfdff6a27cb31c175306de0864` |
| U59 | `e2e07da2bc4e3e9b7edc38f0885aad22a0a57eac693dae9c04d36ef45f5ced67` | `5355028bfce10500d45ef6bfede06675cf9c70a857c8a43705fea692d42445b5` |

The hashes describe this build host and notice inventory. The trial
checks file contents, without promising unchanged inode identity.
Its display is virtual. Presence of a Wayland library does not establish
a successful Wayland launch or a working desktop portal. Clean desktop
testing, macOS installation and U17 review remain separate release gates.

## U69 · Install the private Linux builds with matching notices

Keep the [U65 workbench](kde-blur.md#u49--reproduce-the-private-linux-build)
and its notices together. Two unused KDE clients are absent from this
build. Its Linux dependency inventory therefore differs from the one
used by an ordinary build. A stock notice file cannot describe the
changes or identify this executable.

Prepare two private roots using that procedure with two revisions of
the workbench and the same audited dependency set. Keep the release
executables unstripped in the original target directories with their
compiler dependency files. Set `PRIOR` and `CURRENT` to the two absolute
source root paths. In the checkout containing this pilot, run the
following from `prototypes/workbench`.

```sh
python3 -B test_audit_linux.py -v
python3 -B test_clean_debian.py -v
/usr/bin/python3 -B pilot-deb.py --previous-prepared "$PRIOR" --prepared "$CURRENT"
/usr/bin/python3 -B clean_debian.py --previous-prepared "$PRIOR" --prepared "$CURRENT"
```

The last command uses the [U60 Docker setup](#u60--clean-debian-13-runtime).
Keep all builds local. The prefix trial accepts just `--prepared` to
repeat the same build. The clean installation requires two distinct
executables. Use either prepared roots or trusted stock binaries for
a run. The pilot rejects mixed inputs, duplicate options and a stock
path inside a recognized prepared tree.

The host repeats the source, dependency, inventory and ELF checks for
each root. Each notice file begins with the digest of its executable.
The shared 633,812-byte body has SHA-256
`34753a58bddf9d05130fff324d0343128aef33e0aba8727545a6cce2bb33d9d0`.
It includes the project MIT terms, 221 dependency records, the U30,
U49 and U65 change notes, the original archive digests and 483 references
to 220 distinct texts. The separate copyright file must also match
Meridian's pinned license. The pilot verifies all four files in each
repeated package before installation and checks their installed hashes
after each transition. The container receives the packages and test
inputs. The prepared trees and Cargo cache stay on the host.

### Prepared release trial

Debian 13 amd64 passed the unprivileged prefix and offline container
trials on 16 December 2026. The previous release used the application
at `3c2b250`. The candidate used `647ef9b` and passed 164 enabled release
tests. The following hashes identify the two local builds. Rebuilding
an archive twice under the same ownership gave identical bytes in
each case.

| SHA-256 | Previous | Candidate |
|---|---|---|
| Executable | `906cc7a7c75cc8470b1b0b3dc7158070ed51675f60bb36fa47514fbc7f362175` | `14fd39e931c21da7d7b7b969a77f9dfaf4bbe1ba9dd049e1cb9dac0545f31223` |
| Complete notices | `82c931b6173fd754f691b5ac69dea65a8cd16145ce07b114ff9048e42f8385ff` | `8159b3df0eee82efab8062f0db4d38f6dd350fae89eeeec8d6d2074510371046` |
| Prefix archive | `5770fa7f42eb78f92c51d0794421b43e120648159bcf4fcc1210d664dd74c980` | `37f68bd26d62b5abc0b0ca7d4cac5528371c819b57d8961aaae5ffe29e34dc4e` |
| Container archive | `b7ac4569ba9b18368d27a31b96be55401c773608a0d7e4dc30ecace9bc45d068` | `06989601d199170a1fe27e31ee4736062cad59e0e374c9d2ec06eb0a985d4413` |

Fresh installation, upgrade and rollback each saved a detector gap of
**48.62540776710226 mm**. All three files retained the U60 project
hash above after removal. The unrelated file survived too. The checks
bind the current files together. They assume trusted build tools,
archives and directories. A digest alone cannot prove how a copied ELF
was built. An abrupt host termination can leave temporary archives.
The U17 distribution hold remains in force.

### U119 · Check the application source before comparing packages

During a repeat of the U69 trial, a retained test copy had the expected
executable and notices. Three files beside them came from a later
revision. Checking the dependency graph and executable alone missed the
difference. In a Git checkout with both commits available locally,
set `PRIOR` and `CURRENT` to the prepared source directories. From
`prototypes/workbench` run the following before the package tests.

```sh
python3 -B audit_linux.py "$PRIOR" \
  "$PRIOR/prototypes/workbench/target/release/meridian-workbench" \
  --source-commit 3c2b250f06694c7a8cba3cfe5f5a58822c0614bd
python3 -B audit_linux.py "$CURRENT" \
  "$CURRENT/prototypes/workbench/target/release/meridian-workbench" \
  --source-commit e3041bfadde9418074e26347c650dd931d80f074
```

Use the full commit IDs for the builds under review. The optional check
reads local Git objects and applies the pinned private manifest and
lockfile changes to the expected bytes. It compares Rust sources, data,
fixtures, manifests, the toolchain file and license. It rejects missing,
extra, redirected and changed files. The existing audit handles the three
private dependency trees and checks the executable under `target`.
Without the option, the audit still works from a source archive.

The mixed copy failed at `main.rs`, `prescription.rs` and `shell.rs`.
The original preparation matched 53 inputs. Rebuilding it from an empty
release directory reproduced the previous executable byte for byte.
The current preparation matched 60 inputs and passed 225 release tests
with two opt-in tests skipped. Matching the adjacent source cannot prove
which source built an arbitrary binary. Keep the build records and
repeat the build when that origin is in doubt.

| Current private build on Debian 13 amd64, 20 December 2026 | SHA-256 |
| --- | --- |
| Executable | `817f857574ffd3faa94c0cbe8301f90c432d2cdea9990ffe94d72223803ed4ea` |
| Complete notices | `ea24f2afacb2af82b475c7294d445b1f4627484e9af64873179be2fd4b90c2c5` |
| Prefix archive | `e6507b5b208448e22149b45eb8c4fcaccd2db1af2b6c7c2b9d80cc4840ed573c` |
| Container archive | `c7646cccbc7f8b859d5ad22c8f242ef39e14587236e693035430cb0fce30c2dc` |

Both [Xfce](#u91--launch-from-the-xfce-applications-menu) and the
[offline container](installed-singlet.md#repeat-in-a-disposable-debian-13-container)
repeated the same archive hashes with the rebuilt previous version.
Fresh install, upgrade and rollback produced six identical focus files.
The upgraded app built the singlet, pinned its 39.263 µm spot, refocused
to 13.108 µm, undid the change and reopened the saved design. The singlet,
three focus files and unrelated document survived removal in the container.
Both trials used virtual displays. The U17 distribution hold remains.

## U91 · Launch from the Xfce Applications menu

On Debian 13 the private package appears under **Applications → Science**
as **Meridian Optics (local pilot 1)**. Upgrade changes the suffix to
**2**. Rollback restores **1**. Confirm the name before opening a design.

For the automated trial, use the [U69 prepared builds](#u69--install-the-private-linux-builds-with-matching-notices)
and the U32 tools above. The optional menu check also uses
`xfce4-panel`, `xfwm4`, `libglib2.0-bin`, `at-spi2-core` and
`gir1.2-atspi-2.0`. From `prototypes/workbench` as an ordinary user run

```sh
/usr/bin/python3 -B test_xfce_menu.py -v
/usr/bin/python3 -B pilot-deb.py --xfce-menu --previous-prepared "$PRIOR" --prepared "$CURRENT"
```

Each transition starts a fresh Xfce panel and window manager with
a private home, Xvfb display and D-Bus session. GIO must find the
expected desktop file. The panel opens Applications and the test
navigates with Home, Down and Right. AT-SPI must report a single
matching, visible and enabled selection before Return. The pilot
checks the process owner and executable, refocuses or reopens the
previous project, then saves a new file and closes with Alt+F4.
After purge, a harmless test entry keeps Science open so that a
missing submenu cannot pass as successful removal.

On 20 December 2026, Xfce panel 4.20.4 and xfwm4 4.20.0 on Debian 13
amd64 passed the three launches and removal. The private binaries,
notices and prefix packages matched the U69 hashes above. Each
saved file had a **48.62540776710226 mm** detector gap and SHA-256
`3e717c5c628ecff5b44ed62ea4e09bc9b34af62a466da97b7e684844e8854a9c`.
The default prefix and [offline container](#u60--clean-debian-13-runtime)
GIO trials reproduced all three files with the same inputs. All three
purges preserved those files and an unrelated document.

This trial uses typed paths. Live refresh of an already running panel,
a full clean desktop installation, portal dialogs and physical input
still need separate checks. Keep the private binaries local under U17.
