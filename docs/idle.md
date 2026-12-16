# U35 and U38 · Workbench idle CPU on Linux X11

## U35 · Original blinking caret

Across three consecutive eight-second samples, an unchanged focused workbench used **0.0156% of one logical CPU**. The unsaved Best RMS result and saved view were also below 0.1% on this machine. Keeping an insertion caret active in the path field was much more expensive.

## Measurement

On December 15, 2026 the measured release binary had SHA-256 `2a6eeb67815f2a117e77e6210d3f4693b46c80284a16f35b65f2862e38726dd9`. The host was a shared Debian 13 x86-64 VM, Linux 6.18.64, AMD EPYC 9V74 and four CPUs of aggregate quota. The 1280 × 820 native window ran under private Xvfb at scale 1 with software OpenGL and llvmpipe threads. The X11 session, D-Bus, working directory, HOME, XDG and temporary directories were isolated. The probe used only the synthetic 2,048-ray startup singlet and a new private save destination.

The harness parked the pointer outside the application and waited two seconds after each transition. It measured the whole application including workers and in-process renderer threads using Linux `clock_getcpuclockid(pid)` and `clock_gettime_ns`. The percentage is 100 times the sum of CPU durations divided by the sum of monotonic wall durations. It excludes Xvfb, the driver script and other processes. No input or X11 polling occurred during the four quiet phases. For each static phase the full rendered frame was identical before and after sampling. The script also checked focus and captured screenshots outside the samples.

| View | Wall s | App CPU ms | CPU % | Individual samples % | Linux ticks |
|---|---:|---:|---:|---|---:|
| Unchanged | 24.021 | 3.743 | 0.0156 | 0.0068, 0.0191, 0.0209 | 0 |
| Unsaved Best RMS | 24.010 | 14.334 | 0.0597 | 0.0498, 0.0536, 0.0757 | 0 |
| Save as by path, active caret | 24.010 | 6005.077 | 25.0110 | 23.4289, 24.0854, 27.5176 | 601 |
| Saved | 24.009 | 7.525 | 0.0313 | 0.0283, 0.0327, 0.0330 | 1 |
| Six theme changes | 2.160 | 738.192 | 34.1754 | one active control | 73 |

The final column sums deltas in fields 14 and 15 of `/proc/PID/stat`. Each counter advances at 100 ticks/s here, so the coarse user and system readings can miss fractional ticks independently. Zero observed ticks can mask several milliseconds of work.

**Wake and controls.** Immediately after the first phase, Ctrl+Shift+F presented revision 2 in 56.73 ms. The footer changed from 39.263 to 13.108 µm RMS. The saved project retained the detector gap of 48.62540776710226 mm. Six theme changes triggered by Ctrl+Alt+D after saving each changed a rendered pixel. The median visible response was 24.6 ms including polling delay. The control includes a 320 ms pause per action. The two path field images differ only in a 2 × 18 pixel caret. The default egui 0.33.3 cursor requests a repaint at each 0.5 s visibility transition.

**Focus control.** A fresh session with three two-second samples per phase measured **19.0175%** with the path field focused and **0.0768%** after transferring focus to the private X11 root. The dialog and entered text remained visible. Restoring window focus and pressing Return saved an identical project. The shorter run measured 0.1131% unchanged, 0.0360% after Best and 0.1020% saved. Best appeared in 46.37 ms. Focus affects both animation and window activity, so this comparison cannot attribute every CPU cycle to the caret.

**Boundary.** The shared cgroup reported throttling during 293 of 1,067 periods in the longer run and 45 of 445 periods in the control run. This counts all workloads. Scheduling, software rendering, X11 polling in the wake test and font caches can affect individual readings. Treat the figures as single-host observations. They do not establish energy use, display latency, hardware GPU behavior or Wayland/macOS performance.

## U38 · Steady insertion point

