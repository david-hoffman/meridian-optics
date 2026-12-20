# U26 and U27 · Linux foreground measurements

Tested the real native workbench in a private X11 session. The measurements include the OS, event loop, layout, CPU analysis when needed, egui painting, software OpenGL, X11 presentation and polling delay. This is a check for interactive regressions on one shared VM.

## Reproduce from a checkout

Use Linux with Python 3.10 or newer, Xvfb, xauth, xdotool, dbus-run-session, libX11, libXtst and software OpenGL. On Debian or Ubuntu the relevant desktop packages include `xvfb`, `xauth`, `xdotool`, `dbus-daemon`, `libx11-6`, `libxtst6`, `libgl1-mesa-dri` and `libxkbcommon-x11-0`. The optional script uses Python's standard library and the repository's grid PNG encoder. It adds no application dependencies.

From the checkout root, build the workbench with the pinned Rust toolchain and run a quick check. With Cargo dependencies already cached, the fetch step is optional.

```sh
cd prototypes/workbench
cargo fetch --locked
cargo build --release --offline --locked -j 3
python3 measure-x11.py --quick
```

Run the full sequence on a quiet machine using `python3 measure-x11.py`. Both modes print the fresh evidence directory and run 65,536 and 1,048,576 rays in turn. Pass `--rays 65536` or `--rays 1048576` for one size. The default binary is `target/release/meridian-workbench` or the corresponding release path under `CARGO_TARGET_DIR`.

To compare two revisions, keep both release binaries and use the **same** harness for both runs. In the following example, set the two environment variables to the paths of the preserved binaries. Choose new output directories under an existing parent.

```sh
python3 measure-x11.py --binary "$BASELINE_BINARY" --out target/foreground-before
python3 measure-x11.py --binary "$CANDIDATE_BINARY" --out target/foreground-after
```

The runner refuses existing output paths. It starts a private Xvfb display and D-Bus session per workload, with separate HOME, XDG and temporary directories. It checks that the window belongs to its test child before injecting input. Only copies of the synthetic example are opened. The child exits and the temporary profile is removed at the end of each run. The private evidence directory remains available for review.

## Evidence and measurement boundary

* The runner sets a 1560 × 980 Xvfb screen, 24-bit depth, scale factor 1 and software OpenGL. It expects a 1280 × 820 workbench at the screen origin, with the light theme and little-endian BGRX image storage. The pointer is parked outside the app. After a 720 ms startup pause the probe learns the initial CPU label's rendered pixels. A change in layout, theme or fonts may require recalibrating the probe. Review the PNGs.
* The fixture is a copy of `examples/singlet.json` with both `analysis.rings` and `analysis.azimuths` set to 256 or 1024. Use Ctrl+Alt+O to enter the fixture path. Time from Return to the first current result with the new count. The original run typed the absolute path. The portable script types the relative name `dense.json` in its private working directory.
* Time 10 theme changes with Ctrl+Alt+D, 320 ms idle between them. Watch one background pixel at (2,166). Then alternate Ctrl+Shift+F and Ctrl+Z three times, with 280 ms idle after each displayed response. Quick mode uses two toggles and one Best and Undo pair. Time one Insert click at (54,161) and Undo. If the tracing status appeared, repeat Insert and click Cancel at (200,803) as soon as the same status appears. After cancellation check that Ctrl+Shift+F leaves the old result untouched, then click Retry at (213,803).
* XTest synthesizes keyboard and pointer events. Start the monotonic timer immediately before dispatch, including a 10 ms mouse hold for clicks. Read the native window directly with XGetImage and sleep 3 ms between polls. Record the first footer image showing CPU · f64 and a changed revision/RMS/count after a commit. Compare rendered status and result regions separately by CRC32. Captures infer status from pixels, so confirm visible text in the saved footers. On cancellation the timer measures visible acknowledgement. Worker stop time may differ.
* Read row two at (25,249), size 275 × 40, before each edit. While polling, read this region immediately before the footer. Flag a possible unlabelled stale result if the grid changes while the old CPU status and old revision/RMS/count remain visible. The first and last matching polls bound the observed span. The two reads are sequential, so very short mismatches can be missed.
* `summary.json` records binary SHA-256, UTC bounds, system information, available Linux cgroup v2 counters, memory high-water marks and timings per population. Each population directory contains `dense.json`, the workbench log, full PNGs and `timings.json`. Each action's event list records elapsed milliseconds and the two footer checksums. The matching PNGs are named `footer-<status>-<result>.png`. A non-empty `stale_prior_ms` lists first observation, last observation and count. Inspect `mismatch-*` images before drawing conclusions.
* A Cancel value of `cancelled` means the old result was retained and Retry was tested. A value of `presented` means the new result appeared after the click. A run with no observed tracing interval reports `no visible opportunity`. The tool reports sampled mismatches for comparison with older binaries and imposes no timing threshold.
* The original host was Debian 13 x86-64, Linux 6.18.64, virtualized AMD EPYC 9V74, 16 GiB cgroup limit and four CPUs of aggregate quota. CPU frequency and host contention were uncontrolled. The sample sizes are exploratory, insufficient for release-grade percentile or hardware GPU claims. No physical monitor latency, Wayland or macOS measurement is implied.

