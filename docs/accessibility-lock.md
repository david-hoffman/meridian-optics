# U30 · Linux accessibility deadlock

**The workbench can freeze while an AT-SPI client asks for a node’s state.** The reproducible cause is a recursive tree read in AccessKit's Linux adapter. This establishes a mechanism for the intermittent Orca stall. The original spontaneous stall had no debugger attached, so its exact cause remains uncertain.

## Native evidence

Testing on Debian 13 x86-64 used the normal debug workbench, Orca 48.1 and Speech Dispatcher 0.12.0, a separate Xvfb display, private session and accessibility buses, and disposable HOME and XDG directories. The only speech output module logged text in the private directory. It generated no audio.

The first keyboard-only run stopped progressing on Save. Orca recorded 10.4 s in an active-window check followed by “The process appears to be hung”. Two other keyboard-only runs completed. The warning about `/org/a11y/atspi/cache` appeared in both outcomes. A further attempt with 7,948 explicit frame state requests during Tab navigation completed without a stall. Request volume alone is an unreliable reproducer.

A controlled schedule reproduced a deadlock in the workbench without changing its executable or data. The affected dependency in both desktop lockfiles is [accesskit_atspi_common 0.14.2](https://docs.rs/crate/accesskit_atspi_common/0.14.2/source/src/node.rs#866-872). Its archive SHA-256 is `890d241cf51fc784f0ac5ac34dfc847421f8d39da6c7c91a0fcc987db62a8267`.

1. Launch the debug workbench under GDB with Orca reading a private X11 display. Break in the closure in `PlatformNode::state` at `node.rs:869`, immediately before the second read. Filter by crate because other modules also use the filename `node.rs`.
2. Inspect the worker stack. The AT-SPI request enters `NodeAccessibleInterface::get_state`, then `PlatformNode::state` and `resolve_with_context`. The helper `with_tree_state_and_context` at lines 646–648 already holds the tree's read guard.
3. Disable that breakpoint. Select the UI thread and enable `set scheduler-locking on`. Continue the UI thread alone. Give the private window focus and press Tab to trigger a redraw. Interrupt the debuggee and confirm `Adapter::update` at `adapter.rs:518` is waiting for the tree write lock.
4. Set `scheduler-locking off` and continue all threads. Press Tab twice. Interrupt the debuggee again and collect `thread apply all bt 20`. On Linux a pending writer prevents the worker's second read. The worker cannot return to release its outer read, and the writer cannot proceed. The UI is blocked in `egui_winit::State::handle_platform_output` and cannot repaint.

## Backport and regression

The [shared Linux dependency](../prototypes/shared/accesskit_atspi_common/README.md)
uses the read guard already held by the state query. It retains the
defunct-node fallback and tests host focus using the same tree. This is
the single-tree equivalent of [upstream commit c16eb80](https://github.com/AccessKit/accesskit/commit/c16eb80c49d14f39e8a7defb1694bf22b8ceed6f).
The original sources, archive, license files and corrected source were
checked independently. See [desktop notices](workbench-licenses.md).

| Desktop graph | State lookup |
| --- | --- |
| eframe 0.33.3, accesskit_winit 0.29.2, accesskit_unix 0.17.2 | The version constraint allows 0.14.2. Both 0.14.2 and 0.15.0 repeat the read. |
| [accesskit_atspi_common 0.16.0](https://docs.rs/crate/accesskit_atspi_common/0.16.0/source/src/node.rs#889-895) | First published release with the corrected lookup. |
| eframe 0.34.0 through 0.34.3 | The adapter graph reaches 0.17 or 0.18 with the fix. The minimum Rust version rises from Meridian's pinned 1.90 to 1.92. |

Remove the override once both desktop builds use a corrected upstream
version. Recheck all targets, dependency notices and real input, including
the queued-writer regression. From `prototypes/workbench` on Linux run

```sh
cargo test --locked --offline -p accesskit_atspi_common --lib
```

The [test](../prototypes/shared/accesskit_atspi_common/src/u30.rs) holds
the first read, starts an adapter update and waits for Linux to refuse
a new read before allowing the state query to continue. The original
implementation timed out after five seconds. The patch passed 101 runs
and another 50 under independent review. The test also checks the active
window state, loss of focus and a defunct node. Lock ordering for multiple
windows is a separate concern.

## Paired native verification

Both builds stopped in the state query with a reader holding the first
guard. The UI thread then queued a writer for the same tree. After
resuming both threads the original binary stayed blocked. A state
query could not reach the window and the clipboard retained its sentinel.
With the backport the UI returned to normal event polling, all ten
state queries returned and Orca and the clipboard both reported
49.152542372881356 mm before refocusing and 48.62540776710226 mm after.
The paired builds used the same application source and locked dependencies.
The corrected node source had SHA-256
`7fdaa801af8160ee549694f4ca61715588d75b8492bcbdcc8a046662eec5614d`.

Without a debugger, three keyboard-only trials in the isolated build
traversed Save, reached the first radius at Tab nine, announced an
invalid zero and the Plane hint and allowed recovery via Escape. A fourth
trial using the pointer reported a clear semi-diameter of 10 mm, then
4 mm and 10 mm after undo. The cache warning persisted in every run.
The aperture label was missing on editor entry and a focus change made
from that cell was read on return to the rear gap.

These checks use a text sink for the real Orca speech stream. They do
not test audible quality, independent operation by a screen-reader user
or macOS VoiceOver. See the [initial screen-reader report](screen-reader.md).

## U30 integrated workbench Orca check

The Linux Cargo debug executable `prototypes/workbench/target/debug/meridian-workbench` had SHA-256 `75a091804e86264d79a946fadd2fc7ce93e699d3f84f8e2d2e507b7b9192ce5a`. A byte-identical copy ran without a debugger on Debian 13 x86-64. Each test started fresh Xvfb, D-Bus, Orca 48.1 and Speech Dispatcher 0.12.0 instances with disposable settings and a silent text output module.

- Keyboard only passed Save, reached Radius on Tab nine, announced the invalid zero and Plane hint, then restored 50 after Escape. The rear gap changed from 49.152542372881356 to 48.62540776710226 mm after Ctrl+Shift+F. Home and End repeated both rows’ gap values.
- Pointer entry announced the front clear semi-diameter as 10, then 4 after editing and 10 after undo. It announced the best gap on returning to that cell.

Both sessions logged one AT-SPI cache warning and no hang or panic. Speech logs verify the announced text. Audible quality and use by a screen-reader user remain untested.
