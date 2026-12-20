# Compute backends and the GPU decision

The double-precision CPU tracer is the reference for every platform,
including scientific analysis and exports. The [G01 benchmark](benchmarks.md)
compares scalar and four-lane paths with one or four workers. Its two
workloads and CPU reduction define the measurement boundary for G02.
The first candidate for GPU acceleration is a large interactive spot
diagram for sequential plane and spherical surfaces. A preview must be
visibly identified and easy to recompute on CPU. No hardware or workload
is currently qualified for automatic GPU routing.

## Current device evidence

The [G02 prototype and reproduction guide](../prototypes/gpu/README.md)
use the G01 corpus with a separate wgpu workspace. Both Chromium
SwiftShader and Mesa lavapipe 25.0.7 on Linux produced the same reported
error statistics on the eight corpus rows. Each run compared 2,236,928
ordered rays against the CPU. Twelve rays were deferred for aperture
uncertainty. IDs, outcomes and terminal surfaces agreed after retries.
These software Vulkan implementations exercise the upload layout,
shader and fallback path. They cannot establish hardware accuracy,
hardware throughput or a routing threshold.

The [hosted Metal sweep](../prototypes/gpu/README.md#g05-hosted-metal-results)
on the Apple Paravirtual device also matched the CPU statuses on all
2,236,928 launches. Twelve rays in the largest three-doublet batch
required CPU retracing after the shader’s aperture guard. Maximum detector displacement
was 0.003120249 µm for the singlet and 0.006850957 µm for the longer
train. The second value is diagnostic. This was a debug build on a
virtual device. Its elapsed times cannot inform routing.

The [guarded-ray replay](../prototypes/gpu/README.md#g06-replay-of-guarded-launches)
identifies the input, guard surface and CPU decision for individual
retries. In two software Vulkan runs the scalar reference transmitted
six rays and clipped six on the last face. The independent check
places them about 20 to 37 nm from the aperture edge.
The [fixed launch comparison](../prototypes/gpu/README.md#g07-fixed-launch-comparison)
records the binary64 inputs and checks each CPU hit again with a
common set of rays. In the archived Linux and Mac pair the sampled
x coordinate of launch 1036441 differed by two binary64 steps.
All 36 S10 coordinates matched exactly with fixed inputs.

Keep automatic routing disabled. Repeat the full numerical sweep and
matched CPU measurements on independently confirmed physical Metal and
Vulkan hosts. The [probe workflow](../.github/workflows/gpu.yml) requires
a small software Vulkan run on Linux and checks the full eight-row
[numerical sweep](../prototypes/gpu/README.md#hosted-metal-parity) on
hosted macOS when Metal is available. With no Metal adapter it requires
explicit CPU-only evidence for both smaller sizes in both scenes.
Neither hosted result establishes physical-device parity or timing.

## What crosses the backend boundary

One request traces a batch. The following contract can grow with the CPU
implementation, independently of the GUI toolkit.

1. Validate a prescription on the host and compile an immutable revision in
   metres, with light initially travelling along +z. Store surface type,
   geometry, aperture and material indices in flat tables. Evaluate dispersion
   once per material and wavelength in `f64`. Keep source surface IDs for errors.
2. Generate identical input samples for all backends, with stable ray IDs.
   Group by field and wavelength for coherent execution. Use parallel arrays
   for positions, directions and weights when profiling justifies them.
   Pass whole slices to a backend. Avoid virtual calls inside the surface loop.
3. Return one outcome per ray in input order, including termination reason
   and surface for misses, aperture clipping and total internal reflection.
   Keep full paths optional. Interactive layouts need paths for a few rays,
   while spot diagrams need terminal coordinates for many.
4. Initially reduce results on the CPU in stable ID order in `f64`. Report
   valid counts and rejected counts by reason. Attach the model revision,
   sampling parameters, actual backend, precision, and any fallback reason.
   Never display an old batch against a newer prescription.

## How to prototype the accelerator

Use an optional Rust `wgpu` backend with one WGSL invocation per ray, looping
over surfaces in order. Target native Vulkan on Linux and Metal on macOS.
Rendering a plot with the GPU and tracing rays with it are independent choices.
Keep the CPU and headless test builds free of window and GPU requirements.

- Build a separate, versioned upload layout. Use explicit `u32` tags and
  aligned lanes. A WGSL `vec3<f32>` has size 12 and alignment 16 bytes.
  Test offsets, array strides and a sentinel round-trip on the device.
- Check adapter features and binding, memory and dispatch limits. Chunk
  batches to bound peak memory and cancellation latency. Guard the final
  partial workgroup. Reuse buffers and pipelines across edits and invalidate
  uploaded tables on revision changes. Read back asynchronously.
- On unsupported geometry, missing compute support, device loss, allocation
  failure or invalid output, discard the batch and rerun on CPU with a visible
  reason. A cancelled job stops at a chunk boundary without a retry.

## Why the precision policy matters

Portable WGSL provides `f32` and optional `f16`. Metal lacks `double`.
`wgpu` documents its native `SHADER_F64` feature for SPIR-V on Vulkan.
It cannot serve as the common baseline. Around 1 m, adjacent `f32` values
above 1 m are about 119 nm apart. Subtracting two such path lengths can
lose a significant fraction of a visible wavelength. Keep optical path
differences, phase, wavefront analysis, optimization and tolerancing on
the reference path until each has its own error study.

For geometric previews, pack vertex-relative coordinates from `f64` values.
Bound the supported scale and surface count empirically. Guard divisions and
square roots before evaluation. WGSL runtime non-finites can be indeterminate,
so use explicit status codes. Flag uncertain branches near the rim, tangent
hits and the critical angle for CPU retracing using the original inputs.
Measure the cost of those retraces. Reject unqualified models by default.

## Release gates for a preview

| Gate | Evidence required |
| --- | --- |
| Correctness | Check analytic fixtures on CPU first. Compare identical rays on real Vulkan and Metal machines, including off-axis, nearly flat, grazing, clipped and critical cases. Verify IDs, status and terminating surface exactly after retries. Report raw disagreements and retry rates too. |
| Error budget | For the initial singlet preview, propose maximum transverse point error 0.1 µm and absolute RMS spot radius error 0.05 µm against CPU. Record maxima and percentiles, even on failure. Require a separate documented budget for each wider model range. |
| Robustness | Exercise no adapter, invalid shader, device loss, oversized requests, cancellation, stale edits and incomplete workgroups. Keep a CPU-only CI job. Repeat device tests when shaders, drivers or backend dependencies change. |
| Latency | Sweep 256, 4,096, 65,536 and 1,048,576 rays on a singlet and a longer lens train. Compare optimized single- and multicore CPU builds with cold and warm GPU runs. Record device, driver, OS, build, corpus, memory, and median and p95 over at least 30 warm runs. Include packing, transfers, queueing, compute, fallback and reduction. |

Enable automatic routing only for qualified hardware and workloads where
warm end-to-end p95 is at least 2× faster than the fastest CPU path at
equivalent output quality. Keep small jobs on CPU. If speed or parity falls
short, prioritize CPU SIMD and parallel batches. Consider a separate Vulkan
double-precision path only if measured user workloads justify maintaining it.

## Primary references

- [wgpu platform matrix](https://github.com/gfx-rs/wgpu#supported-platforms) and [native shader features](https://docs.rs/wgpu/31.0.1/wgpu/struct.Features.html#associatedconstant.SHADER_F64)
- [WGSL floating point types](https://www.w3.org/TR/WGSL/#floating-point-types), [buffer layout](https://www.w3.org/TR/WGSL/#alignment-and-size) and [evaluation rules](https://www.w3.org/TR/WGSL/#floating-point-evaluation)
- [Apple Metal Shading Language Specification](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf), §2.1, Scalar Data Types
