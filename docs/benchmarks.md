# G01 · CPU reference measurements

Use this [Rust benchmark](../crates/meridian-core/examples/benchmark.rs) to measure geometric tracing and CPU spot reduction on the same host that will run a GPU experiment. The scalar reference owns correctness. The four-lane implementation is confined to this benchmark and the two fixed workloads below. These measurements do not enable acceleration in the application.

## Reproduce on a quiet machine

Use the pinned toolchain and lockfile. Record the Git revision, OS, physical CPU, CPU quota, power mode and competing load. Native compilation is for this one machine. Rebuild for each target.

```sh
rustc -Vv
export RUSTFLAGS="-C target-cpu=native"
cargo test --release --locked -p meridian-core --example benchmark
cargo build --release --locked -p meridian-core --example benchmark
target/release/examples/benchmark --check --threads 4
MERIDIAN_RAW_TIMES=1 target/release/examples/benchmark --threads 4 --runs 30 > summary.csv 2> warm.log
```

Choose a worker count no larger than the system's reported parallelism or 32. The default is the smaller of four and that limit. With one worker only the two serial variants run. The optional `--check` pass validates the complete matrix without emitting timings. Timed runs require an optimized build and 30–10,000 warm samples per cell. Check the exit status before accepting an output file. A mismatch terminates the run. Each raw `sample` line contains workload, ray count, path, thread count, warm round, trace nanoseconds and total nanoseconds.

## Workloads

Both [corpora](../crates/meridian-core/examples/benchmark/corpus.rs) use a 5 mm radius, uniform-area disk at z = −1 mm with equal numbers of annuli and azimuths. Side counts of 16, 64, 256 and 1,024 give the four requested ray counts. The same launch arrays and weights feed every variant. IDs are zero-based in annulus-major order.

* **Singlet** uses the [two-sphere constant-index reference](optics.md) on axis at the paraxial detector gap 2.9/59 m. All rays should transmit. The angular and radial resolutions both change with ray count.
* **Three doublets** starts with the 5 mm plane stop from the [I03 comparison](achromat.md). Repeat the three powered surfaces at 12 mm pitch for ten interfaces including the stop. Select the d line at 293 K. Use incident slope tan(3°) toward +y and shift launch y by launch z times that slope so the incident disk is centered at the stop. Set the last clear radius to 4 mm to exercise partial vignetting. The detector sits 25 mm beyond the last vertex. This synthetic stress case deliberately includes clipping. Its spot size is unrelated to the standalone I03 doublet.

## Paths and verification

1. The scalar path calls `System::trace`. The parallel variant builds one scoped thread per contiguous chunk and reassembles results in launch order. Thread creation, scheduling, joins, output allocation and ordered concatenation count toward latency.
2. The [packet path](../crates/meridian-core/examples/benchmark/packets.rs) traces the first surface through the same scalar kernel. It transposes subsequent states into four lanes of binary64 arithmetic. Each lane solves the same shifted spherical quadratic and vector Snell equations as [D03](batch.md). Dot product order and explicit fused operations match the reference. LLVM can vectorize the lane arithmetic without unsafe code or a SIMD dependency. Confirm actual instructions on each host. A packet label alone does not establish vectorization.
3. A packet retries all its rays through the original scalar system on an incomplete group, first-surface failure, axial ray, unsupported interface, equal index or ambiguous branch. The accelerated branch requires negative quadratic b, discriminant and transmitted squared cosine above 1e−6, travel above 1 nm, local z/R below 0.99, radial height strictly below 0.999999 of the clear radius and outgoing axial cosine above 0.1. These conservative cutoffs limit the benchmark's fast path. In these compact lenses the pre-shift distances are millimetres, the smallest absolute powered radius exceeds 40 mm and the D07 grazing bound is far below 1e−6. The absolute guards cannot replace the relative D07 test for arbitrary geometry or long launch distances. A retry count includes valid neighbors in the same group.
4. Reduce every result with `spot::analyze` on a single thread in stable order. Include centering, RMS and refocus. An independent scalar call for each workload and size supplies the reference array. After **every** call compare result lengths, IDs, order, first-failure reasons and surface indices, transmitted positions and directions bit for bit, empty paths and equal spot analysis. The Rust unit fixtures also cover invalid launches, clips, misses and uneven tails. This checks computational parity. The [independent optical fixtures](validation.md) establish separate accuracy evidence.

