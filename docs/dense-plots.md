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
detector table identity, requested range, viewport and transform. A focus edit creates a
different detector table even if the document revision repeats and the
worker reuses all exits. Pinning shares the existing table. The live cache
keeps a weak reference to avoid retaining obsolete tables. Selecting a
worker ID uses binary search on each ordered table. For arbitrary IDs in
the synchronous adapter, lookup falls back to a scan.

The [worker](worker.md) prepares the full table, physical grid, block bounds and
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

At U34, with both layers clipped, each
new transform projected up to 2,097,152 detector points to count offscreen
hits exactly and keep the first visible ray in each screen cell. The
physical overview alone cannot give those counts or identify a visible
ray when its representative falls just outside the viewport. U34 kept
the exact scan for this case.

## U37 · Clipped detector views

At more than 65,536 detector hits, the worker records a bounding
rectangle in µm for every 16 consecutive hits while constructing the
overview. The rectangle includes exact minima and maxima along each axis.
The worker copies each physical cell’s first hit into a contiguous array
in launch order. This avoids fetching widely scattered hits from the full
table when resizing a fitted view.
Pinning shares the table and its rectangles. The full table, sample
weights, RMS calculations and refocus logic are unchanged.

A clipped view starts with an empty screen grid and traverses blocks in
launch order. Both rectangle corners use the same monotone transform,
final f32 cast and inclusive 0.01-point allowance as individual marks.
Every hit in a wholly hidden block counts as outside. A wholly visible
block can be skipped when its columns lie in one 64-bit word and all
cells in its screen rectangle already have representatives. All other
blocks, including those straddling an edge, use the ordinary per-hit
tests. Repeated hits keep the first visible ID in each cell. An offscreen
selection stays in the table and has no highlight at the plot margin.

A fixed physical overview loses detail when magnified. An experimental
version using that overview reduced the initial singlet from 48,234 to
108 marks at ±2 µm. It was discarded. The block approach matched the
ordered positions and IDs of all 6,900,744 marks in an independent
full-scan comparison. The 170 cases used 1,048,576 rays each, the
initial and 48.625 mm gaps, 17 wide and tall viewport sizes, and limits
of ±0.005, 2, 5, 10 and 20 µm. Outside counts were identical. Native
X11 captures of the detector panel at ±2 and ±20 µm, with and without
a pinned layer, matched the original pixel for pixel.

At ±20 µm in a 488–506 by 253 point viewport, this visited 409,376
to 413,552 individual hits on the initial layer and 385,984 to 391,664
on the refocused layer. Each layer also projects the corners of 65,536
rectangles. In the worst case, an unstructured or finely dispersed
table still requires individual checks of every hit. A clipped resize
can still take longer than a frame.

### First measurements with bounds and the original overview indices

These in-process measurements use the same Rust 1.90 optimized harness
on the shared x86-64 Linux VM with logical CPU 2 affinity. Each row gives
the median across five processes. Within each process the test omits
four warmup frames and records 30 frames at widths from 1,280 through
1,298 points. The versions alternate which runs first in each pair.
The harness includes egui tessellation and excludes OS and GPU timing.

| Rays | Version | Pinned p50, ms | Pinned p95, ms | Pinned ±20 µm p50, ms | Pinned ±20 µm p95, ms |
| ---: | --- | ---: | ---: | ---: | ---: |
| 65,536 | U34 | 2.668 | 3.377 | 2.858 | 4.165 |
| 65,536 | U37 | 2.546 | 3.299 | 2.900 | 4.004 |
| 1,048,576 | U34 | 6.375 | 7.920 | 21.876 | 33.319 |
| 1,048,576 | U37 | 7.301 | 8.922 | 18.407 | 34.542 |

Clipped p50 improved in each million-ray pair. The p95 and full-view
figures show no corresponding gain. Host contention was substantial.
Individual million-ray clipped p95 values ranged from 24.049 to
188.273 ms before and 24.432 to 258.096 ms after. Submission through
collection medians were 708.834 and 1,437.077 ms, respectively. The
optical reports agreed for each sample size. These data are insufficient
to infer a change in end-to-end latency.

The bounds add 32 bytes per group of up to 16, or 2 MiB for
1,048,576 hits. The transient occupancy grid now uses at most 8 KiB.
Peak process RSS over the million-ray trials was 318,796 KiB before
and 320,348 KiB after. A separate ten-pair test measured just the worker
index construction after preparing the full table. Median time rose from
5.995 to 7.389 ms for the initial gap, and from 5.110 to 6.661 ms after
refocus. Both versions checked cancellation 256 times per million-ray
index, once every 4,096 hits. Smaller tables through 65,536 hits skip
index construction.

