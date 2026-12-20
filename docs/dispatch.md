# U17 · Attribution evidence for dispatch 0.2.0

**Retain the package in the macOS inventory and keep original attribution
under review.** The public sources establish MIT as the package's declared
license and identify Steven Sheldon as its Cargo author. Review found no upstream
copyright line or full MIT text for this release.

The [hosted Apple Silicon link](apple-bindings.md#hosted-apple-silicon-results)
at `e988ffc` attributes six live rows to dispatch 0.2.0 using lockfile
SHA-256 `ae8e000f85b36cad69c7a09c67752d37fea838adafb59da993bf191bfbd10cf6`.
Keep the attribution review open. The earlier feature inspection below
used a different lockfile.

## Which build uses it

From `prototypes/workbench` review used Cargo 1.90.0 and the lockfile with SHA-256
`a9b901b81c77f239252496beffe9bd0b04157eba466f2532143d4946b8b62499`.

```sh
for target in aarch64-apple-darwin x86_64-apple-darwin x86_64-unknown-linux-gnu
do
    cargo tree --locked --offline --target "$target" -e normal -i dispatch@0.2.0
done
cargo tree --locked --offline --target aarch64-apple-darwin \
  -e normal,features -i dispatch@0.2.0
```

Both Apple targets include the normal dependency. Linux prints an empty
tree. Cargo target resolution on Linux establishes the enabled graph.
Inspect the actual macOS release artifact separately.

* The direct chain is Meridian workbench → eframe 0.33.3 → winit 0.30.13
  → objc2-foundation 0.2.2 → dispatch 0.2.0. Cargo also shows eframe,
  accesskit_macos and objc2-app-kit reaching the shared Foundation crate.
  The feature edge for `objc2-foundation/dispatch` comes from winit.
* [winit's macOS manifest](https://github.com/rust-windowing/winit/blob/e9809ef54b18499bb4f2cac945719ecc2a61061b/Cargo.toml#L127-L147)
  selects both `dispatch` and `NSThread`. Foundation declares
  [the optional dependency](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-foundation/Cargo.toml#L25-L28)
  and [maps the feature](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-foundation/Cargo.toml#L57).
* [winit's keyboard handling](https://github.com/rust-windowing/winit/blob/e9809ef54b18499bb4f2cac945719ecc2a61061b/src/platform_impl/macos/event.rs#L43)
  calls [Foundation's run_on_main](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/framework-crates/objc2-foundation/src/thread.rs#L105-L121).
  It runs the closure directly on the main thread and otherwise uses
  [Queue::main](https://github.com/SSheldon/rust-dispatch/blob/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748/src/queue.rs#L79-L90)
  and [exec_sync](https://github.com/SSheldon/rust-dispatch/blob/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748/src/queue.rs#L135-L154).
  Removing an accessibility feature alone would still leave the winit edge.
  The separately resolved package `dispatch2` has its own provenance.

## What upstream published

The [crates.io archive](https://static.crates.io/crates/dispatch/dispatch-0.2.0.crate)
verified against the Cargo.lock SHA-256
`bd0c93bb4b0c6d9b77f4435b0ae98c24d17f1c45b2ff844c6151a07256ca923b`.
Its `.cargo_vcs_info.json` points to
[82d6c7a, tagged 0.2.0](https://github.com/SSheldon/rust-dispatch/tree/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748).
The six Rust source files, example, README and original manifest match
the tagged files byte for byte. The [published Cargo.toml.orig](https://docs.rs/crate/dispatch/0.2.0/source/Cargo.toml.orig)
has SHA-256 `05c60b829931ef7f1f130735843c11f5cf9cc69546eca5fc941d014781c68e31`.

| Historical source | Evidence |
| --- | --- |
| [Initial manifest, 15 April 2015](https://github.com/SSheldon/rust-dispatch/blob/54f6496292bae0836cd0dee7ba89f01e5fda9d28/Cargo.toml#L1-L4) | Steven Sheldon listed as the author |
| [Tag 0.0.1, 19 April 2015](https://github.com/SSheldon/rust-dispatch/commit/fa18779ab485a779c2f0a0ca0e06fdf3a610387b) | Steven Sheldon added `license = "MIT"` in Cargo.toml |
| [Tag 0.2.0, 18 January 2020](https://github.com/SSheldon/rust-dispatch/blob/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748/Cargo.toml#L1-L20) | Same author and MIT declaration. The package exclusion list does not name a license file. |
| [Upstream issue 18](https://github.com/SSheldon/rust-dispatch/issues/18) | The missing text was reported in 2021. The closed issue and its [single comment](https://github.com/SSheldon/rust-dispatch/issues/18#issuecomment-6432494403) provided no original attribution or license text when reviewed. |

The review covered all 149 distinct file blobs in the 100 commits reachable from
the release. Across all 133 commits fetched from public upstream refs,
including the [later default branch](https://github.com/SSheldon/rust-dispatch/tree/f540a2d8ccaebf0e87f5805033b9e287e8d01ba5),
there were 220 distinct file blobs. Searches for license, licence, copyright,
©, MIT, SPDX, permission is hereby granted and all rights reserved matched
only the Cargo MIT field. No separate notice filename surfaced.

The release history attributes 96 commits to Steven Sheldon and one each
to [Dzmitry Malyshau](https://github.com/SSheldon/rust-dispatch/commit/154e506a08671a206b29a2a55ef21c892a746374),
[Ryan Leckey](https://github.com/SSheldon/rust-dispatch/commit/6f00334290558e66f878050f293f7cae8cd88d18),
[james h](https://github.com/SSheldon/rust-dispatch/commit/449a693f6dfb5261599a39e086a3c5a281769420)
and [Flier Lu](https://github.com/SSheldon/rust-dispatch/commit/a4a9d8c411687091acbf9f70e494fe5e47513b96).
These are commit authorship records. No copyright ownership or date
range was inferred.

## Release follow-up

Keep the exact Cargo author, license identifier, tagged source URL and
archive digest. Label the existing shared MIT permission text explicitly
as a fallback. It comes from serde's LICENSE-MIT and contains no attribution
line. Avoid assigning any year or copyright holder using commit dates or
borrowing another project's copyright statement. Before binary publication
review whether the documented attribution and fallback suffice, obtain an
authoritative release-specific notice if available, or separately evaluate
a dependency update that removes this package. Recheck the normal feature
tree and macOS behavior after any update. No upstream contact was made.