The 256-ray tests also check a separate 60-decimal-digit vector calculation. The expected RMS radii about the centroid are 39.223889459667 µm for the singlet and 206.635967789291 µm for the train, with an absolute tolerance of 1e−12 m. Expect all 256 to transmit for the singlet and 252 to transmit for the train. The remaining four must clip at surface index 9. Independent review found maximum coordinate and direction component discrepancies of 6.23e−18 m and 1.95e−16 on these two fixtures.

## Reading the numbers

The measured boundary starts with compiled tables, launch coordinates and weights already in host memory. Trace time ends with ordered terminal states. Total time includes the CPU reduction. Model compilation, pupil generation, plotting, file operations, verification and returning the result buffers to the allocator are outside the timer. A future GPU measurement must include all additional packing, transfer, dispatch, readback, CPU retry and reduction time over this same boundary.

Each variant runs once before the warm rounds. `first_ms` measures that first call after reference generation. It does not measure cold process startup. Warm rounds rotate the starting variant. Latencies use the middle observation or mean of the two middle observations for the median and nearest rank ⌈0.95 N⌉ for p95. Throughput is launched rays divided by median seconds. Report both trace and total latency because the reduction can change the preferred path. Use **total p95** for the [GPU gate](compute.md).

`peak_payload_bound_bytes` accounts for the model, launches, weights, outputs, an additional output array during parallel assembly and at most four retry records per packet worker. It is an upper bound on these logical buffers only. The harness keeps a separate reference output for comparison. Thread stacks, run history, allocator overhead, code, libraries and retained pages are outside this model. Process RSS below includes the verification overhead.

## Linux measurement · 15 December 2026

On this machine the lowest measured total p95 for the million-ray workload came from four packet workers. At the smallest size a single packet worker was faster. For the large singlet the four-worker scalar and packet p95 values were within 1 ms of each other. Do not infer a stable routing threshold from these timings.

[All 32 summaries](benchmarks/linux-x86_64-summary.csv) · [960 warm samples](benchmarks/linux-x86_64-samples.csv) · [Process memory samples](benchmarks/linux-x86_64-rss.csv)

Each row selects the CPU variant with the lowest total p95 among the four tested. Throughput uses total median time in millions of launched rays per second. The final column illustrates the 2× speed requirement if a device were tested on this host. **No GPU was measured here.** Repeat CPU measurements on the same hardware as each proposed device, with matched inputs and output quality.

| Workload | Rays | Path × workers | Median ms | p95 ms | Mray/s | Half p95 ms |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| Singlet | 256 | packet4 × 1 | 0.052 | 0.096 | 4.889 | 0.048 |
| Singlet | 4,096 | packet4 × 1 | 0.640 | 0.812 | 6.405 | 0.406 |
| Singlet | 65,536 | packet4 × 4 | 9.009 | 17.471 | 7.275 | 8.736 |
| Singlet | 1,048,576 | packet4 × 4 | 130.136 | 224.965 | 8.058 | 112.483 |
| Three doublets | 256 | packet4 × 1 | 0.104 | 0.180 | 2.463 | 0.090 |
| Three doublets | 4,096 | packet4 × 4 | 0.750 | 1.055 | 5.459 | 0.528 |
| Three doublets | 65,536 | packet4 × 4 | 10.678 | 28.569 | 6.137 | 14.285 |
| Three doublets | 1,048,576 | packet4 × 4 | 184.145 | 244.189 | 5.694 | 122.095 |

All 32 cells completed 30 warm calls and one initial call with exact per-ray parity. At 1,048,576 rays the singlet transmitted all samples without a packet retry. The three-doublet train transmitted 1,031,422 and retraced 17,500 samples in the packet variants. Scalar single-thread total p95 was 457.496 ms and 1,655.405 ms respectively. The singlet's measured scalar four-worker total p95 of 225.738 ms is close to the packet result. No run was discarded.