### Cache and boundary checks

Two adjacent range limits can select different sampling rules but give
the same rounded viewport transform. A regression uses 3 µm and its
previous representable value. Switching between a fitted and a clipped
view used to omit a visible ray on the clipped side. The cache key now
includes the requested range. A separate test covers an inclusive
boundary and the very next f32 point, a partial block and a selected
offscreen ray.

Independent checks of 377 cached frames visited 31,307,848 table entries,
including fractional viewports, adjacent limits and the 4,096 and 65,536
thresholds. Ordered marks, outside counts, meshes and nearest picks all
matched fresh scans. The clipped view still uses the original physical
coordinates for every marked sample.

### Integration repeat with the original overview indices

Six more alternating pairs used the release harness above on the U40
source at `472a345` and the candidate block index. Each process ran on
logical CPU 2. All twelve optical reports matched. These are medians
of the per-process p50 and p95 times, in milliseconds, with two
1,048,576-sample layers.

| View | U40 p50 | With blocks p50 | U40 p95 | With blocks p95 |
| --- | ---: | ---: | ---: | ---: |
| Pinned, fit both | 6.42 | 7.38 | 7.37 | 9.36 |
| Pinned, ±20 µm | 21.61 | 19.27 | 113.60 | 22.83 |

Clipped median time improved in all six pairs, at a cost of about 1 ms
on the fitted view. The fitted p95 reached 132.25 ms in one trial with
blocks, and clipped p95 ranged from 23.50 to 262.98 ms without them.
The two series disagree on tail latency. They do not establish a
consistent improvement at p95 or an interactive frame-rate guarantee.

### Final implementation with contiguous overview hits

Copying each representative's ID and coordinates into the overview removes
scattered table lookups. The same area and edge rules still determine
the representatives. The 377-frame comparison against the original
index-based implementation passed again after this change.

The [individual runs](dense-resize.csv) cover all six orderings of the
three versions. Each uses the same release dependencies, logical CPU 2,
pupil and 30-frame measurements as the integration repeat. The two earlier
versions used Cargo release builds. The final executable used rustc with
optimization level 3 and the same locked dependencies. Times below are
medians of the six process results in milliseconds.

| Implementation | Fitted p50 | Fitted p95 | Clipped p50 | Clipped p95 |
| --- | ---: | ---: | ---: | ---: |
| U40 | 9.24 | 28.02 | 30.12 | 52.03 |
| Bounds with original indices | 9.46 | 12.10 | 24.12 | 39.62 |
| Bounds with contiguous hits | 3.34 | 5.96 | 22.50 | 43.16 |

All 18 printed optical reports matched. Full-view medians improved in
every round. Worker completion and p95 varied substantially across runs.
The CSV includes the shared cgroup's throttled time during each process.
Those figures also include other activity. No run measured physical
display latency.

On these 64-bit builds, each of the two distinct million-hit tables
used 51,836 representative hits. The allocated capacity of 65,536 entries
takes 1.5 MiB at 24 bytes per hit, replacing 0.5 MiB of indices. Together
with the 2 MiB of block bounds, this adds at most 3 MiB per distinct full
table over U40. An initial pin shares the current table. After refocus
two distinct tables can coexist. The worker uses 64 KiB of temporary
occupancy storage. The UI uses up to 8 KiB for its screen grid.

## U85 · Preparing two clipped layers