## Results from 15 December 2026

All durations below are milliseconds. Theme is the median of 10 changes and the range. Best and Undo Best are medians and ranges across three trials per action. Each other entry is a single trial. Peak KiB is the app process VmHWM read from Linux after the trial. The baseline precedes the proposed version and the two runs are sequential. The loaded baseline rows retain earlier diagnostic runs with heavy build contention.

| Build | Rays | Open | Theme | Best | Undo Best | Insert | Undo Insert | Stale count / longest lower bound | Cancel / Retry | Peak KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| baseline | 65,536 | 184.2 | 34.9 (27.6–480.3) | 51.5 (51.2–69.2) | 58.7 (52.1–332.3) | 269.2 | 90.6 | 5 / 52.6 ms | No visible opportunity | 142504 |
| baseline | 1,048,576 | 1485.6 | 46.4 (42.2–334.0) | 334.0 (269.2–401.9) | 242.4 (234.0–565.5) | 1785.0 | 1978.1 | 6 / 35.4 ms | 644.3 / 1508.8 | 542072 |
| proposed | 65,536 | 199.7 | 26.6 (20.7–190.1) | 47.1 (46.9–123.4) | 71.7 (53.7–216.9) | 120.0 | 162.0 | 0 | Result arrived 45.6 ms after click | 140236 |
| proposed | 1,048,576 | 1860.4 | 27.2 (24.1–337.7) | 364.7 (296.3–1256.2) | 308.6 (304.1–885.9) | 1467.9 | 1240.1 | 0 | 72.0 / 1113.4 | 526920 |
| loaded baseline | 65,536 | 208.9 | 53.8 (30.9–294.9) | 261.7 (130.7–398.4) | 154.0 (122.5–162.2) | 347.7 | 186.1 | 6 / 93.1 ms | Result arrived 43.8 ms after click | 144028 |
| loaded baseline | 1,048,576 | 2200.6 | 142.7 (50.2–198.7) | 1752.1 (504.7–1780.9) | 867.2 (527.6–1172.8) | 1315.7 | 1085.3 | 6 / 133.5 ms | 167.3 / 1173.0 | 541676 |

The original release binary was built from b7103e19898e511219728ccd39b0aff81bae9b81. Its SHA-256 is `ba48e9dffb94f4b40fcdd0069fe7b4bb8d124648c923cb862c6d6cca6ab36883`. The proposed measurement includes the dense display patch in optics.rs and plots.rs and the U27 status synchronization patch in main.rs. Its SHA-256 is `c074fd9c79efae3418069388d135c93c08200bb6543ce3d17db49831650d5817`. Subsequent changes to the sampling labels, small-data display and system font fallback were outside this timed pair.

* The cgroup recorded throttling during 0 of 318 periods in the baseline, 48 of 335 periods in the proposed run and 302 of 418 periods during the earlier baseline diagnostics. The proposed run had 1.95 s of accumulated throttling. The earlier diagnostics had 21.66 s of accumulated throttling. Virtual CPU scheduling, competing builds, software rasterization, capture and event coalescing can all affect these small samples. The theme median improved, with high individual times in both builds. The proposed run showed slower Open and mixed edit times. These data do not establish a general speedup.
* At 65,536 rays the baseline insert's tracing state was too brief to observe in this trial. On the proposal the worker completed before the Cancel click took effect. At 1,048,576 rays both builds displayed the tracing and cancellation messages, retained the old revision and RMS, ignored Best while cancelled and restored the new result on Retry. For the proposal, the first tracing message appeared 76.25 ms after the second Insert. The Cancelled message appeared 72.00 ms after the Cancel request. That is visible acknowledgment latency.
* Across both proposed workloads, the 19 matching completed actions had identical sampled footer image checksums for CPU status, revision, RMS and count. This checks rendered rounded data only. The baseline exposed an unlabelled stale result on three Undos, Insert and Undo Insert in both workloads, plus the second Insert on the larger one. The proposed build showed zero sampled mismatches on the same actions.

## Follow-up check

The updated display labels, U27 fix and system font fallback were compiled together after the timed pair. A short repeat used two theme changes and one Best and Undo pair while other work could run on the machine. The build SHA-256 was `ad546368a73983547479bd3593e09a7efd609e0a268d19766bfd1a188dfbd787`. Both full-size screenshots visibly mark the detector view Sampled, alongside the full population count. RMS remained 39.263 µm at the original detector in both cases.

