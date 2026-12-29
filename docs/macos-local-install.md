# U33 · Try a local Mac application bundle

The [pilot](../prototypes/workbench/macos/local_app.py) builds the singlet workbench
from this checkout, stages **Meridian Optics.app** in a private temporary
directory with spaces in its name and asks LaunchServices to open that exact
copy. It removes both test applications on completion. Ordinary Cargo build
products remain in the target directory. Use this for local testing only.

## Run on an Apple Silicon Mac

Use an isolated graphical session with WindowServer, OpenGL, Xcode command
line tools, Python 3.11 or newer and the repository Rust toolchain.
Leave the windows and file panels untouched. The pilot needs no Accessibility,
Automation or Screen Recording grant. Keep normal platform protections enabled.

From the repository root, prepare the toolchain and both dependency graphs
once with network access. The [U17 collector](workbench-licenses.md) checks
the combined inventory, including the Linux-only dependencies.

```sh
cd prototypes/workbench
rustup toolchain install 1.90.0 --profile minimal --component rustfmt,clippy
cargo fetch --locked --target x86_64-unknown-linux-gnu --target aarch64-apple-darwin
```

Run the checks offline from the same directory.

```sh
python3 -B macos/test_local_app.py -v
python3 -B macos/local_app.py
```

The first command tests the staging rules with small fixtures on either
desktop. The second requires native arm64 macOS. Any missing input, changed
notice digest, unexpected dependency, early exit or failed probe ends the
run with an error. CI can run the same commands on its graphical Mac after
the [ordinary frame checks](../prototypes/workbench/macos/README.md).
Keep the textual results in the job log. Never upload a target directory,
an executable or a bundle.

## What a passing run establishes

