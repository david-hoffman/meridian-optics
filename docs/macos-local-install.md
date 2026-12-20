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
3. A separate [launcher](../prototypes/workbench/macos/launch.m) requests
   a fresh LaunchServices instance with an empty test home. It checks the
   returned bundle identifier, application path and executable path.
   It waits for launch to finish and for the actual workbench to initialize
   its [recovery directory](recovery.md). It asks only that instance to quit,
   checks termination and verifies private directory permissions.
4. A second temporary bundle contains the debug
   [window probe](../prototypes/workbench/macos/probe.rs) under a distinct
   identifier. Its executable runs directly inside the bundle from an empty
   working directory. The probe checks five frames, focus, undo, theme,
   compact layout, native panel cancellation and saving and reopening
   `Bench 01.json` through typed paths. Only the probe reads its own frames
   and drives its controls. The release executable carries no test driver.

## Limits

The test covers a local build on the executing OS. The deployment target
is metadata. Testing the oldest supported OS, clean-machine installation,
real keyboard and VoiceOver use, native file acceptance, runtime-loaded
components and upgrade or rollback still require separate evidence. The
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