This time the real Cancel control took effect for both workloads. The click preceded the rendered Cancelled state by 32.02 ms at 65,536 rays and 54.78 ms at 1,048,576 rays. After checks that Best remained blocked, Retry produced current results in 91.00 ms and 912.66 ms. The first current result after Open took 86.94 ms and 1,235.95 ms. None of the monitored actions presented an observed stale CPU/grid mismatch. These are single functional trials with uncontrolled competing load.

Use `python3 measure-x11.py --quick` for the same short action sequence. The 3 ms polling sleep is a lower bound on the sampling interval. Longer observed intervals include OS scheduling, communication with X11 and screen capture.

## Integrated U26, U29 and U30

The full portable sequence produced this [summary](measurements/foreground/summary.json)
and event traces for [65,536](measurements/foreground/65536.json) and
[1,048,576](measurements/foreground/1048576.json) rays. Timings are in ms.
The cgroup recorded 646,648 µs of throttling over 17 of 327 periods.
The binary SHA-256 was `2a6eeb67815f2a117e77e6210d3f4693b46c80284a16f35b65f2862e38726dd9`.

| Rays | Open | Theme | Best | Undo Best | Insert | Undo Insert | Cancel / Retry | Peak KiB |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 65,536 | 156.89 | 24.37 (19.86–617.15) | 47.70 (45.79–82.83) | 44.32 (39.43–405.94) | 250.41 | 121.05 | 38.06 / 123.78 | 182936 |
| 1,048,576 | 1488.13 | 38.86 (29.21–158.37) | 284.14 (216.38–357.19) | 300.00 (250.07–533.91) | 999.65 | 1149.51 | 42.36 / 848.27 | 563528 |

The [million-ray image](screenshots/dense-spot.png) shows the sampling
label, complete population and 39.263 µm RMS radius. On both runs the
[Cancel command](screenshots/dense-cancel.png) retained the prior plot,
Best stayed disabled and Retry delivered a current result. No sampled
action showed an unlabelled old CPU status with an updated grid.
The 617 ms outlier in theme switching and the [in-process resize
results](dense-plots.md) warrant further measurements.

## U34 background preparation

The [follow-up summary](measurements/foreground/background.json) covers
the background worker and the U36 grid changes, before the U38 caret
change. The full 1,048,576-ray run on this loaded VM took 1,195.03 ms
to display the first result. Median Best took 523.72 ms and Undo took
459.91 ms. Cancel acknowledged in 50.58 ms and Retry took 1,347.43 ms.
Both workloads completed with zero sampled stale actions. Some of these
times were longer than in the earlier run. Shared load was uncontrolled.
The targeted improvement is the time required to collect a finished view
on the UI thread. In the [in-process test](dense-plots.md), that operation
took 0.002 ms at the million-ray size. First paint took 28.979 ms. Pinned
clipped resizing still took a median 25.071 ms and p95 33.735 ms.

## U102 · Switch the palette while a new lens is tracing

Run from the workbench directory with the same Linux dependencies and
release build as above.

```sh
python3 -B measure-x11.py --during-trace
```

This mode uses the 1,048,576-ray project. It first measures Insert
and Undo separately in dark and light mode. Each calibration must
show the tracing label with the previous result. It records the
rendered current and tracing labels for each palette and checks the
result metrics change after Insert and return after Undo.

The timed sequence starts with another **Insert**. Look for **Tracing**
and the preceding result, then send **Ctrl+Alt+D** twice. Require a
complete dark tracing frame before sending the second shortcut.
In each frame check the light or dark background at (2, 166) separately
from both footer regions. Time from shortcut dispatch through the
first full XGetImage read that confirms all three observations.
Encoding and writing PNGs occur later.

For each of the three trials inspect `busy-N-0.png`, `busy-N-1.png`
and `busy-N-2.png`. Lens revision should stay one ahead of plot
revision. Check the previous 39.263 µm RMS radius with all 1,048,576
rays, then 388.281 µm for the modified lens in `current-N.png` and
39.263 µm after Undo in `restored-N.png`. The automated comparison
uses the calibrated count and RMS pixels and requires the revision
region to change. Read the numeric labels in the frames. If the
machine is too fast to calibrate or the result arrives first, the
summary reports the missing observation. Only three pairs with
state `verified` demonstrate the whole sequence.

On Debian 13 x86-64 with software OpenGL, the [summary](measurements/foreground/during.json)
and [events](measurements/foreground/during-events.json) record three
complete trials on the release-profile executable at `81e96dd`.

