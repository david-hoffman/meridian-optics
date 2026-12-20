# G02 forward ray probe

This separate Cargo workspace runs an experimental WGSL kernel against the
[shared G01 rays and prescriptions](../../crates/meridian-core/examples/benchmark/corpus.rs).
The product, exports and scientific analyses continue to use the CPU. The
[hardware and error gates](../../docs/compute.md) remain open.

## Reproduce the checks

Use Rust 1.90 or later in this directory. Fetch once, then use the locked
cache. A clean build of wgpu can use considerable RAM.

```sh
export CARGO_BUILD_JOBS=2
cargo fetch --locked
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --release --locked --offline
python3 inventory.py | diff -u licenses.tsv -
cargo run --release --locked --offline
```

The last command tries Vulkan on Linux or Metal on macOS for 256 and 4,096
rays in each scene. If initialization fails it prints the reason and checks
whole-batch CPU fallback against the scalar reference. For device checks use

```sh
cargo test --release --locked --offline -- --include-ignored
cargo run --release --locked --offline -- --require-device --sweep
```

The ignored tests allow a software adapter. The executable requires explicit
`--software` to allow an unconfirmed adapter. For example, on a Linux host
with Chromium's SwiftShader installed, this command exercises the actual WGSL
pipeline on a CPU.

```sh
VK_DRIVER_FILES=/usr/lib/chromium/vk_swiftshader_icd.json \
  cargo run --release --locked --offline -- --software --require-device --sweep
```

`--require-device` makes a whole-batch CPU fallback fail the check. With an
initialized device any unexpected whole-batch fallback fails the check.
Guarded per-ray CPU retracing is always allowed and counted.

## Hosted Metal parity

To reproduce the [GPU workflow](../../.github/workflows/gpu.yml) sweep
and transcript checks on macOS, run these commands in Bash from this directory.

```sh
set -eo pipefail
python3 -m unittest -v test_check_sweep
log=$(mktemp)
cargo run --quiet --locked --offline -- --software --sweep 2>&1 | tee "$log"
python3 check_sweep.py Metal "$log"
```

On a Metal adapter the log must contain both scenes at 256, 4,096,
65,536 and 1,048,576 rays each. The checker verifies case order, chunks,
retry totals and rates, zero status disagreements, ordered error
percentiles and the printed singlet bounds. At least one answer per row
must come from the device. The executable checks unrounded values and
must also succeed. Use `Vulkan` in place of `Metal` to check a matching
Linux transcript. The checker requires a clean transcript. If a Mesa
driver warns about a read-only shader cache, set `XDG_CACHE_HOME` to a
writable private directory and repeat the measurement. Keep diagnostics
visible when investigating a failed run.

Only an explicit absence of adapters allows four small CPU fallback
cases, each checked against the full scalar result. Failed initialization
on an enumerated device, invalid shader output and mixed runs fail the
workflow. A virtual adapter is useful for shader testing. This debug
sweep cannot validate physical hardware, estimate acceleration or
enable automatic routing.

## What is measured

The CPU reference traces every input in f64. Both paths use the same CPU
detector projection, original weights and stable f64 RMS reduction. The
executable checks ordered IDs, failure reasons and terminal surfaces exactly.
A deferred slot has no provisional answer. It is counted separately by guard,
then retraced from the original f64 ray. Therefore among definite device
answers the raw status disagreement count equals the post-retry count.
The reported errors are Euclidean transverse detector displacements for
paired transmitted rays, using nearest-rank percentiles, and the absolute
difference between RMS spot radii. The singlet fails above 0.1 µm maximum
point error or 0.05 µm RMS difference. The longer train has no agreed error
budget and remains diagnostic.

### G05 hosted Metal results

