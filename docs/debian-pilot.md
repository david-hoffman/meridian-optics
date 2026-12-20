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