| Lens revision | Previous plot | Dark, ms | Return to light, ms |
| ---: | ---: | ---: | ---: |
| 6 | 5 | 80.07 | 64.18 |
| 8 | 7 | 67.60 | 60.56 |
| 10 | 9 | 116.35 | 91.41 |

Each return to light reproduced the entire initial tracing footer
of that trial byte for byte. The machine was shared and X11 polling
and frame transfer contribute to these times. The sampled stale
counts in the summary cover the ordinary Open, calibration and Undo
actions only. This small run measures a visible response while
the screen says **Tracing**. It cannot establish the instant a
worker finished, physical display latency, a percentile target
or behavior under Wayland and macOS.

## U107 · Undo and redo during tracing

From the workbench directory run the same release build in an
isolated X11 session.

```sh
python3 -B measure-x11.py --rapid-history
python3 -B test_rapid_history.py
```

Open the 1,048,576-ray singlet, click **Insert**, then press **Ctrl+Z**,
**Ctrl+Shift+Z** and **Ctrl+Z**. First wait for each result. Reopen the
original and repeat, sending each subsequent key as soon as the changed
grid and the expected lens revision appear with the previous plot.
Check the two sequences in the `1048576` evidence directory.

| Action | Lens revision | Selected row | Pending plot revision | Settled RMS, µm |
| --- | ---: | --- | ---: | ---: |
| Insert | 2 | 2, new plane | 1 | 95.249 |
| Undo | 3 | 2, rear | 1 | 39.263 |
| Redo | 4 | 3, rear | 1 | 95.249 |
| Final Undo | 5 | 2, rear | 1 | 39.263 |

This Insert follows the **front** surface. In U102 the timed insertions
follow the **rear** surface after calibration changed the selection.
Expect different RMS radii. In U107 inspect each `pending-*.png` beside
its `control-*.png`. Verify that every pending frame says **Tracing**
and still shows the original 1,048,576 rays at 39.263 µm.

The runner compares row two with the corresponding settled control.
On this 1,280 × 820 viewport x = 342 separates the two revision labels.
Compare the left portion of the full footer with that step's tracing
control and the right portion with the first tracing control. After
the final Undo require the entire current footer and, after a half
second, the entire frame to match the settled result. The PNGs
`control-restore.png` and `restored-history.png` should be identical.
Missing a calibration interval or receiving a result too soon leaves
the run unverified. Inspect `cases[0].state` in `summary.json`.
Only `verified` confirms all four overlaps. The program can exit
successfully with a record explaining a missing observation.

On Debian 13 x86-64 with software OpenGL, three runs with the same
release binary built at `f2062b2` produced identical PNGs for all
nine matched views across runs. The [example summary](measurements/foreground/history.json)
and [events](measurements/foreground/history-events.json) show 76.92,
61.96, 63.55 and 76.15 ms from each input to its first matching
pending frame. These observations include window capture and polling.
The sampled stale counts apply to the settled controls and file
opens. A transition can occur between samples. The separate
[late-result test](linked-views.md#u106--preview-a-detector-move-cancel-and-commit)
checks delivery order directly. Repeat with physical input and
on macOS before qualifying either desktop.

## U112 · Keep the previous ray during history

Run the [native walkthrough](../prototypes/workbench/macos/README.md)
from the workbench directory. On macOS use `python3 -B macos/smoke.py`.
On an isolated Linux display append `--linux-control`. Run
`python3 -B macos/test_detector.py -v` to check the report parser.

The walkthrough starts a separate process with a 2,048-ray singlet.
The probe selects the first plotted ray by ID, clicks **Insert** in egui
and follows the four steps in the U107 table. On Mac the shortcuts go
through the window’s AppKit content view. Linux supplies the same key
pairs to egui. The probe holds each prepared result before publication.
The worker must notice cancellation to move from revisions 2 through 4
to the next request. The hold exists only in the test build and times
out after eight seconds.

For each pending revision, check the selected row and surface ID,
the original plot and the painted text for **Tracing · previous plots**,
both revision numbers, the selected ray, 2,048 rays and 39.263 µm RMS.
After observing lens 5 with plot 1, the probe releases result 5. Require
the original prescription, a clean document with Redo available, row 2
selected and the old ray selection cleared. Recompute RMS radius about
the centroid from all plotted samples and check the final line.

```text
U112 settled lens=5 plot=5 rays=2048 rms_um=39.263
```

The Linux control passed at 1,280 × 820 and in three trials with a
1,024 × 642 viewport. Two disposable builds failed as expected when
Redo lost the ray selection or the worker published revision 3 early.
This check inspects egui paint commands and state. Use U107 for pixels
and timing with an unmodified worker. Physical input, picking a ray
with a mouse and desktop latency require separate checks.