### Host and limitations

* Debian 13 x86-64, Linux 6.18.64, virtualized AMD EPYC 9V74, 16 GiB memory limit. The cgroup allowed 400 ms per 100 ms period, giving four CPUs of aggregate quota. Used one and four workers with native release compilation on Rust 1.90.0 (1159e78c4), LLVM 20.1.8. The run lasted 122.35 s. The machine was shared with development processes. CPU affinity, frequency, thermal state and other tenants were uncontrolled. The cgroup recorded throttling in 24 of 1,224 periods during the run. Treat tail latencies as preliminary.
* The singlet and train each used 64 MiB for a million launches plus weights and 88 MiB for results at the largest size. Four-worker payload bounds were about 240 MiB. The verifier retained another 88 MiB reference. A parent process read the child's Linux `/proc/PID/status` VmRSS about every 100 ms. Nearest-rank p95 across all 1,213 samples was **344,620 KiB**. This describes the entire run, weighted by elapsed time. Linux reported a slightly different high-water estimate of 344,432 KiB through `getrusage(RUSAGE_CHILDREN)`. The counters have different accounting and sampling behavior. Neither value is a per-variant peak or an application memory guarantee.
* Disassembly of `benchmark::packets::step` in the measured executable showed packed FP64 `vmulpd`, `vdivpd`, `vsqrtpd` and fused multiply-adds using YMM and ZMM registers. To inspect a Linux build, run `objdump -dC target/release/examples/benchmark` and find that symbol. The architecture and compiler decide actual vector width. Apple silicon performance remains unmeasured.
* The release executable SHA-256 was `0247d8cb65516970b7634d351ee3563aac9f635f2cea3822e56f76b6919552d1`. The run used the I03 working tree and an isolated Cargo target directory. After measurement, the unchanged case constructor and constants moved into the shared corpus module for G02. The results describe the measured binary. Rebuild and remeasure for decisions on other revisions.

## W17 · Ordinary trace cost

[Four sets of 16 summaries](benchmarks/w17-linux-x86_64-summary.csv)
compare ordinary tracing before and after the addition of optional
[optical lengths](optics.md#w17--optical-length-to-the-detector).
Neither run mode requested lengths. The benchmark checks every result
against the scalar reference in the same build. Transmission, retry
counts and reported RMS also matched between builds in all 16 cells.

Use Rust 1.90.0 with the default release target and no extra Rust flags.
Build the example as above at `927ecb0` and `f5d1b12`. The intervening
I23 change left the core untouched. Run each with `--threads 2 --check`
for scalar, parallel and packet parity. For timing, run the new, old,
old and new executables in that order with `--threads 1 --runs 30`.
The CSV records all four timing summaries. Individual round times were
not collected in this experiment.

| 1,048,576 rays | Pair 1, old → new trace median (ms) | Pair 2, old → new trace median (ms) |
| --- | ---: | ---: |
| Singlet, scalar | 322.552 → 327.437 | 321.351 → 333.765 |
| Singlet, packet | 201.789 → 213.778 | 199.077 → 227.636 |
| Three doublets, scalar | 1617.953 → 1590.485 | 1627.952 → 1576.293 |
| Three doublets, packet | 505.252 → 508.929 | 498.263 → 503.000 |

The scalar singlet took 1.5–3.9% longer. The packet singlet took
5.9–14.3% longer with zero retries. Both paths still use the scalar
kernel for the first surface. The doublet medians changed by at most
3.2% at this size. These timings measure the whole trace and do not
isolate a cause. The shared Linux 6.18.64 x86-64 guest reported an
AMD EPYC 9V74 and four CPUs of quota. Frequency, scheduling and
competing load were uncontrolled. Remeasure on dedicated hosts before
drawing conclusions about latency or GPU routing.

Release executable SHA-256 values, in baseline and W17 order, were
`b3555547fff5b2d2baa5a98599dc9a6c01f23c44893ec3da10077ce2e14ebea0`
and `8e9897ee9689095c798588f93dc234f3fcb693193e1a2c66dca93ca4c7f512a1`.
