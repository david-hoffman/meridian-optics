# AccessKit common AT-SPI translation layer

This crate contains common logic for translating between AccessKit and AT-SPI. It is shared by the AccessKit Unix adapter and the new, experimental GNOME accessibility stack (code-named Newton) which is based on pushing AccessKit tree updates to the assistive technology.

## Meridian U30 on Linux

Both desktop prototypes patch crates.io to this one source tree. The
[upstream sources](https://github.com/AccessKit/accesskit/tree/5801c4a49ff9b2c9ec3f77b3c31272d0da4c5cd3/platforms/atspi-common)
come from [accesskit_atspi_common 0.14.2](https://crates.io/crates/accesskit_atspi_common/0.14.2).
The .crate SHA-256 is
`890d241cf51fc784f0ac5ac34dfc847421f8d39da6c7c91a0fcc987db62a8267`.
We keep the twelve Rust files and the normalized manifest, disable
publishing and select MIT from the upstream MIT or Apache-2.0 choice.
The original copyright headers, [MIT permission](LICENSE-MIT) and
[Chromium BSD terms](LICENSE.chromium) apply. Both license files are
verbatim from that revision of the upstream repository.

In `src/node.rs`, `PlatformNode::state` uses the tree state already held by
the lookup. A redraw waiting for a write can otherwise block a second
read and freeze the UI. This adapts the [upstream fix](https://github.com/AccessKit/accesskit/commit/c16eb80c49d14f39e8a7defb1694bf22b8ceed6f)
to the old single-tree API. A Linux test hook and `src/u30.rs` queue a
writer between lookup and focus inspection. Run the regression from
`prototypes/workbench` with `cargo test --locked -p accesskit_atspi_common --lib`.

The workbench notice audit pins this entire directory. Retire both
overrides when the desktop toolkit resolves the corrected lookup upstream
(0.16.0 or newer). Repeat the regression, native Orca and desktop checks
and refresh the notice audit with the resolved dependency graph.