In the workbench’s own text fields the insertion point now stays visible while focused. It uses the same egui stroke as the visible part of the former blink cycle. This keeps the keyboard position visible without scheduling recurring paints. A timed blink followed by a steady caret would add a timer and another transition. The simpler setting required no changes to editing, selection, input methods or native dialogs.

The paired release builds used U26/U29 source at `a1adb89ce8f97f2667b65c0e4d4dabb2b8399452` with one runtime difference, `v.text_cursor.blink = false` in the workbench theme. SHA-256 for the rebuilt baseline was `eb4551d390f1c2f6b9cbf96bf7aa0db0402a0fbf84fec08021eb0c35a227216f` and for the steady build `b359c7b678e63ffb001bcb3978c51878e2e2e1ffad09aa8296795244590543ac`. These are a separate pair from U35.

On the same Linux X11 software renderer, the workbench ran in a fresh private session for each row. Each field settled for 1.35 s before three consecutive two-second CPU samples. The positive control was two visible theme changes with 320 ms pauses. Percentages refer to one logical CPU and include all app threads.

| Theme and caret | Radius draft | Save path | Active control | Shared periods throttled |
|---|---:|---:|---:|---:|
| Light, blinking | 15.7909% | 20.9658% | 32.68% | 154/359 |
| Light, steady | 0.0308% | 0.0264% | 35.17% | 116/365 |
| Dark, steady | 0.0054% | 0.0329% | 59.89% | 145/358 |
| Dark, blinking | 18.6241% | 23.5512% | 38.17% | 71/343 |

**Visual and keyboard checks.** Outside CPU samples, capture the same crop 12 times at 100 ms intervals. Check the radius draft at End and after Shift+Left, then the path at End, Home, Shift+End and with a long value scrolled to its end at 1280 × 820 and 510 × 570. Each of the 14 steady crops across both themes matched the blinking build’s visible frame byte for byte. The visible and hidden phases differed by a full 2 × 18 pixel stroke at scale 1. In light mode it was `#00537d` on white and in dark mode `#c0deff` on `#0a0a0a` in unselected text. Replacing the final digit of 50 with 5 saved a 55 mm front radius. Replacing the last letter of `caret.jx` with `son` saved `caret.json` in the narrow window. Each pair’s saved JSON and start, commit, saved and undo screenshots matched exactly.

The trial compares CPU and rendered behavior on this VM. It cannot establish individual reading preferences, input latency, battery life, behavior on other displays or screen reader performance.

## Reproduction

Use the Linux prerequisites and release build in `docs/foreground.md`. From `prototypes/workbench` run the following with `measure-idle.py` beside `measure-x11.py`.

```sh
python3 -I -B measure-idle.py
python3 -I -B measure-idle.py --seconds 2 --focus-control --theme dark
python3 -I -B measure-idle.py --binary "$BLINKING_BINARY" --caret blink --seconds 2
```

Use `--binary` for a preserved executable, `--harness` for an alternate location of `measure-x11.py`, and `--out` for a new output directory. The default uses a fresh temporary evidence directory. Inspect `samples.json`, `timings.json`, frame PNGs, footer and caret images, `workbench.log` and the private example `private.json`. The short focus test adds a focus transfer and reads the exact X11 focus ID using xdotool’s `-f` option. The longer run used the original default focus query before adding the control.

Set `BLINKING_BINARY` to a preserved older release for the last command. Use the same theme and sample duration for comparisons. The current script checks a visible marker in the path field for 15 frames roughly 100 ms apart, then checks movement with Home and End. It requires two adjacent columns of at least 14 pixels in the expected egui caret color at scale 1. A disappearing caret fails the default steady check. The earlier build must show both phases with `--caret blink`. The probe records `caret-visible.png`, `caret-home.png`, `caret-end.png` and, for the older variant, `caret-hidden.png`. This script covers the path case. The additional radius, selection and narrow-window checks above were separate trials.