When the live and pinned spot diagrams both need a new clipped projection
and each has at least 262,144 hits, Meridian can prepare the pin on a
second CPU thread. The calling thread prepares the live view. The helper
only reads an immutable detector table and builds its own grid, marks
and mesh. Both scans finish before painting, so the drawing order,
pointer selection and first launch in each cell stay the same. Each scan
keeps the [U37 edge rules](#u37--clipped-detector-views).

A cache hit on either layer, an unpinned view, a fitted layer or a smaller
table skips the helper. With one available CPU, an unknown CPU count or
a failed thread launch the work stays on the calling thread. This is a
synchronous redraw. It adds no queue and changes no optical calculation.

### Paired measurements

The [raw results](paired-resize.csv) compare the release test built at
`08239f5` with U85 on Debian 13 x86-64. Each pair runs both builds in
separate processes. The first build alternates within each series.
Use the [timing procedure](#reproduce-the-timing) with
`PUPIL_SIDE=256`, `512` and `1024`. Run the test executable with
`taskset -c 2,3` for the two-CPU runs and `taskset -c 2` for the
single-CPU control. CPU affinity limits scheduling to these logical
CPUs on this shared host. The test includes layout and tessellation
but excludes presentation and display latency.

Each table entry gives the median of the per-process measurements in
milliseconds at a ±20 µm range, with both RMS circles present.

| CPUs | Rays per layer | Pairs | Earlier p50 | U85 p50 | Earlier p95 | U85 p95 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 65,536 | 3 | 2.867 | 2.877 | 5.953 | 4.882 |
| 2 | 262,144 | 4 | 8.892 | 5.816 | 12.500 | 7.731 |
| 2 | 1,048,576 | 6 | 18.146 | 11.770 | 20.603 | 12.678 |
| 1 | 1,048,576 | 9 | 17.812 | 17.318 | 20.041 | 20.768 |

The two-CPU p50 decreased in all ten pairs above the threshold or at
it. The first three single-CPU pairs suggested a slowdown, so we ran
six more. The direction changed. The table includes all nine pairs.
The small workload and single-CPU runs use serial projection in both
builds. Individual p95 measurements reached 101.295 ms. These data
cannot establish a frame deadline. Each pair printed identical optical
results. Fitted timings are in the CSV.

### Linux window check

The optional check needs the [X11 dependencies](../prototypes/workbench/README.md)
and enough memory for two million-ray results. From `prototypes/workbench`
run the following commands.

```sh
cargo build --release --offline --locked
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py \
  --binary target/release/meridian-workbench --dense-pair-only
```

Start at best focus, lock the scale, undo, pin the original and set
the rear gap to 49.375 mm. The pinned RMS remains 39.263 µm and the
new RMS is 54.237 µm. At 1280 × 820, 1298 × 820 and 1140 × 780 the
two layers together had 834,426, 821,842 and 882,782 offscreen hits.
Returning to the original size restored the first count. Clicking
near the centre selected ray 4110 at (−1.4672, −0.1263) µm.
All five Linux window captures matched the serial version pixel for
pixel. At U85 the sidebar placed a combined offscreen count next
to the current layer's received count. [U86](linked-views.md#u86--which-hits-are-outside-the-view)
separates them. The current replay checks the two counts, a second
gap of 52 mm, the compact Plots tab and Unpin.

## U01 · December repeat on a shared Linux host

On Debian 13 x86-64 the [timing procedure](#reproduce-the-timing)
ran at `5ca5459` with the locked release profile. The machine reported
a Xeon Platinum 8573C with five logical CPUs available to this process
and a cgroup quota of four CPUs. Each of the [twelve runs](dense-december.csv)
used a new process. The first six used the default affinity in the
order 256, 1024, 1024, 256, 256, 1024 samples per side. The last six
used 1024 per side with `taskset -c` masks 2, then 2 and 3 together,
both together again, 2, 2, then both.

Each entry below is the median of three process p50 or p95 values,
in milliseconds, for resizing the view with a pinned spot. The
clipped view uses ±20 µm. Each process measured 30 frames after
four warmups. The CSV also records pointer, selection and fixed-size
pinning timings. The cgroup throttled time counter did not advance
during any measured process.

| Rays per layer | Logical CPUs | Fitted p50 / p95 | Clipped p50 / p95 | Clipped p95 range |
| ---: | --- | ---: | ---: | ---: |
| 65,536 | 0–4 | 3.682 / 5.165 | 3.930 / 5.040 | 4.237–9.106 |
| 1,048,576 | 0–4 | 3.566 / 4.177 | 16.202 / 48.722 | 38.823–113.505 |
| 1,048,576 | 2 | 3.587 / 4.926 | 22.157 / 26.047 | 24.513–26.857 |
| 1,048,576 | 2 and 3 | 3.425 / 4.617 | 13.396 / 21.456 | 16.420–24.635 |

The printed optical results agreed exactly within each pupil size.
All nine million-ray runs had 1,048,576 transmissions and 13.108421 µm
RMS at the 48.625 mm gap. At that size, every clipped p95 under the
default affinity exceeded 33 ms. Restricting placement narrowed the
range in these trials. The runs were sequential on a shared host,
so they do not isolate a cause or justify changing CPU affinity.
The timing includes egui layout and tessellation. Input, native
presentation, device execution and physical display latency remain
unmeasured here.

The [U136 workflow](path-entry.md#u136--an-object-disappears-during-a-redraw)
separately checks an X11 window with 1,048,576 rays per layer.
Keep that count and the 128 rays in the [200-row prescription](long-prescription.md)
distinct when repeating the physical desktop walkthrough.