The [hosted macOS job](https://github.com/david-hoffman/meridian-optics/actions/runs/49758968948/job/153314297787)
at revision `1a689972562a3559acc9448da905ea59565a4eeb` ran the debug sweep
with Rust 1.90.0 and wgpu 27.0.1. The probe reported `Apple Paravirtual device`,
`IntegratedGpu` and `native_candidate=false`. This virtual run tests the
shader path. Physical hardware and performance remain unverified. Automatic
routing stays disabled.

All **2,236,928 launches** matched CPU IDs and statuses in order after
retry. The 2,236,916 definite device answers had zero status disagreements.
No whole batch fell back. The final row had 12 CPU retries (0.001144% of
that row), all in the [shader's aperture guard](src/trace.wgsl) (`rim`,
code 12). The guard covers near-edge comparisons and possible cancellation.
The log gives neither the surface nor the final outcomes of those 12 rays.
The input, intersection, critical-angle and direction guards had zero retries.

Launches include clipped rays. The three point-error columns use transmitted
pairs after retry, with one-based ranks `ceil(0.50 × N)` and `ceil(0.95 × N)`
among the N sorted displacements. ΔRMS is the absolute difference of the two
weighted spot radii. All four error columns are in µm.

| Scene | Launches | Chunks | CPU retries | p50 | p95 | Max | ΔRMS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| singlet_v1 | 256 | 1 | 0 | 0.000339376 | 0.001023363 | 0.001173606 | 0.000191789 |
| singlet_v1 | 4,096 | 1 | 0 | 0.000356602 | 0.001284474 | 0.002172795 | 0.000201372 |
| singlet_v1 | 65,536 | 4 | 0 | 0.000376562 | 0.001216221 | 0.002713572 | 0.000220924 |
| singlet_v1 | 1,048,576 | 64 | 0 | 0.000374793 | 0.001189564 | 0.003120249 | 0.000202174 |
| three_doublets_d_3deg_v1 | 256 | 1 | 0 | 0.000732136 | 0.002115311 | 0.003744790 | 0.000515692 |
| three_doublets_d_3deg_v1 | 4,096 | 1 | 0 | 0.000719818 | 0.002188246 | 0.004396341 | 0.000601213 |
| three_doublets_d_3deg_v1 | 65,536 | 4 | 0 | 0.000717638 | 0.002246497 | 0.005346622 | 0.000590654 |
| three_doublets_d_3deg_v1 | 1,048,576 | 64 | 12 | 0.000718891 | 0.002233603 | 0.006850957 | 0.000582028 |

All singlet rows passed the existing limits. The three-doublet values
remain diagnostic. Check the [raw transcript](g05-metal.txt) offline with
`python3 check_sweep.py Metal g05-metal.txt`. The checker validates printed
results. The hosted job also required the executable to pass its checks
before rounding.

### Software-only result

Debian 13 x86-64 with Rust 1.90.0 release, wgpu 27.0.1, libvulkan1
1.4.309.0-1 and Chromium 156.0.8078.79-1~deb13u1 reported SwiftShader Device
(Subzero), CPU, Vulkan, vendor 6880, device 49374, SwiftShader driver.
The driver library SHA-256 was
`0370ba973a74faa50a2d191fcc14e697b51e8485ec778bafb6539064e66b9a3a`.
All 2,236,928 rays matched IDs and statuses after retry, with zero raw
disagreements among definite answers and zero whole-batch fallbacks. All
12 deferrals were aperture guards in the last row (0.001144%). Errors below
are in µm.

| Scene | Rays | p50 | p95 | Max | RMS difference |
| --- | ---: | ---: | ---: | ---: | ---: |
| singlet_v1 | 256 | 0.000830052 | 0.002451215 | 0.002560779 | 0.000282030 |
| singlet_v1 | 4,096 | 0.000603699 | 0.002413847 | 0.004014223 | 0.000632991 |
| singlet_v1 | 65,536 | 0.000535966 | 0.002087702 | 0.004776183 | 0.000538930 |
| singlet_v1 | 1,048,576 | 0.000526889 | 0.002081067 | 0.004586944 | 0.000490265 |
| three_doublets_d_3deg_v1 | 256 | 0.001413257 | 0.004745383 | 0.005995829 | 0.001668793 |
| three_doublets_d_3deg_v1 | 4,096 | 0.001496564 | 0.003883319 | 0.007583244 | 0.001543140 |
| three_doublets_d_3deg_v1 | 65,536 | 0.001486126 | 0.003962751 | 0.008516483 | 0.001552397 |
| three_doublets_d_3deg_v1 | 1,048,576 | 0.001476762 | 0.004001327 | 0.009523108 | 0.001552167 |

### G06 replay of guarded launches

The sweep gives counts. To inspect individual launches, run a separate
test on a Vulkan or Metal host. It accepts software adapters. To check
the saved Vulkan evidence offline, only Python 3.9 or newer is needed.

```sh
cargo test --release --locked --offline -- --ignored --exact tests::retry_evidence --show-output
python3 retry_reference.py
python3 -m unittest test_retry_reference
```

The test traces the 1,048,576-ray three-doublet case in 64 chunks. It
checks every ID and final status against one full scalar batch. For each
retry it checks the exact CPU result and traces the original launch with
path recording. It prints up to 32 retry records. Launch indices
are zero-based across the entire batch. Surface numbers start at one.
`guard` identifies the device decision, `cpu` the final scalar outcome
and `hit_m` the CPU position at the guarded surface if reached. An
input guard precedes S1. A guard may precede the actual failure. Only
the test build allocates these records. The timing path is unchanged.

In two Linux software Vulkan runs, llvmpipe (Mesa 25.0.7) and
SwiftShader returned the same 12 deferred IDs. All involved S10,
the final face with a 4 mm clear radius. Each row below pairs two
launches reflected across the y axis. The signed margin is radial
height minus the clear radius. Negative values lie inside.

| Launch IDs | Margin (nm) | CPU result |
| --- | ---: | --- |
| 934118 and 934170 | −24.094175 | transmitted |
| 950480 and 950576 | −32.118589 | transmitted |
| 951503 and 951601 | +32.872491 | clipped |
| 954572 and 954676 | +36.669386 | clipped |
| 955595 and 955701 | −25.753433 | transmitted |
| 1036441 and 1036647 | +20.039876 | clipped |

The [independent reference](retry_reference.py) rebuilds these
binary64 launches and d-line indices from the G01 dimensions and
[glass records](../../data/glass/records.csv). It checks the ring
radius against exact squared rounding midpoints. At 70 and 100 decimal
digits it solves both roots of each sphere, selects the forward
incident cap and conserves tangential optical momentum. The two
calculations must agree in status and to 10⁻⁶⁵ m per coordinate.
Against the [llvmpipe records](g06-vulkan.txt), the largest observed
coordinate difference was 3.16 × 10⁻¹⁸ m. The comparison uses a
10⁻¹⁶ m absolute limit for this fixed prescription.

Other adapters may defer different rays. The 12 IDs are specific to
the archived replay. Aggregate counts alone cannot establish which
rays an earlier run deferred. Neither these data nor the live test
qualify hardware timing or automatic routing.

### G07 fixed launch comparison

On Linux and macOS, the G06 CPU hits for launch 1036441 differed by four binary64
steps in x and one in y. Both placed the ray about 20.04 nm outside S10.
The old logs recorded an ID and hit position. They cannot tell us if
the two CPU tracers received the same input bits.

Run this comparison from `prototypes/gpu` with the locked cache and
Python 3.9 or newer. It exercises the CPU even on a machine without an
adapter. Use a fresh log for each host.

```sh
log=$(mktemp)
cargo test --locked --offline -- --exact tests::replay_inputs --show-output > "$log" &&
  python3 retry_inputs.py "$log"
grep '^G07-angle 1036441 ' "$log"
python3 -m unittest test_retry_inputs
```

For each of the 12 G06 IDs the tracer takes two inputs. The first
comes from the host's full 1,024 × 1,024 pupil. The second comes from
the [fixed Linux launches](g07-launches.txt), generated with
`retry_reference.launch` and checked against the Rust generator.
Each line contains the decimal ID followed by x, y, z in metres and
the three unnormalised direction components. Every floating-point
value is a 16-digit hexadecimal binary64 word, most significant bit
first. The log also records all ten interfaces, outcomes and S10
hit positions. `G07-angle` recomputes the cosine and raw x separately
to aid diagnosis. The launch row contains the actual sampled x.

The [checker](retry_inputs.py) requires exact prescription and fixed
input bits. The nominal sample check allows 10⁻¹⁷ m per position
component and 10⁻¹⁶ per direction component for platform rounding.
Launch z, direction x and direction z must match exactly. For each
recorded input the independent 70- and 100-digit calculations must
agree within 10⁻⁶⁵ m. Both CPU results must have the predicted status
and agree with their own reference within 10⁻¹⁶ m per coordinate.
Identical inputs on one host must give identical hits. Use
`python3 retry_inputs.py linux.log mac.log` to check two saved logs
and list every S10 hit whose bits differ. Inspect the fixed rows
separately from native differences. Differences within the physical
tolerance still appear in the report.

#### What changed at launch 1036441

Recheck the saved [Linux](g07-linux.txt) and [macOS](g07-macos.txt)
records offline with `python3 retry_inputs.py g07-linux.txt g07-macos.txt`.
They contain the tagged rows from the
[Linux](https://github.com/david-hoffman/meridian-optics/actions/runs/50635773336/job/156244550233)
and [Apple Silicon](https://github.com/david-hoffman/meridian-optics/actions/runs/50635773336/job/156244550659)
jobs at `e1d9de1`, with the CI timestamps removed.

Only one of the 72 native launch components differed. All 40 surface
fields matched. Here are the differing words for that sample.

| Quantity | Linux | macOS | Linux minus Mac in binary64 steps |
| --- | --- | --- | ---: |
| Separately evaluated cosine | `3fe2e780e3e8ea17` | `3fe2e780e3e8ea16` | 1 |
| Native launch x (m) | `3f680faeabbae12b` | `3f680faeabbae129` | 2 |
| Native S10 x (m) | `3f5d1996fab979ce` | `3f5d1996fab979ca` | 4 |
| Native S10 y (m) | `3f6d5c56ca6f0706` | `3f6d5c56ca6f0705` | 1 |

Using the fixed launch on the Mac reproduced the Linux hit exactly.
All 36 fixed hit components matched across hosts. The largest error
against the independent trace over both sets was 3.16 × 10⁻¹⁸ m.
Both native launches clipped at S10, 20.039876 nm outside the aperture.
For this pair the difference arose before tracing. The separately
evaluated cosine is consistent with the x offset. It cannot identify
the math library operation used by an earlier build. Other hosts
may differ, including in which launches a GPU defers.

### Outstanding hardware evidence

Repeat both device commands on physical Vulkan and Metal machines, then run
`cargo run --release --locked --offline -- --benchmark` on each. This
requires an integrated or discrete adapter and excludes known software and
virtual device labels. `native_candidate` is a heuristic. Confirm the
physical hardware independently and record driver version, OS, build,
memory and power settings. No software or VM run can qualify a GPU.

The benchmark records initialization including compilation and the sentinel,
then the first batch per case and median and p95 over 30 warm batches.
The first batch uploads a fresh revision using the shared pipeline.
Per-batch wall time covers packing, upload, queue, compute, download, checks
of the wire records, retries and CPU reduction. Reference generation and
parity comparisons are outside the timer. Compare against the fastest
[G01 CPU path](../../docs/benchmarks.md) on each host. A 2× warm p95
speedup and all other gates are required before considering automatic
routing. This probe has no routing code.

## Numerical and transport limits

* The validated model has 1–32 centered surfaces, absolute vertex positions
  within 16,384 m, gaps 1 µm–2 m, clear radii 1 µm–1 m and absolute
  spherical radii 1 µm–10⁹ m. The incident medium starts at index 1.
  Adjacent index ratios must be 0.25–4, preserving inequality to 1
  in f32. Other prescriptions run on CPU.
* The host subtracts vertices and normalizes directions in f64 before
  rounding. The shader advances in vertex-local coordinates, solves the
  curvature-scaled sphere quadratic near closest approach, chooses the
  incident cap and applies vector Snell transmission. Launch coordinates
  outside ±2 m from the first vertex, invalid inputs, small longitudinal
  direction cosines, unstable intersections, near-rim clipping, severe
  cancellation and near-critical angles defer to CPU. The guards are
  empirical. The upload bounds alone give no general accuracy guarantee.
* Protocol 1 uses 16-byte lanes. The uniform contains ray and interface
  counts, dispatch nonce and version. Each 32-byte interface holds a gap,
  signed curvature, aperture radius, index ratio and a plane or sphere tag.
  Each 64-byte ray holds position, direction, split u64 ID, zero-based
  terminal surface, status and a four-word stamp for version, nonce, local
  slot and completion. Status 1 means transmission, 2–5 mean miss, clipping,
  total internal reflection or nonforward exit, and 10–14 request retries.
  The host rejects bad counts, stamps, IDs, statuses and invalid exit states.
* A 67-slot round trip checks layout before the first request. The probe
  reuses three 1 MiB ray buffers, a 1 KiB surface buffer, a 16-byte uniform
  and the pipeline. It refreshes surfaces when revision or packed data
  changes. Each chunk has at most 16,384 rays. Workgroups have 64 lanes
  with a bounds check. An asynchronous map callback is polled synchronously
  by this headless worker, with separate 20-second poll and callback limits.
  Cancellation or superseded revisions discard the result at a chunk
  boundary. Unsupported capabilities, reported device errors and malformed
  readback discard the batch and rerun on CPU. The tests cover invalid WGSL,
  logical device destruction, incomplete workgroups, stale jobs, cancellation
  and simulated faults. Physical device removal and actual memory exhaustion
  remain untested.

## Dependency rights

The probe is MIT source for development only. Its separate [lockfile](Cargo.lock)
pins the registry sources and checksums. [licenses.tsv](licenses.tsv) records
the locked Cargo metadata and top-level notice filenames for 61 Linux x86-64
and 72 Apple Silicon macOS external packages, 73 distinct versions including
build dependencies. Regenerate with `python3 inventory.py` after fetching.
The platform drivers and Chromium are supplied by the host.

Where permitted choose MIT, including legacy dual-license slash expressions.
Include Unicode-3.0 for unicode-ident. Preserve Apache-2.0 for codespan-reporting
and spirv, Zlib for both foldhash versions, ISC for libloading and CC0-1.0 for
hexf-parse. Preserve applicable copyrights and additional notices, including
cfg_aliases/NOTICES.md and unicode-width/COPYRIGHT.

This inventory cannot serve as a binary notices bundle. Before any
redistribution, gather upstream terms and credits for the packages marked
`-` (block, gpu-alloc, gpu-alloc-types, gpu-descriptor, gpu-descriptor-types,
hexf-parse, malloc_buf, profiling and spirv). Review nested notices and
platform runtimes and ship all required license texts. The
[main workspace notices](../../docs/third-party.md) cover a separate graph.
