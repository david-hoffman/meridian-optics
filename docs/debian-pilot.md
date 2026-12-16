# U32 · Local Debian installation pilot

**Distribution stays blocked by [U17](workbench-licenses.md).** The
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
