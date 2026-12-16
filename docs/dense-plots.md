# U26 · Dense spot rendering

**Sampled** indicates that the current or pinned layer groups nearby
detector hits. **Details** reports the mark count and the number of hits
outside the chart separately for each layer. The table retains every
transmitted coordinate and rejected sample in launch order. Select a row
to trace its ray and highlight its actual detector position within the
visible range, even if it was omitted from the sampled layer. The plot
uses the full detector extent for calibration. RMS, centroid, throughput,
best focus and rejection counts use the complete CPU result.

A plot with at most 4,096 hits draws all of them. For larger plots, the
renderer takes the first actual ray in each occupied screen cell, up to
256 × 256 cells per layer. Above 65,536 hits a preliminary 256 × 256 grid
in detector coordinates keeps full-range resizes bounded. A cell displays
its representative at that ray's original coordinates. Marks show
coverage and carry no density weights.

The renderer caches the projected mesh and pickable marks by immutable
detector table identity, viewport and transform. A focus edit creates a
different detector table even if the document revision repeats and the
worker reuses all exits. Pinning shares the existing table. The live cache
keeps a weak reference to avoid retaining obsolete tables. Selecting a
worker ID uses binary search on each ordered table. For arbitrary IDs in
the synchronous adapter, lookup falls back to a scan.

The [worker](worker.md) prepares the full table, physical grid and
through-focus fit before publishing a matching display. Pinning shares
the grid along with the table. The UI still counts every offscreen hit
when a clipped transform changes. The screen mesh and pointer search use
at most 65,536 representative marks per layer.

## Reproduce the timing

From `prototypes/workbench` run the ignored release test in a separate
process for each pupil size.

```sh
for side in 256 1024
do
  PUPIL_SIDE=$side cargo test --release --offline --locked dense_response_time \
    -- --ignored --nocapture --test-threads=1
done
```

The same test harness ran against commit `b7103e1` and the U26 changes.
It loads the example singlet with equal ring and azimuth counts, paints
a 1280 × 820 egui viewport and tessellates the entire frame. Each case
uses four warmup frames and 30 timed frames. The median averages positions
15 and 16 and the nearest-rank p95 uses position 29. Hover moves across
the detector centre. Selected keeps the final launch ID selected. Pinned
retains the starting image and moves the detector to a gap of 48.625 mm.
Resize varies the viewport width between 1280 and 1298 points.
The additional clipped resize series locks the plot at ±20 µm with
the same two layers and repeats those widths.

These Linux measurements include egui event handling, layout, painting,
tessellation and disposal of the output primitives. They exclude native
window events, graphics uploads and display latency. They ran on Rust
1.90.0 on a shared Debian 13 x86-64 virtual machine with a four-CPU quota.
The test executables were built with `rustc --test -O` against the same
locked release dependencies. The baseline ran first. The cgroup recorded
no throttling during either timed run. Host contention and scheduling were
uncontrolled.

| Transmitted rays | Interaction | Before median / p95, ms | U26 median / p95, ms |
| ---: | --- | ---: | ---: |
| 65,536 | Pointer away | 2.247 / 2.638 | 1.845 / 2.176 |
| 65,536 | Hover | 2.799 / 6.695 | 1.621 / 1.855 |
| 65,536 | Selected | 3.043 / 4.567 | 1.532 / 1.926 |
| 65,536 | Pinned | 2.167 / 2.575 | 0.456 / 0.674 |
| 65,536 | Pinned resize | 2.123 / 3.029 | 2.649 / 5.429 |
| 1,048,576 | Pointer away | 10.547 / 15.068 | 2.216 / 2.855 |
| 1,048,576 | Hover | 19.491 / 45.811 | 2.646 / 3.065 |
| 1,048,576 | Selected | 20.793 / 27.917 | 0.679 / 0.750 |
| 1,048,576 | Pinned | 27.661 / 50.421 | 0.505 / 0.662 |
| 1,048,576 | Pinned resize | 19.305 / 23.878 | 5.359 / 6.145 |

Linux `ru_maxrss` for the test process at 65,536 rays went from 37,504 to
34,484 KiB and at 1,048,576 rays from 292,712 to 276,780 KiB. These totals
include the worker and both detector tables. The printed full-precision
fit data agreed at both sample sizes.

The million-ray first collection took 67.179 ms before and 122.251 ms
after the change. First paint took 54.821 and 65.070 ms respectively.
A reverse-order repeat restricted to one logical CPU measured collection
at 52.206 and 49.222 ms and median hover at 19.665 and 1.769 ms. The
repeat supports the improvement on frequent repaints. The first frame
and the smaller pinned resize still warrant profiling.