1. The offline, locked release build uses the workbench manifest.
   The [link map check](apple-bindings.md#u55--interpret-the-private-release-link)
   matches the application and eight library identities to the Cargo
   release build. The [release input check](apple-bindings.md#u70--match-release-inputs-to-the-private-application)
   matches seven binding archives and their compiler inputs in that
   same invocation. The map records live and discarded symbol rows where the
   linker provides attribution. Unattributed code remains unresolved.
   The collector verifies the locked sources, terms, assets and notice
   digest. The bundle contains exactly a property list, a byte-identical
   executable, the project [LICENSE](../LICENSE) and the complete audited
   `THIRD-PARTY-NOTICES.txt`. Existing destinations and links fail the check.
2. Xcode's `lipo` and `otool` identify one arm64 executable. The pilot
   checks the macOS platform and system loader, rejects added search paths
   and loader environment commands, and logs the direct linked libraries.
   It accepts public system frameworks and libraries under `/usr/lib`.
   The manifest supplies the version and the Mach-O deployment target
   supplies `LSMinimumSystemVersion`. The local build number is 1.
   `plutil` checks the generated property list.
3. Verify the existing arm64 executable signature with
   `codesign --verify --strict` before staging. This local integrity
   check cannot confirm Developer ID or notarization. A separate [launcher](../prototypes/workbench/macos/launch.m) requests
   a fresh LaunchServices instance with a new test home and a PATH
   containing only an empty directory. It checks the
   returned bundle identifier, application path and executable path.
   It waits for launch to finish and for the actual workbench to initialize
   its [recovery directory](recovery.md). It asks only that instance to quit,
   checks termination and verifies private directory permissions.
4. A second temporary bundle contains the debug
   [window probe](../prototypes/workbench/macos/probe.rs) under a distinct
   identifier. Its executable runs directly from the bundle with private
   fixtures and an empty command search directory. The automated workflow
   checks 12 frames, constructs the singlet, saves and reopens a lens and
   verifies three study exports. Only the probe reads its own frames and
   drives its controls. The release executable carries no test driver.
   The host still has Xcode. The pilot cannot establish a clean installation
   on a machine without developer tools.

## U95 · Replace and restore a local Mac build

Use the same isolated graphical session and the [private Foundation
setup](dispatch-updates.md#u77--private-foundation-build). Cache both
Mac targets as well as Linux before going offline. From
`prototypes/workbench`, run

```sh
python3 -B macos/test_switch_app.py -v
python3 -B macos/switch_app.py
```

The first command checks the replacement logic with temporary files on
either platform. The [second](../prototypes/workbench/macos/switch_app.py)
runs the entire stock pilot above and the [private
pilot](dispatch-updates.md#u87--private-release-launch) on Apple Silicon.
Both must finish before the replacement begins. Each passes its exact
executable, release digest, version and resources to the same process.

Follow the three launch reports in order. The application path stays
fixed in a new temporary directory. Each launch gets a fresh test home.

1. **Stock** starts the standard application. The replacement waits
   in its own directory with [its own notices](workbench-licenses.md#u83--private-apple-silicon-notices).
2. **Private** starts the Foundation variant at the same path. The
   original bundle stays in a backup directory.
3. **Restored** starts the original bundle after moving the private
   one aside. The original executable and resources must match exactly.

The check verifies both bundles before each launch and after normal
quit. It also compares copies of the singlet and achromat in a
neighbouring Documents folder byte for byte. They are never opened by
these three instances. The earlier bundled probe covers a typed save
and reopen. The trial leaves the actual Applications folder untouched.

### R03 · Interrupt the replacement

Before each upgrade and rollback, a separate process moves the live
bundle to the backup location and immediately exits without cleanup.
The supervisor checks the parked bundle against the recorded executable,
property list and resources, restores it and verifies both builds and
the neighboring documents before retrying the switch. A changed payload
or occupied backup location fails the trial. This tests process loss
between renames in the disposable root. It cannot simulate a power loss.

### U03 and U05 · Discover the other build's draft

After each of the Private and Restored normal quits, start the exact
executable from the installed bundle directly in the other build's
[U126 test home](recovery.md#u126--read-a-row-200-draft-with-the-other-mac-probe).
The debug readers have already restored and verified those drafts.
Use a separate temporary file first to check that an ordinary read is
silent and closing a file locked with `flock` produces Darwin's
`NOTE_FUNLOCK` event.

Watch the one synthetic journal for that event while the release child
is live. Interrupt only that child, then compare the identity, timestamps
and digest of the journal, lens and recovered copy. Verify both bundles
again. The log must show Private unlocking Stock's draft and Restored
unlocking Private's. The notification identifies only the watched file.
It shows a startup scan in the isolated profile. Even a rejected record
can be unlocked, so the release recovery prompt and **Open a copy** still
need a desktop check.

Both builds are version 0.1.0. These two directory renames exercise
local replacement and rollback in an isolated session. If the second
rename fails the pilot attempts to restore the first directory. There
is no crash-atomic installer here. Interruption between renames,
migration across versions, interactive recovery and the experience
on a clean Mac remain separate tests.

## Limits

The test covers a local build on the executing OS. The deployment target
is metadata. Testing the oldest supported OS, clean-machine installation,
real keyboard and VoiceOver use, native file acceptance, runtime-loaded
components and cross-version upgrades still require separate evidence. The
pilot registers no file associations and makes no changes to Applications.

[Redistribution remains under review](workbench-licenses.md). Keep
`python3 notices.py --release-check` as the separate release gate.
The pilot uses no signing identity or notarization service, bypasses no
Gatekeeper checks and publishes nothing. It does not establish whether a
downloaded, quarantined or signed package can ship.

## Hosted result

At `a6242d2` the [Apple Silicon runner](https://github.com/david-hoffman/meridian-optics/actions/runs/49732961774/job/153203197153)
reported macOS 26.7.3. Both executables declared a minimum OS of 11.0
and linked 13 direct dependencies each. The combined notice digest
matched. LaunchServices started the release app, the private recovery
store appeared and the process quit normally. The separate bundled
probe passed the five frames and file workflow. The pilot removed both
bundles. The stated minimum OS has not been tested.