## U29 · Held detector controls

The desktop reserves the status and detector-control rows before laying
out the optical chart. It draws the target gap, thumb and status after
processing chart input. A continued drag can therefore use a single
layout pass. Beginning, releasing or cancelling an edit still permits
a second pass, as does undo. Continuous layout invalidation had caused
a performance warning to cover the document title in debug builds.

The egui regressions inspect the displayed target, chart revision and
thumb position on a moving detector. In a private X11 test, 100 slider
movements and 40 layout-handle movements no longer produced the red
debug overlay. Holding the control left the committed detector gap
unchanged. Recovery during a held drag preserved the last committed
48.625 mm with no transient text. Release produced a single commit.

See [native foreground timings](foreground.md) for separate end-to-end
measurements, the earlier stale-frame defect, cancellation checks, the
test machine and the commands for collecting fresh timings.

## Integrated U26 and U29 release check

A further Cargo release run with the shared accessibility fix measured
the following times on the same VM. Host contention remained uncontrolled.
The values below refer only to the in-process harness.

| Rays | UI collection, ms | First paint, ms | Hover median / p95, ms | Pinned median / p95, ms | Pinned resize median / p95, ms |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 65,536 | 3.117 | 17.403 | 0.540 / 0.610 | 0.558 / 0.853 | 4.369 / 10.917 |
| 1,048,576 | 47.173 | 68.547 | 0.455 / 0.564 | 0.763 / 0.837 | 9.013 / 136.894 |

The million-ray fitted gap was 48.62539974499012 mm and its centroid
RMS radius was 13.108391061705862 µm. These values depend on the pupil
sampling. Use the same sampling when comparing optical results.
[U34](https://github.com/david-hoffman/meridian-optics/issues/56)
tracks first-frame and resize costs. Repeated hover on a cached view
does not predict latency for either operation.

## U34 · Preparing the completed display

The original UI built the full table in `Bench::collect`. A diagnostic
million-ray run spent 114.640 ms of a 115.019 ms collection in that loop.
It validates each result against its launch, converts intercepts to µm,
updates bounds and preserves rejected rows. First paint separately spent
21.128 ms fitting the through-focus curve and 5.517 ms building the dense
overview. U34 moves these passes to the existing worker. It reuses the
fit only for identical exits, and each new detector table owns its grid.
Cancellation during preparation leaves the previous display intact. The
first paint still includes egui setup, text layout, mesh projection and
tessellation. Replacing a previous display can also free large buffers.

The figures below are medians in ms across five processes per build and
size, using the harness above. Each process ran on logical CPU 2 on the
same shared Linux VM. The baseline used U26/U29 with the additional
clipped resize case. Pairs alternated which version ran first. Resize
columns are medians of the five within-process medians.

| Rays | Version | Initial UI collection | First paint | Refocus UI collection | Refocus first paint | Pinned resize | Pinned clipped resize |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 65,536 | U26/U29 | 2.733 | 20.712 | 1.922 | 2.414 | 2.616 | 2.896 |
| 65,536 | U34 | 0.001 | 21.409 | 0.007 | 3.061 | 2.592 | 2.850 |
| 1,048,576 | U26/U29 | 57.018 | 64.245 | 80.391 | 11.717 | 6.800 | 23.759 |
| 1,048,576 | U34 | 0.002 | 43.901 | 1.394 | 3.013 | 7.145 | 23.125 |

Collection times cover the poll that installed the ready result. The
worker still performs the same calculations. The million-ray median from
submission through collection was 1,061.330 ms before and 906.605 ms
after, and the refocus medians were 269.786 and 290.565 ms. Host load
varied substantially. Three U34 million-ray processes overlapped cgroup
throttling. First paint ranged from 50.473 to 348.340 ms before and
20.300 to 128.304 ms after. These measurements support moving work off
the UI thread. They do not establish an end-to-end speedup. Peak RSS
across those processes was 317,904 KiB before and 317,392 KiB after.
The full printed optical reports matched for each sample size.

Clipped resize remains a separate cost. With both layers clipped, every
new transform projects up to 2,097,152 detector points to count offscreen
hits exactly and keep the first visible ray in each screen cell. The
physical overview alone cannot give those counts or identify a visible
ray when its representative falls just outside the viewport. The present
implementation keeps the exact scan for this case.
