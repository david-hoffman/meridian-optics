# Meridian development state · 31 December 2026

## Current checkpoint · M7–M12 passed

**All 13 roadmap gates passed.** The [native Studio guide](docs/studio.md)
starts with a blank prescription. P01–P06 cover the catalog and triplet,
spatial geometry, field diffraction, optimization, tolerancing, 3D viewing,
ZMX exchange, nominal manufacturing data, dielectric films, polarization
and scalar propagation. The [verification record](https://github.com/david-hoffman/meridian-optics/issues/426)
links the integration change, independent reviews and platform results.

The best common gap is 78.435893 mm. Fitting the front crown improves
weighted RMS from 2.615 to 2.418 µm and increases axial color. Keep both
files to inspect the tradeoff. Studio JSON retains the working lens and
selection. Classic 1.x files and the CLI remain available.

F11 puts [Design Studio](README.md#run-the-native-workbench) first in the README.
The Linux X11 release captures show the same saved triplet at 8° and
587.5618 nm. Reopening the file reproduced the focus and selection.

The review caught a diffraction dependence on transparent surfaces,
a focus-loss rounding error and ambiguous ZMX inputs. Regression checks
cover these cases. Keep the near-focus and undersampling warnings.
The optimizer accepts the centered uncoated 1.1 subset. Field diffraction
is scalar. The polarized ray and Gaussian propagation are separate
experiments. ZMX support is limited to the documented sequential subset.

**Stop at M12.** No next ID is active. Preserve the four-hour automation,
U109 diagnostics and U111 decisions. U17, U23, physical Linux and further
Lab work remain parked. GPU routing stays off. Distribution is from source.
Binary distribution, signing, notarization and publication remain deferred.

### M6 source distribution passed

**M0–M6 passed.** The owner accepted locked source builds,
cloud Linux and macOS CI for M6. The [build guide](README.md#build-from-source)
covers the native Rust workbench and CLI. Both run without Python. The
existing Python client is optional. Keep the independent scientific tests.

**R01–R03.** [PR #424](https://github.com/david-hoffman/meridian-optics/pull/424)
added ordered CLI batches, project migration with an exact backup and
private installation checks. The [report](docs/release-report.md) and
[verification record](https://github.com/david-hoffman/meridian-optics/issues/423)
cover 12,952 independent launches, 4,096 migrated area samples, export,
reopen and rollback. The source acceptance change leaves the optics,
project formats and reference values unchanged.

**Deferred.** Keep [U17](https://github.com/david-hoffman/meridian-optics/issues/33)
and [physical Linux](https://github.com/david-hoffman/meridian-optics/issues/414)
parked. A clean Mac installer test, final payload review, signing and
notarization belong to a future binary release. Preserve the release
guard. No signing, binary distribution or publication is authorized.
Retain U109 diagnostics, the U111 decisions and the U23 deferral. Leave
the four-hour automation unchanged, GPU routing off and Lab work parked.
Wait for explicit owner authorization before starting new development.

### M5 design tools

M0 through [M5](ROADMAP.md#design-tools-acceptance) have passed.
All three M5 tasks are done. See [#421](https://github.com/david-hoffman/meridian-optics/issues/421)
for independent review, integrated commit and Linux and macOS checks.

**O01 and O02.** Follow the [study guide](docs/design-tools.md) to
run a bounded local optimization, cancel or recover either prescription.
The [offline report](Design.html) compares saved, refocused and optimized
achromats. Weighted geometric RMS falls from 27.67 to 21.72 µm, but
the axial spot grows. Check the field weights before applying the result.
A retained original is explicitly labeled and cannot be applied as a
candidate. The CLI and project API run the fit. The offline report
selects a copy for download and the native workbench can reopen it.
No file schema changed.

**O03.** Independent Python replay checked all 1,792 fabrication
offsets and 512 detector readings. At the illustrative 22 µm limit,
171/256 passed at fixed gap and 255/256 with ±0.15 mm detector travel.
First-order sensitivities understate scatter near best focus. Use
the complete seeded study and its assumptions when quoting yield.

**Verification.** Debian 13 checks include the locked workspace,
the independent release replay, five offline pages at desktop and
phone widths, and the native tests and X11 study. Live interruption
before output preserved the source. The AT-SPI cache warning recurred,
with the direct state and file preservation checks passing. Earlier
M2 deferrals still apply.

### M4 image quality

All 33 M4 tasks passed in [#420](https://github.com/david-hoffman/meridian-optics/pull/420).
[#419](https://github.com/david-hoffman/meridian-optics/issues/419)
records the review, integrated commit and Linux and macOS CI results.

**W01.** [Sequential conic batches](docs/conics.md#w01--trace-an-aspheric-lens)
trace K, A4 and A6 with clearance and per-ray failure diagnostics. The
independent 80-digit replay agreed within 4 × 10⁻¹⁵ mm for nine detector
and optical path values. No file schema changed.

**W02 and W03.** [Quality.html](Quality.html) compares the achromat at
two detector gaps. Run the [same command](docs/image-quality.md#run-a-study)
for other supported 1.1 projects. The all-field geometric fit reduces
the radius but reverses axial transfer at 100 cycles/mm. An independent
optical review verified exit-area modes, per-line phase, grid registration,
complex mixing and the Airy controls. A review fixture exposed a false
clipping error for weights 1, 3 and 6. The report now checks transmission
on each line. Diffraction remains axial and scalar, with a clear
monotonic sampled pupil. The native UI retains its geometric study.

**Verification.** Debian 13 checks cover the locked release workspace,
independent ray and diffraction comparisons, the native test suite
and X11 study, and all four offline pages at desktop and phone widths.
The native AT-SPI cache warning recurred. Direct checks of the study
labels and restored settings passed. The M2 deferrals below still apply.

### M3 imaging beta

The [M3 comparison](ROADMAP.md#imaging-beta-acceptance) passed all 44 tasks.
[#417](https://github.com/david-hoffman/meridian-optics/pull/417)
merged as [`4fe1a87`](https://github.com/david-hoffman/meridian-optics/commit/4fe1a87b3a51d635cbbf86154101cf0f9fdd83be) with the reviewed
`391b75f` tree. See [#416](https://github.com/david-hoffman/meridian-optics/issues/416) for the release checks
and merged main runs.

**I04.** The paired study, focus trials, immutable comparisons and
portable export were already in place. On Debian 13 the new X11 test
caught a lost Ray fan selection in the M2 build. It now verifies F, d
and C at +6°, moves the two records away from their reports and checks
both panels through Spot → Ray fan → Spot. Version 1 records open as
Spot. [Version 2](docs/study-export.md#restore-the-view) adds the diagram
without changing the lens schemas. The workbench retraces both
versions from the embedded inputs. The editor retains its unsaved changes and file binding.

**I05.** Independent scientific review accepted the [Python reference](docs/trace-evidence.md).
Seven cases reproduced 13,006 ray records and 45,062 physical surface
hits. The release exports passed both replay recipes. Reloading all four
role prescriptions through the CLI reproduced every ray file byte for
byte and every summary value except the local revision, which restarts
at 1. No reference or tolerance changed.

**Platforms.** On Debian 13, the [Xvfb/X11 study](prototypes/workbench/README.md#inspect-fields-and-wavelengths)
passed keyboard and pointer changes, focus, corrupt inputs, retry,
collisions and reopening. The native suite passed 295 tests with two
opt-in probes excluded. The known AT-SPI cache warning recurred while
direct label checks passed. GitHub Actions passed the Linux and macOS
workbench and workspace checks, including the Mac application probes.
The M2 physical Mac and Wayland evidence below remains applicable to
the editor. No new physical testing was required.

### M2 source acceptance

The owner accepted physical macOS and automated Linux coverage on
29 December. Rust with egui/eframe is approved for continued development.
The [tracker](TRACKER.md) records 148 completed M2 tasks and one
parked known issue.

The acceptance review used `755ebba`, which includes the
[Mac qualification](https://github.com/david-hoffman/meridian-optics/pull/409)
and [recovery diagnostics](https://github.com/david-hoffman/meridian-optics/pull/413).
See the [verified main runs](https://github.com/david-hoffman/meridian-optics/pull/413#issuecomment-8169617402)
and the [corrected Mac handoff](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-8170350387).
The desktop alpha is available [from source](prototypes/workbench/README.md#run-from-source).
Developer tools may be present. No release binaries or installers are approved.

## M2 · Evidence and remaining work

| Task | Physical Apple M4, macOS 27.3 | Automated Linux, Debian 13 |
| --- | --- | --- |
| [U01 · Toolkit](https://github.com/david-hoffman/meridian-optics/issues/5) | The [hands-on double Gauss review](docs/mac-m2-session.md#double-gauss-review--28-december-2026-utc) reported responsive interaction at 1,048,576 rays. AppKit tests exercised focus and row 200. | X11 and [native Wayland](docs/debian-pilot.md#u147--reopen-the-200-row-project) covered keyboard navigation, clipboard, focus and the last gap in a 200-row prescription. |
| U02 · Editor | The owner confirmed mixed-unit paste, insert, reorder, correction and Undo/Redo. [Window trials](docs/mac-m2-session.md#u01u04--additional-native-window-trials) checked saved bytes. | [X11 paste](docs/editing.md#u133--paste-a-two-row-prescription) and the [Wayland 2× keyboard trial](docs/debian-pilot.md#u148--build-and-reorder-a-lens-at-2) verified invalid input, correction, reorder and reversible edits. |
| U03 · Files | [Native Save As and Open](docs/mac-m2-session.md#u16--native-file-dialogs) passed. The [recovery checks](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-8169009799) preserved the source and interrupted journal across builds. | The [Save check](docs/installed-singlet.md#u03--which-file-does-save-replace) refused both 1.1 collisions, updated only the active 1.0 lens and kept an exact backup. [Interrupted saves](docs/storage.md#u104--exit-just-before-replacing-the-project) and [recovery](docs/debian-pilot.md#u125--recover-an-interrupted-edit) passed. |
| U04 · Linked views | The owner compared spots and moved the detector. [AppKit input](docs/mac-m2-session.md#u01-u02-and-u04--mac-input-and-pinned-results) retained the pin. Automated tests covered Cancel and Retry. | [Failed-ray selection](docs/linked-views.md#u105--check-a-rejected-path-in-a-native-window), [reorder and retry](docs/linked-views.md#u116--follow-the-aperture-through-a-reorder) and [rapid history](docs/foreground.md#u112--keep-the-previous-ray-during-history) verified the visible result and its revision. |
| U05 · Source workflow | The [owner confirmed U01–U05](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-8170350387). The keyboard and pointer trials reopened the same two singlet files as Linux. | [Xvfb/X11](docs/installed-singlet.md#u05--repeat-from-a-locked-linux-source-build) covered construction, Undo/Redo, pin, refocus, save and reopen. [Sway](docs/debian-pilot.md#u146--focus-and-reopen-on-native-wayland) checked the rendered scales and persisted files without XWayland. |

**Reproduction.** Build the [singlet](docs/build-singlet.md), pin the
original spot and lock the scale. Best RMS moves the gap from 49.152542
to 48.625408 mm. Both saved files reopen with 2,048 hits and respective
RMS radii of 39.263 and 13.108 µm. The 29 December Xvfb repeat matched
the [published executable and both file digests](docs/installed-singlet.md#linux-source-run-on-23-december-2026).
Check the [version contract](docs/project-versions.md) before conversion.
A checked study copy leaves the original in its own schema. The
[interruption tests](docs/project-versions.md#u03--interrupt-a-checked-study-copy)
exercise process exit and retry while the operating system stays up.

**Wayland repeat · 29 December.** The same Linux release and the earlier
`5c986f0` build passed the [private Sway trial](docs/debian-pilot.md#u146--focus-and-reopen-on-native-wayland)
on Sway 1.10.1 with XWayland disabled. The focused file and the 42,266-byte
row 200 file each matched across fresh install, upgrade and rollback.
At 2×, the keyboard trial rejected the bad paste, accepted the correction
and verified the reordered prescription through Undo and Redo. After
rollback it reopened at 3,421.323 µm with all 2,048 rays. The known
AT-SPI cache warning appeared while direct focus and label checks passed.

**U109 · Non-blocking known issue.** [#250](https://github.com/david-hoffman/meridian-optics/issues/250)
stays open. If a Mac capture fails, keep the first artifact and inspect
[the read target, errors and bytes](docs/mac-readback.md#keep-the-first-failure)
before any repeat. The separate [recovery reader timeout](docs/mac-readback.md#when-the-recovery-reader-fails)
followed 12 good reads. Neither original cause is established. No
reproduction is required for M2 acceptance.

**U111 · Review complete.** Preserve the [approved design decisions](docs/workflow-review.md#designer-decisions)
and [feedback record](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-8166846323)
for a future implementation. Place Quick Focus beside the detector and
allow live analysis windows to dock, resize and detach. Dim and label
outdated results after cancellation. Show original and proposed values
side by side before applying recovered edits.

**Deferred.** [Physical Linux testing](https://github.com/david-hoffman/meridian-optics/issues/414)
remains deferred after M6 source acceptance.
Keep higher dark-mode contrast and input-method candidate placement
across displays visible as follow-ups. [U17](https://github.com/david-hoffman/meridian-optics/issues/33)
remains a binary distribution requirement. [U23](https://github.com/david-hoffman/meridian-optics/issues/40)
remains parked. Retain keyboard and automated accessibility checks.

### Historical desktop checks

The following entries and [earlier checkpoints](DEVELOPMENT_HISTORY.md)
are historical. The owner decision and acceptance table above supersede
earlier task counts, outstanding checks and instructions to continue.

**Local Mac · 23 December UTC.** At `5f18921`, the
[M4 development Mac](docs/mac-m2-session.md) passed 41 automated
captures at 2× and both same-version bundle pilots. A separate
app-local driver verified keyboard and pointer construction, locked
spots, mixed units, reorder, interrupted paste recovery, the 1.0/1.1
Save destination and million-ray Cancel and Retry. The release check
still blocks redistribution. The intermittent capture did not recur.
At `c1077e4` the owner completed [native Save As and Open](docs/mac-m2-session.md#u16--native-file-dialogs).
Both project texts and Undo states matched. U17 and U23 remain deferred.

**Local Mac · 28 December UTC.** On the [11-row double Gauss](docs/mac-m2-session.md#double-gauss-review--28-december-2026-utc)
the owner reported U01 done and U02 and U04 good. Dark mode needs
more contrast. The workbench felt responsive at 1,048,576 rays.
The owner requested removal of the sampling limit and a more flexible
workspace in the future. Neither change is part of this evidence update.

**U01, U02 and U04 · Mac input.** The locked source build passed.
[AppKit view tests](docs/mac-m2-session.md#u01-u02-and-u04--mac-input-and-pinned-results)
held the original spot at 39.263 µm through an invalid gap and a
−51 mm rear radius edit. Both exits from the ray fan returned to that
cell. Row 200 matched the canonical bytes after Redo. The events came
from a test window. Input-method candidate placement, display changes
and the toolkit decision remain open.

**F10 · Mac verification.** The [offline browser check](docs/development.md#offline-browser-checks)
now uses the first letter of Paraxial on macOS. The original Down Arrow
step left even a plain HTML select unchanged in headless Chromium.
All six cases passed on the M4 with the same numerical assertions.
No product controls or optical references changed.

[U136](docs/path-entry.md#u136--an-object-disappears-during-a-redraw)
merged in [#335](https://github.com/david-hoffman/meridian-optics/pull/335)
as `f3cd2f9` with the reviewed `c8aaee2` tree. All six PR checks passed.
It fixes an interrupted AT-SPI test read at Undo in the
[dense X11 workflow](docs/dense-plots.md).
A repeat passed before the fix. Closing a real path dialog during
role lookup reproduced the interruption separately. The reader now
discards partial focus and labels, then checks a complete new tree.
The three-attempt limit and all label assertions remain. Two release
runs passed with 1,048,576 rays in each spot layer. The full X11
run passed with 99 captures and 179 AT-SPI checks. The unrelated
AT-SPI cache warning still appears. See [#333](https://github.com/david-hoffman/meridian-optics/issues/333).

On Debian 13, the [200-row X11 trial](docs/long-prescription.md)
reached the rear gap with all 128 rays. The system font probe covered
the Chinese input sample and preserved numeric metrics. In [twelve
release processes](docs/dense-plots.md#u01--december-repeat-on-a-shared-linux-host),
the million-ray clipped resize p95 ranged from 38.823 to 113.505 ms
at default CPU affinity. Keep physical presentation latency open.

**U03, U05 and U109 · 28 December.** The [M4 handoff](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-8167214313)
records a five-second recovery timeout after 12 successful reads.
The [reader report](docs/mac-readback.md#when-the-recovery-reader-fails)
now distinguishes the button response, picker state and four lens
checks. Keep the first failure. The M4 timeout and the transparent
frame in #250 both remain unexplained. See [#412](https://github.com/david-hoffman/meridian-optics/issues/412).
The [hosted Mac check on the #409 head](https://github.com/david-hoffman/meridian-optics/actions/runs/52403029994/job/162105846501)
passed all three recovery walkthroughs and both cross-build reads.
Both instrumented runs at 1× had 12 clear reads. Each paired header
counted 31,908 of 41,088 pixels.

On Debian 13 the [locked build](docs/installed-singlet.md#u05--repeat-from-a-locked-linux-source-build)
again passed the keyboard comparison and reopened both files at
39.263 and 13.108 µm with 2,048 hits each. After both 1.1 refusals,
Save updated only the active 1.0 lens and kept an exact backup.
The same release and the [earlier build](docs/debian-pilot.md#u125--recover-an-interrupted-edit)
at `5c986f0` recovered each other's invalid draft and full-precision
edit. Both saved identical bytes. These Xvfb runs leave physical
desktop acceptance open.

**U03, U05 and U109 · 23 December.** See the
[local Mac qualification](https://github.com/david-hoffman/meridian-optics/pull/409).
The [study-copy child](docs/project-versions.md#u03--interrupt-a-checked-study-copy)
exited after linking the 1.1 file and before directory sync. The 1.0
lens, its independent draft, the new study and the subsequent backup
passed on Linux. The installed [Save destination check](docs/installed-singlet.md#u03--which-file-does-save-replace)
passed in both directions on Debian 13. The [locked Linux source build](docs/installed-singlet.md#linux-source-run-on-23-december-2026)
passed keyboard construction, Undo, Redo, the pinned comparison and both
reopens at 39.263 and 13.108 µm under Xvfb. It also passed both file
refusals and backup checks. Follow [#410](https://github.com/david-hoffman/meridian-optics/issues/410)
for [recovery after rollback](docs/debian-pilot.md#u125--recover-an-interrupted-edit)
and [Mac release startup](docs/macos-local-install.md#u03-and-u05--discover-the-other-builds-draft).
The Mac scan alone cannot establish interactive recovery.

With an injected [paint error](docs/mac-readback.md#a-paint-error-can-escape-both-read-checks),
the old GL read flags stayed clear. The new debug check stopped at
painting with error 0x500 before read 9. The skipped read, zero result
and paint fault each retained eight verified images. Preserve the
first real Mac failure for [#250](https://github.com/david-hoffman/meridian-optics/issues/250).
The package trial covered local tests only.

### Integration history

The runs and follow-ups below describe earlier checkpoints. For the
current scope and remaining work use the [M2 acceptance table](#m2--evidence-and-remaining-work).

**Recent integrations.** The
[detector sweep](https://github.com/david-hoffman/meridian-optics/pull/369)
merged with the reviewed `66a9690` tree and six successful checks.
#362 closed. Both subsequent main workflows passed. The [Mac job](https://github.com/david-hoffman/meridian-optics/actions/runs/50777896360/job/156696552565)
confirmed both endpoints in three builds and 31,908 of 41,088 header
pixels. Private read 9 used framebuffer 0 and GL_BACK with no GL error.
U109 still needs evidence from an actual failure.

[W32](https://github.com/david-hoffman/meridian-optics/pull/371)
merged as `7f7857d` after six green checks on `009edc5`. Its tree
matches the independently reviewed `42bed16` and #365 closed.
Both main workflows passed.

[#372](https://github.com/david-hoffman/meridian-optics/pull/372)
merged as `465fc36` after all six checks passed on `50e365b`. Its main tree matches
the independently reviewed `6d3d113`. I30 (#368), I29 (#367) and I31
(#370) closed. The [arm64 native run](https://github.com/david-hoffman/meridian-optics/actions/runs/50781675129/job/156709350522)
verified 12 frames in each build. Both measured mastheads had 31,908
of 41,088 pixels. Private read 9 used framebuffer 0, GL_BACK, no GL
errors and returned other pixels. Both main checks passed, including
the [Mac repeat](https://github.com/david-hoffman/meridian-optics/actions/runs/50783915602/job/156717025911)
with the same readback classification. Keep U109 open.

[#377](https://github.com/david-hoffman/meridian-optics/pull/377)
merged as `2241c1a`. The main tree matches `5c986f0` and `731c0af`.
All six checks passed. I32 (#373), I33 (#374) and I34 (#375) closed.
The [Mac pilot](https://github.com/david-hoffman/meridian-optics/actions/runs/50784523181/job/156719108839)
passed all three runs with 12 frames each. Both header measurements
were 31,908 of 41,088. Read 9 on the private probe reported other
pixels in GL_BACK on framebuffer 0 with no GL errors. Both main
runs 50786938802 and 50786938781 passed with the same read 9.

[#380](https://github.com/david-hoffman/meridian-optics/pull/380)
merged U145 as `f732ab8`. The tree matches `271680c` and `d7f3525`.
Six checks passed, #376 closed and [#33](https://github.com/david-hoffman/meridian-optics/issues/33#issuecomment-7910460917)
records the KWin result and distribution limits. The [Mac job](https://github.com/david-hoffman/meridian-optics/actions/runs/50787266409/job/156728377958)
reported 31,908 of 41,088 for both header counts, GL_BACK, no errors
and other pixels at read 9. Main check 50789697170 passed.
The first native Linux job passed. Main [Mac job](https://github.com/david-hoffman/meridian-optics/actions/runs/50789697361/job/156736532919)
had no steps. GitHub reported hosted arm64 capacity. Only the failed
job was retried. The [retry](https://github.com/david-hoffman/meridian-optics/actions/runs/50789697361/job/156745417569)
passed all three sets of 12 frames, including 31,908 of 41,088 pixels
in both measured headers. Read 9 on the private probe reported other
pixels with framebuffer 0, GL_BACK and no GL errors.

[PR #383](https://github.com/david-hoffman/meridian-optics/pull/383)
merged I35 and I36 as `f343b6c`. The main tree matches `4a7f75e`
and `22cfa82`. All six checks passed. #378 and #379 closed.
The [Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/50791361075/job/156742130887)
matched the retry results above. [#254](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7910665688)
has the field, spectrum and common focus walkthrough. Check for
designer feedback before changing the workflow. Main native run
[50793590817](https://github.com/david-hoffman/meridian-optics/actions/runs/50793590817/job/156749688902)
matched the same readback, including 12 frames per build.

[PR #384](https://github.com/david-hoffman/meridian-optics/pull/384)
merged U146 as `b46cb9d`. All six checks passed. #382 closed.
Its tree matches `420f43a` and `9bb1cf0`. The [Mac native job](https://github.com/david-hoffman/meridian-optics/actions/runs/50793707429/job/156750089720)
passed with the same results. Main check 50793590738 and PR check
50793662553 each ran zero steps on Mac due to hosted arm64 capacity.
The failed jobs passed on retry. [U01](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-7911677354)
has the results and the new finding. Both main runs 50798440115
and 50798440131 passed. The [Mac repeat](https://github.com/david-hoffman/meridian-optics/actions/runs/50798440131/job/156766118614)
gave the same result.

[PR #388](https://github.com/david-hoffman/meridian-optics/pull/388)
merged W33 as `3cb0c56`. Its tree matches `6bd101f` and `f95c52f`
after six green checks. #381 closed. [Mac](https://github.com/david-hoffman/meridian-optics/actions/runs/50798611852/job/156766691753)
checked 12 frames in each build and 31,908 of 41,088 pixels in both
headers. Private read 9 used GL_BACK on framebuffer 0, other pixels,
no GL errors. Main check 50801055813 passed. Main 50801055626
ran zero steps on Mac due to hosted arm64 capacity. The [retry](https://github.com/david-hoffman/meridian-optics/actions/runs/50801055626/job/156784397398)
passed with the same 12 frames and header measurements.

[PR #389](https://github.com/david-hoffman/meridian-optics/pull/389)
merged I37 as `01e215d`. Its tree matches `ada4241` and `1523d90`.
All six checks passed. #385 closed. The [Mac pilot](https://github.com/david-hoffman/meridian-optics/actions/runs/50801265098/job/156775690027)
matched the earlier readbacks. Main 50803879825 passed. Main 50803879913
ran zero steps on Mac due to arm64 capacity. The [second Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/50803879913/job/156793802153)
passed all three sets of 12 frames. Both headers measured 31,908
of 41,088. Read 9 gave other pixels on GL_BACK, framebuffer 0
with no errors. U109 still needs an actual failing frame.
The [designer thread](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7912468651)
has the signed angles and a separate W33 comparison.

[PR #392](https://github.com/david-hoffman/meridian-optics/pull/392)
merged U147 as `ff5d15a`, matching the reviewed `ab776bc` and
`5dbb8ee` trees. [Mac](https://github.com/david-hoffman/meridian-optics/actions/runs/50804773115/job/156787611550)
confirmed all three sets of 12 frames, 31,908 of 41,088 header pixels
and private read 9 on GL_BACK, framebuffer 0 with no errors. The
Mac check in 50804773139 ran zero steps due to arm64 capacity.
Attempt 2 passed. Six PR checks passed, #386 closed. On main
50809303876 and 50809303842 passed on Linux. Both Mac jobs
reported zero steps due to hosted arm64 capacity. The check
passed on attempt 2. The [native retry](https://github.com/david-hoffman/meridian-optics/actions/runs/50809303842/job/156812713089)
also passed. Each build reported 12 frames, with 31,908 of 41,088
for both headers. Private read 9 gave other pixels on GL_BACK,
framebuffer 0 with no errors.

[PR #395](https://github.com/david-hoffman/meridian-optics/pull/395)
merged the I38 replay as `d616906`. It matches the reviewed `390883a`
and `206f797` trees. Six checks passed and #387 closed. After an
arm64 capacity failure the [native Mac retry](https://github.com/david-hoffman/meridian-optics/actions/runs/50809442806/job/156812986792)
passed. Both main workflows 50816628881 and 50816628860 passed.
The [Mac main run](https://github.com/david-hoffman/meridian-optics/actions/runs/50816628860/job/156828217708)
and [U148 PR run](https://github.com/david-hoffman/meridian-optics/actions/runs/50816784916/job/156828767226)
each produced 12 frames per build and 31,908 of 41,088 pixels on
both header checks. Private read 9 on GL_BACK used framebuffer 0,
reported other pixels and had no GL error. Keep U109 open.

[PR #399](https://github.com/david-hoffman/meridian-optics/pull/399)
merged U148 as `2f627b8`, matching the reviewed `1053c1a` and
`e3593b8` trees. All six checks passed and #390 closed. Main
50819581655 passed. The first Mac job in 50819581529 ran zero
steps. The [capacity retry](https://github.com/david-hoffman/meridian-optics/actions/runs/50819581529/job/156849105325)
passed and confirmed all three sets of twelve frames. Both headers
gave 31,908 of 41,088 pixels. Framebuffer 0, GL_BACK and read 9
returned other pixels with no GL errors.

[PR #401](https://github.com/david-hoffman/meridian-optics/pull/401)
merged I39 (`9edda16`) and I40 (`445692c`) as `d4dc57a`.
All eight checks passed on `ff9ba85`. Both trees match `445692c`
and #391 and #393 closed. The [Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/50819771789/job/156838991437)
verified twelve frames in each of three builds. Both header checks
found 31,908 of 41,088 pixels. Read 9 used framebuffer 0 and GL_BACK,
returned other pixels and reported no GL errors. Main runs
50824285936 and 50824286075 passed. The [native Mac result](https://github.com/david-hoffman/meridian-optics/actions/runs/50824285936/job/156854611215)
matched all frame counts, pixel counts and GL diagnostics above.
Main GPU jobs 156854613042 and 156865397040 in 50824286172 never
acquired an arm64 runner. Both ran zero steps. Inspect the newer
main run 50830695617. Keep GPU routing disabled.

[PR #404](https://github.com/david-hoffman/meridian-optics/pull/404)
merged I41 and I42 as `20cf52c`. Its tree matches the reviewed
`bf89a97` and integrated `932d657`. All eight checks passed, including
the Mac capacity retry in 50825400933. #394 and #396 closed.
Main runs 50830695687 and 50830695833 passed. The [Mac job](https://github.com/david-hoffman/meridian-optics/actions/runs/50830695833/job/156876830076)
confirmed twelve frames in each build, 31,908 of 41,088 header
pixels on both paired checks and private read 9 on framebuffer 0,
GL_BACK, other bytes and no GL errors. The Mac GPU job in 50830695617
ran zero steps due to arm64 capacity. The [retry](https://github.com/david-hoffman/meridian-optics/actions/runs/50830695617/job/156888336114)
passed. All three main workflows passed.

[PR #406](https://github.com/david-hoffman/meridian-optics/pull/406)
merged I43 (`3d55cc5`) and I44 (`e5fe3f2`) as `f456ce5`. The main
tree matches `e5fe3f2` and `d7bbad1`. All eight checks passed.
#397 and #398 closed. Hosted arm64 capacity prevented two native
and three GPU attempts from starting. The [native job](https://github.com/david-hoffman/meridian-optics/actions/runs/50830810762/job/156902134916)
passed all 41 captures, the row 200 recovery in both directions and
the install, replacement and rollback checks. Both logged paired
headers gave 31,908 of 41,088 pixels. Read 9 used framebuffer 0 and
GL_BACK with no GL errors and result `other`. The [GPU job](https://github.com/david-hoffman/meridian-optics/actions/runs/50830810780/job/156913183194)
passed. Main check 50842729182, GPU 50842729291 and native
50842729055 passed. The [main Mac repeat](https://github.com/david-hoffman/meridian-optics/actions/runs/50842729055/job/156918869816)
matched the frame counts, both header counts and read 9.

[PR #407](https://github.com/david-hoffman/meridian-optics/pull/407)
combines U149 (`707efde`, #400), U150 (`0ffd21d`, #402) and U151
(`f50f6a5`, #403). The integrated tree `fe12f2d` matches `f50f6a5`.
On `fe12f2d` the Linux native test missed the narrower Plots tab.
The Mac push check ran zero steps. [The fix](https://github.com/david-hoffman/meridian-optics/pull/407#issuecomment-7919085778)
at `014189d` changes only the two compact clicks and this log. On
Debian 13 the full X11 run passed with 154 captures and 285 AT-SPI
checks. Both native jobs in 50845704337 passed. The [Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/50845704337/job/156929244661)
verified 41 frames, row 200 in both directions and both installed
payloads through rollback. Both paired headers had 31,908 of
41,088 pixels. Read 9 again reported other bytes with clear flags.
The push check 50845692120 passed on retry. Jobs 156929246197,
156940159347, 156951152336 and 156962186735 in [50845704553](https://github.com/david-hoffman/meridian-optics/actions/runs/50845704553)
never acquired an arm64 runner. All four ran zero steps. The
[fifth attempt](https://github.com/david-hoffman/meridian-optics/actions/runs/50845704553/job/156973034947)
passed. All six checks succeeded. #407 merged as `055d8db` with the
exact `014189d` tree and #400, #402 and #403 closed. Main runs
50861009951 and 50861009583 started. Check their results.

**Installed workflow and U109.** After #407, the
`development/readback-evidence` branch included the installed version
checks (`279453a`, #405), the [desktop walkthrough](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-7917190930)
(`453fd73`) and [evidence retention](https://github.com/david-hoffman/meridian-optics/issues/250#issuecomment-7917493256)
(`d99abc4`). All three push checks passed, the last after a Mac
capacity retry. `ed01671` added the reviewed private debug reader.
`cc835c8` integrated the two corrected X11 clicks. The combined tree
passed make preview, pinned Ruff, staged precommit, make check
(167 Python tests), all six browser cases and the locked release
suite. [#408](https://github.com/david-hoffman/meridian-optics/pull/408)
merged as `5f18921`. Keep #5 and #250 open.
[The installed trial](https://github.com/david-hoffman/meridian-optics/issues/5)
and [Mac diagnostics](https://github.com/david-hoffman/meridian-optics/issues/250)
track follow-up evidence, including the final merge and CI results.

Before the attended Mac file check, `5f18921` had 141 of 151 M2 rows,
42 of 44 M3 rows and 30 of 33 M4 rows done. These counts do not pass the gates.

**Hosted Mac queue.** The [main check after #366](https://github.com/david-hoffman/meridian-optics/actions/runs/50773502266)
twice ran zero steps on Mac. GitHub reported arm64 capacity limits.
The [newer main check](https://github.com/david-hoffman/meridian-optics/actions/runs/50777895961)
passed. The [first Mac check on #372](https://github.com/david-hoffman/meridian-optics/actions/runs/50776539618)
also failed to acquire a runner. The failed job passed on retry.
Check annotations and attempt numbers before a retry. For actual
test failures follow test triage and the U109 guide.

**Installed workflow evidence.**
During U01 a clean Wayland install opened the public 200-row project.
Copy, Paste, Undo, Redo and three canonical files survived upgrade and
rollback, but the upper row leaked three pixels into the static column
heading. Native X11 reproduced a [saved reordering from a drop on the
heading](https://github.com/david-hoffman/meridian-optics/issues/386#issuecomment-7911508260).
U147 (#386) on `development/row-viewport` follows `1523d90` (I37).
The three regression cases reproduced the painting and input defects.
Removing egui’s extra clip margin stopped the overlap and the drop
but still allowed the nearest cell to take the click. A direct hit
on the heading or readout now keeps the pointer off the row. All
288 enabled debug and release workbench tests passed. In a native X11 repeat
y = 205…208 no longer selected the hidden gap, y = 209…211 still
selected row 194, and the formerly destructive drop preserved the
saved model. The release test at the lower edge also distinguished
y = 463 from y = 465. See [the native reproduction](docs/long-prescription.md#u147--where-the-rows-start-and-stop)
and [Wayland trial](docs/debian-pilot.md#u147--reopen-the-200-row-project).
Keep physical checks open. The [2× check](docs/debian-pilot.md#u148--build-and-reorder-a-lens-at-2)
on Debian 13 verified the entire rejected and corrected paste, saved
models, history through revision 9 and the reopened 3421.323 µm
result on rollback. Shift + Tab from the rear radius selects the
previous row. Esc then Tab reaches Move up with the rear selected.
The 50 µm ruler spanned 160 physical pixels. The RMS dashes measured
124.107 px. The independent scalar RMS at −51 mm before moving was
13.00398358 µm. The package stayed private. Two reviews found no
blockers. The installed X11 singlet passed with the same full-model
check. All 24 portable Debian tests, Ruff, precommit, make check
(164 Python cases), six browser runs and locked release tests passed.

**U03 and U05 · #405.** The [installed version check](docs/installed-singlet.md#u03--which-file-does-save-replace)
passed offline on Debian 13 with stock releases `5c986f0` and `f50f6a5`
in both directions. The editor refused a 1.1 Open. Save As refused
the existing file. Save replaced the active 1.0 lens and retained a
byte-exact backup. Reopening gave 45.825 µm for the edit and
39.263 µm for the preserved study. The separate U125 recovery trial
preserved interrupted row 200 edits through the same upgrade and
rollback. Checksums matched after purge. This exercises the
[schema contract](docs/project-versions.md) without conversion.
Independent review, 30 targeted tests, pinned Ruff, make check
(167 Python tests), browser checks and locked release tests passed.

**U01, U03 and U05 · #5.** The [offline walkthrough](Desktop-check.html#visit)
now includes physical desktop steps, a keyboard singlet, a dense
lens, named recovery, interrupted sessions, native file choices
and an outline for recording observations separately.
On Debian 13 the text from the browser exactly reproduced the two
tab-separated rows in the installed singlet test. A supplemental
private run on `f50f6a5` used File → Save recovery copy at Best RMS.
Undo restored the saved state. The named recovery file reopened at
13.108 µm and the original at 39.263 µm, each with 2,048 hits. Both
survived rollback and purge. The recovery file had SHA-256
`3cb1815bbeb7ebd974f4b70b3945af352c58da4eab2f6bc0231045de5c714ac5`.
This is separate from the interrupted-session trial.

Two X11 runs of the release opened the downloaded million-ray sample.
The first showed cancellation after 109 ms and completed Retry in
1.70 s. In three additional inserts, six theme changes appeared with
the previous result during tracing in 121–291 ms. These include
polling and software rendering on a shared host. Inspect physical
response separately. Browser tests at 390 and 1,366 px verified the
two downloads, full lens model, clipboard text and expanded steps.
Independent review, pinned Ruff, make check (167 Python tests), all
six browser runs and locked release tests passed.

**U109 · #250.** The old Mac probe deleted all eight completed
images after an injected error on the ninth read in a Linux control.
The [failure collector](docs/mac-readback.md#keep-the-first-failure)
now retains only validated earlier PNGs and selected U109 lines.
Skipped-read and zero-result controls each failed at the ninth
header. The eight images each matched the normal instrumented run
byte for byte in the first comparison. In a repeat, seven matched
and the eighth differed in two columns near the right edge, with
identical header counts. The Linux stock and instrumented runs
passed twelve frames at 1,280 × 820. Each paired header contained 49,699 of 65,600
pixels. Read 9 used framebuffer 0, GL_BACK and reported no GL errors.

A regression with a stray RGB file next to a failed header initially
retained that file. The collector now requires a matching successful
header count. Check capture order against Rust and the request log.
Python decodes PNGs in a different sequence on success. The first eight
images include **lens-study** and end at **study**. The bundled and
standalone probes share failure handling. Timeouts, nonzero exit,
early closure and manual exclusion are covered. Independent review,
50 portable Mac tests, pinned Ruff, make check (167 Python tests),
six browser runs and locked release tests passed.

The [private Foundation debug check](docs/mac-readback.md#inspect-the-private-foundation-build)
now also records the read target, GL errors and result. The old
Foundation driver produced no GL classifications in the Linux
control. At 1,024 × 768 the revised driver confirmed all twelve
reads and preserved the paired image byte for byte. Both injected
faults failed on frame nine with the expected distinct results.
The release build, notices and number of Mac runs are unchanged.
A separate review and all 50 portable Mac tests passed. U109 still
needs a genuine failed read.

The [designer review in #254](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-8166846323)
records the answers to the three remaining questions.
Keep I05, W02 and W03 in dependency order for a future restart.

### U145 · Nested KWin

The [Debian 13 trial](docs/kde-blur.md#u145--compare-the-clients-under-kwin)
verified all 77 application inputs against `5c986f0` and the private
U65 graph, notices and executable. All 278 enabled release workbench
tests passed with two opt-in probes excluded. In two comparisons
with KWin 6.3.6, stock and U65 matched all five pairs of images and
saved the same 48.62540776710226 mm detector. The client negotiated
standard server decorations on Wayland. Neither client bound the
offered legacy KDE interface. QPainter did not advertise blur.
The local pilot uses a disposable bus and nested display. It cannot
qualify a physical KWin session. Keep the diagnostic builds private.

The first driver queried KWin before it owned its bus name. Wait for
that name, independently of the socket and nested window. A negative
control also exposed that matching the interface alone could accept
a binding on the wrong registry. Verify the global ID, registry and
decoration object. The Linux workflow now checks the protocol fixtures.
Both reviewers found no blocker. Precommit, pinned Ruff, make check
with 149 Python cases, all six offline browser checks and the locked
release workspace suite passed. The KWin driver is local only.

### U146 · Installed Wayland launch

The [clean Debian 13 run](docs/debian-pilot.md#u146--focus-and-reopen-on-native-wayland)
used the trusted stock releases built at `5c986f0` and the I36 tree.
Both share one dependency graph and notice inventory. No compiler,
host mounts, network or X server was present during the native
Wayland workflow. Sway 1.10.1 under Pixman ran a separate private
session per stage. The registered launcher opened a verified installed
executable as the test user. Each native window closed normally.

The three stages saved the identical complete 48.62540776710226 mm
singlet. Purge preserved all three files and the unrelated file.
Inspecting frames showed the plot changing from ±80 to ±30 µm.
The measured 62.050 and 55.274 px radii match the two physical
radii only after applying their respective 50 and 20 µm bars.
Controls catch exchanged frames, stale radii and an absent quadrant.
A repeat of the X11 recovery trial through the shared shell path
also passed in both directions. The AT-SPI cache warning persists.
The full installation pilot is opt-in. CI runs portable controls.
U05 needs physical checks. U17 is deferred to binary distribution.

### I37 · Chief angle

[The reopened fans](docs/imaging-study.md#i37--follow-the-chief-ray)
report the signed angle of a transmitted chief in image space at
one wavelength. The C chief at +6° stays at +5.946721° when moving
the detector. The −3° sample reports −2.973668°. A blocked chief
has no angle. A multi-line overlay has no single direction. The
[meridional reference](docs/imaging.md#i37--chief-angle-in-image-space)
checks 24 angles and the intercept changes after a +0.100 mm shift.
The paraxially telecentric control gives −0.312518° at +6°.

The first compact footer overflowed. Shorter wording passed the
455 × 565 test. Both themes at 510 × 570 fit the angle and axes.
Two independent reviewers checked the geometry. On Debian 13, 22
release comparison tests, all 285 enabled workbench tests in debug
and release, the Linux control for the Mac pilot, the reopened study,
lens study and two-plane export passed. The X11 pilot found all six
signed angles from independent pairs of detector intercepts.
Precommit, Ruff, make check with 152 Python cases, all six offline
browser checks and locked release tests passed. The full X11
run passed with 144 captures and 254 AT-SPI checks. Check hosted
Mac separately. See [#385](https://github.com/david-hoffman/meridian-optics/issues/385).

### U147 · Prescription boundaries

The added X11 check failed on the earlier release at y = 208.
The first test layout saved too early. A success notice moved the
grid up 34 px and the existing radius contrast check missed its
target. Save after measuring all five states to keep the original
crop and contrast criteria. The native order check covers all 200
rows. Tests include the partial rows on both sides of the viewport.

The Debian 13 Sway pilot upgraded from `5c986f0` to the U147 release
build at `7987e4d`, then restored the earlier version. The upgraded
heading passed the pixel test that rejected the original capture.
Row 200 Paste, Undo and Redo switched between 2.463 and 3.769 µm
with 128 rays. Three canonical 42,266-byte files, the public project,
three focused singlets and the unrelated file survived purge. The
capture repeat also exercised Paste, Undo and Redo in the candidate.
All 22 portable Debian controls passed. Independent review, the release
X11 blank and reorder runs, precommit, Ruff, make check with 152 Python
cases, six offline browser checks and locked workspace release tests
passed. The AT-SPI cache warning persists. No product dependencies or project formats changed.

### I38 · Independent replay of the weighted study

On `development/replay-weighted`, the [new check](docs/trace-evidence.md#i38--replay-the-refocused-achromat)
compares both detector planes with a fresh independent projection.
The first draft reused the saved centroid distortion at the new
detector. This was wrong by 1.187568 percentage points at −3°.
Reproject the centroid. A mutation puts that stale value into both
current files and must fail. The v1 differences reader gained its
I20 pair mode after recording. The new recipe pins this reader and
the variance helper separately, leaving all original data intact.

Both actual X11 exports and the Rust fixture passed the two-field
replay against the independent rays. The largest ray difference was
2.949 × 10⁻¹⁷ m. The original 12 pair tests and 12 new tests
passed. The shorter release workflow must start in the study with
no pin. The prescription editor cannot open a multi-field project.
The full release X11 study exercised the original and refocused
replays twice each. The original pair also passed through an offline
Debian 13 upgrade and rollback. The Linux control for the Mac probe
passed 12 frames. This control does not run the I38 workflow on macOS.
Independent reviews passed. Duplicate selection, non-finite weights,
underflow, visible and hidden signs and a stale half-energy radius
are among the rejection cases. Ruff, make check with 164 Python
cases, all six browser checks, locked workspace release tests and
precommit passed. I05 stays open.

### I39 · Finite object distance and signed magnification

The [CPU example](docs/first-order.md#i39--where-does-a-finite-object-form-an-image)
finds an inverted unit image of the 100 mm object. The 25 mm case
is upright and virtual. The finite conjugate solver propagates one
column and independent interval bounds. A nominal identity transfer
after twelve relays still loses those bounds. Reject the result.
A second calculation via vergence verified the signed distances.
The 60-digit check of nine physical ray heights agreed within
6.13 × 10⁻¹⁴ mm. Each half-scale step gave quadratic convergence
near the paraxial limit. Four halvings had left an 8.92 µm gap
error for the real image. Ten gave under 5 nm in both cases.
Two independent reviews, Ruff, precommit, make check (165 Python tests),
six offline browser cases and the locked workspace release suite passed.
The saved design, detector commands
and editor still use their original object conventions.

### I40 · Solid angle at a curved entrance

The [finite point check](docs/point-source.md) traces a 5 mm disk
on the first spherical face. An independent 55-digit integral on
the plane through its rim gives 7.800211 mW for an axial point
at 1 W/sr and 100 mm distance. At object height +5 mm the best gap
is 97.899664 mm. Equal projected-area weights shift it by 1.84 µm.
The checks also cover the opposite height, both curvature signs,
visibility between samples, clipping, a dark sample set and
cancellation. Two numerical counterexamples were reproduced. At
the smallest binary64 length a plane gave π sr instead of the
one-ring estimate 1.710066 sr. Reject unresolved lengths. At a
large lateral offset a different normalization hid a 2.23 × 10⁻¹² m
target miss. Recheck with the batch tracer’s own normalization.
Independent review passed after both fixes. Visibility applies to
the first face in a sequential trace. The existing editor, saved
project and study weights are unchanged. All 288 enabled Linux
workbench tests passed with the new CPU API. Ruff, staged precommit,
make check (166 Python tests), six browser cases and locked workspace
release tests passed.

### I41 and I42 · Preview a point in a saved lens

The [CLI](docs/prescriptions.md#preview-a-finite-object) uses the
same cancellable project job as a future graphical preview. It
takes a single line in version 1.0. An independent reviewer
reproduced the printed values from the 128 × 16 nodes. The
[continuous check](docs/point-source.md#i41--check-the-saved-detector)
at the saved detector gave 1,754.970457 µm RMS. Doubling both counts
three times reduced the error from 0.000580 to 0.000010 µm or less.
The release run on Linux kept a read-only Unicode file byte-identical.
Original collimated focus output matched before and after. Reopening
the export reproduced 13.108176 µm RMS.

Review found a false loss on four oblique rays. The first fix
rejected grazing outcomes. Reducing the aperture to 163.299315 mm
revealed a second failure. The D07 double root labelled all four
rays clipped when the true incident radius was 163.299305589 mm.
[The batch fix](docs/batch.md#i42--can-the-aperture-settle-a-grazing-hit)
keeps the uncertain oblique status. Exact axial clipping is unchanged.
Two more tests found false misses at the launch and equator. Both
now report an unresolved numerical result. Two independent numerical
reviews passed. All 288 enabled native tests passed in debug and
release on Linux. Ruff, precommit, make check with 166 Python tests,
six browser cases and locked release tests passed. See #394 and
#396. I43 tracks other consumers.

### I43 · Focus needs a resolved bundle

On Linux, the [collimated control](data/validation/grazing-lens.json)
moved the detector from 15 mm to 23.365110949 mm with Ctrl + Shift + F.
The spot read 1.25 × 10⁻¹³ µm from four survivors despite four uncertain
rays. A [study](data/validation/grazing-study.json) proposed 23.452650
mm despite a positive-weight grazing ray at +30°. The [derivation and
counts](docs/batch.md#i43--why-one-uncertain-ring-can-change-best-focus)
were checked independently. A 10 pm gap change resolves the ring in
either direction. A zero-weight grazing probe alone leaves focus
available with a warning.

Both files retain the raw ray diagnostics. The affected spot, fit
and refocused file are withheld. The first change still fitted the
survivor variance before discarding it. Review found a representable
1e200 mm gap where that fit overflowed. Skip it and count the equal
weights directly. A study-copy regression also caught a changed error
message. Retain the existing unresolved diagnostic with the surface
ID and reason. The unresolved frame never enters the worker cache.

The [X11 release test](docs/focus-curve.md#i43--recover-from-an-unresolved-ray)
verified the 15 mm detector, three focus shortcuts, button, status
and revision labels. At 24.156 mm row spacing the new result has
eight survivors. Undo keeps revision 2 clearly labelled while the
lens is at revision 3. Redo and Best RMS gave 988.434 µm at 11.625002
mm. Saving a new file preserved all unrelated values and the original
bytes. The usual AT-SPI cache warning persisted. Independent review
passed after the diagnostic export fix. Both CI filters now cover
the grazing inputs. Ruff, staged precommit, make check with 166
Python tests, six browser cases, locked workspace release tests and
288 enabled Linux workbench release tests passed. The release
sweep and grazing scenario passed again after the overflow fix.

### I44 · Uncertain transmission at a known contact

The [six-ring lens](docs/batch.md#i44--a-ring-at-the-critical-angle)
put 16 rays at the critical angle. On Linux eight transmitted and
eight reported TIR. The earlier 6.434862 mm RMS has no physical
justification. The corrected file exports 16 confirmed transmissions,
16 critical angles and 64 front clips. Both formats withhold the
affected spot and focus. The 1.1 export also keeps the zero-weight
fan pair. An independent 60-digit calculation checked both signed
limits and the square-root approach to each. Review caught two
false transmissions at extreme index contrast. A rounded oblique
normal and a rounded axial intermediate exit both hid a small tilt.
Reproduced both before restricting the shortcut to a ray launched
along the symmetry axis. This retains the axial OPL stress test.
The local guard cannot certify upstream rounding. Review passed.

Two X11 release sessions on Linux changed the front index to
1.49999999 and 1.50000001. At a 12 mm gap the results were 32/96
and 16/96, with 7871.197 and 482.374 µm RMS. Undo reported a
critical angle at the rear. Revision 2 remained visible as previous
plots while revision 3 refused the detector shortcuts and Best RMS
button. Redo and Save As preserved both full models and the original
bytes. The separate sweep and grazing run passed. AT-SPI cache
warnings persist. All 288 enabled workbench release tests passed.

Ruff, staged precommit, make check (166 Python tests), six browser
cases and locked release tests passed. G01 verified exact parity
across four CPU variants. A timing check on this shared Linux Xeon
8573C used a single logical CPU and 65,536 rays through the singlet
with no paths. Alternate `3d55cc5` and I44 in 24 pairs of release
processes. Discard two warmups and time five System::trace calls
each. Medians were 26.845 and 26.789 ms, p95 49.828 and 50.043 ms.
The spread precludes a speed claim.

The GPU prototype
passed 10 release tests on each software Vulkan driver including
the near-critical CPU retry. Mesa and SwiftShader each completed
2,236,928 rays with 12 retries and no status mismatches. The
independent retry check found a maximum coordinate difference of
3.1551 × 10⁻¹⁸ m. Physical evidence is still missing. Routing stays off.

### U149 · Show hidden digits in the prescription

The [critical-angle comparison](docs/editing.md#u149--read-a-shortened-number)
showed that 1.49999999 and 1.50000001 painted identical Medium
cells despite different ray counts. A headless egui test reproduced
the collision. Preserve a decimal prefix and show an ellipsis before
any exponent. A second test caught a missing minus sign when the
minimum-width cell could fit only an ellipsis at the normal size.
Use smaller type only when even the shortest useful prefix needs it.
The selected readout uses round-trip scientific notation for long
expansions. Full editable text remains in AccessKit and on the clipboard.

At 1280 × 820 the new release X11 test verified different Medium cell
pixels, exact copy and AT-SPI, both RMS values, an exact image match
on the first Undo and a failed trace on the second. The detector sweep
and grazing tests passed. Two additional X11 runs at both 1280 × 820
and 1024 × 642 verified Undo and Redo twice, both Save As models, the
unmodified source, reopened 482.374 µm RMS and journal cleanup. The
compact screenshots were byte-identical across runs. AT-SPI reported
the usual cache warnings. One X client also logged an XIO error as
the private display shut down after the last assertion. The final
repeat passed. All 290 enabled Linux workbench tests passed in debug
and release with two opt-in tests excluded. The pinned Rust format
and Clippy checks, Ruff and independent reviews passed. Staged
precommit, make check with 166 Python cases, six offline browser
cases and the locked workspace release suite passed.

### U150 · One transmitting radius

The [independent disk integral](docs/spot.md#u150--when-one-radius-predicts-zero-blur)
found 16.139378 µm RMS where 16 singlet rays predict a common
crossing. With 25% transmission the coarse grid still misses
1.973269 µm at its own best plane. A separate scalar Snell trace
confirmed both results and radial convergence. The worker counts
distinct transmitted rings in launch order and carries the count
through cached detector moves. A resolved 1.0 report with one
transmitting ring keeps its sampled optimum and explains the risk in
the CLI, export, editor and detector sweep. Dark and unresolved
traces retain separate diagnostics. The count is independent of
where the worker splits the batch.

In release X11 at 1280 × 820, Best RMS, the sweep, Undo, Redo and
Save As preserved the one-ring design. The old status rounded the
minimum to 0.000 µm. It now shows 6.24e−13 µm. Reopening a copy with
only the ring count changed to 1024 showed 16.139 µm at exactly the
same detector. The critical-angle edit, history, save and reopen
passed at both 1280 × 820 and 1024 × 642. The compact warning is
visible in the [second image](docs/editing.md#u149--read-a-shortened-number).
The usual AT-SPI cache warning appeared. The tests cover both
510 × 570 tabs, a pinned result from revision 5 and ±0.000035 µm
changes from its radius. Independent review caught a stale warning
when starting a drag before the edited aperture finished tracing.
The reproduction failed first. A preview now waits for its own trace.
Both reviewers passed the result. All 292 enabled native tests passed
in debug and release with two opt-in cases skipped. Formatting,
Clippy, Ruff, the release X11 sweep and critical-angle trial, make
check with 167 Python cases, all six browser cases and locked release
tests passed.

### U151 · Check sampling at a fixed detector

[2× rings](docs/spot.md#u151--check-a-fixed-detector-in-the-editor)
is one validated 1.0 revision. The original and projected ray counts
bound each step. A new trace replaces selected ray IDs. The old
selection remains associated with the previous plot until then.
Retry can reuse a completed trace of the refined grid if cancellation
arrived late. The test checks the actual exit table and count.
The previous single-radius pin keeps its own warning. A new trace
can add a line above the result. The footer now requests a layout
pass if the result would disappear below the window. An early
confirmation message also hid the focus curve at 1280 × 820. The
wide window now shows confirmation on the existing status line.
The rendered chart title was absent in AT-SPI. The chart now exposes
its name, physical range and units as an image.

In release X11, four keyboard doublings kept the exact copied gap,
through-focus curve and 16 azimuths. Undo, Redo, Save As and reopen
returned 16.107 µm at 16 rings. At 510 × 570 two clicks at a clipped
pupil changed the RMS to 1.204 then 1.014 µm. A separate decimal
trace agreed at all six grids. The warning survived the first click.
The two-ring model recovered exactly in a fresh process after a
forced interruption of the disposable child. The original file and
journal stayed byte-identical. A third run reached 1,048,576 rays,
rejected the next doubling and undid to 524,288 rays. A unit test
caught an extra decimal digit at the 8 MiB file boundary. The
normal multi-field Open and recovery guards keep 1.1 studies out
of the editable grid. Two independent reviews covered sampling
and UI behavior. The X11 AT-SPI cache warnings persist.
All 295 enabled debug and release workbench tests passed with two
opt-in tests skipped. Formatting, Clippy, Ruff, the release X11 sweep,
staged precommit, make check with 167 Python tests, six browser cases
and the locked workspace release suite passed.

The [Linux job on fe12f2d](https://github.com/david-hoffman/meridian-optics/actions/runs/50842847258/job/156919283458)
missed Plots when opening a study at 510 × 570. The reduced padding
moved the tab. The old 770 px click at x = 355 landed in empty space.
The debug lens study and release dense pair both reproduced this on
X11. With the narrow click at x = 301 both study routes returned to
the unsaved −51 mm cell. The dense pair showed 1,022,234 current
and 344,578 pinned hits outside the frame. The wider clicks and
all original assertions remain in place.

The [installed recovery pilot](docs/debian-pilot.md#u125--recover-an-interrupted-edit)
passed with this release binary and `5c986f0`. Offline Debian
13 amd64 restored 48.93712567890123 mm on upgrade and
47.68712567890123 mm on rollback, including the rejected paste.
Removal left the two journals, recovered files, originals and
unrelated file intact. Candidate ELF SHA-256 was
`c475dfe26eedf0ee28d4ad597897b7a50c12677ab0bfca7e772118ada3f504db`.
The package stayed private. See [#405](https://github.com/david-hoffman/meridian-optics/issues/405)
for the installed file-version checks. Physical editing remains open on
Linux. The owner deferred listening under U23.

### Designer review

The [first U111 review](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7903566571)
is complete. On macOS 27.3 at `a895c30`, the designer recommended locking
the spot scale before using Best RMS. Open, Save and surface selection worked
well. The two study commands and the route back to the editor were
unclear. The designer wanted to see a ray fan for the lens being edited.

[U137](docs/workflow-review.md) compares OSLO, CODE V, OpticStudio and
Quadoa from four independent reviews of vendor documentation. In the
Debian 13 CLI, changing the rear radius to −51 mm gave 13.004 µm at the
original gap. Reopening the refocused copy gave 12.725 µm at 49.114016 mm.
[Proposal posted to #254](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7903809318)
with [#337](https://github.com/david-hoffman/meridian-optics/pull/337).
Merged as `88ff3f2` with the reviewed `abc5c42` tree. All four PR
checks and six local offline browser cases passed.
No vendor software was run.

The [second review](docs/mac-m2-session.md#u111--designer-review) covered the
proposal and the revised Mac screens. The designer wants Quick Focus
beside the detector, live analysis windows that can dock, resize and
detach, dimmed results clearly marked outdated after cancellation and
original and proposed values side by side during recovery. Keep #254
as the feedback record for follow-up screens.

### Integration evidence

[F07](https://github.com/david-hoffman/meridian-optics/pull/257)
merged as `a895c30` with the same tree as reviewed commit `0cc7163`.
All four checks passed. [README progress](README.md) uses the accepted
[roadmap gates](ROADMAP.md#milestones-and-exit-tests) and the current
milestone’s tracker rows. Run `make preview` when either changes.
The seven gates advance on acceptance, independently of task counts.
CI checks the SVG and its Markdown alternative text together.

[F08](docs/development.md#offline-browser-checks) merged in
[#320](https://github.com/david-hoffman/meridian-optics/pull/320) as
`ae4187e` with the reviewed `382a9b7` tree. All four PR checks and
both main checks passed. It adds an optional
`make check-browser`. In Debian 13, Python Playwright 1.62.0 and
Chromium 156 exercised the board, row 200 and lens comparison at
1,366 and 390 px in about six seconds. Seven disposable faults failed
as expected, including an incorrect slider step, an altered file
passing comparison and a change in reported RMS during zoom. That
version loaded generated HTML in memory.
See [#319](https://github.com/david-hoffman/meridian-optics/issues/319).

[F09](docs/development.md#offline-browser-checks) merged in
[#328](https://github.com/david-hoffman/meridian-optics/pull/328)
as `6f33485` with the reviewed `c80f50e` tree. All four PR checks and
both main checks passed. Each page gets a private browser
context with only its HTML available. All six cases passed on Debian
13 with Chromium 156. A missing sibling script and broken bookmark
startup passed F08 and failed F09. An external image, a sibling frame
and a wrong character encoding also failed. The browser blocked `file:`
navigation, so the test intercepts a synthetic URL and uses actual
temporary JSON files. Keep file-manager launch, native dialogs and
physical displays open. See [#326](https://github.com/david-hoffman/meridian-optics/issues/326).

[U134](docs/storage.md#u134--exit-just-after-replacing-the-project)
merged in [#323](https://github.com/david-hoffman/meridian-optics/pull/323)
as `f33de92` with the reviewed `3ac89b3` tree. All six PR checks and
both main workflows passed. For both schemas on Debian 13, exit
before folder sync left the +0.25 mm edit visible and the +0.125 mm
checkpoint separate.
The stale handle failed and a fresh replacement kept both backups.
Moving the exit to the earlier backup sync failed the new test.
In an [X11 interruption](https://github.com/david-hoffman/meridian-optics/issues/321#issuecomment-7901715323),
the project held 48 mm while the older checkpoint restored
48.62540776710226 mm. In another run the checkpoint had caught up.
The normal Linux smoke run also passed with 84 captures.
The [installed Linux trial](docs/storage.md#installed-linux-trial)
repeated the interruption after upgrade and rollback. A read-only
test recovery directory held the older checkpoint in place. All eight
files survived purge byte for byte. See [#5](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-7901994766).
Repeat with separate profiles on clean physical desktops.
Power loss and cross-version migration remain outside this check.

[U109](https://github.com/david-hoffman/meridian-optics/pull/253)
merged as `1c7787a`, matching reviewed tree `c17cf1c`. Six checks passed.
The [Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/50661094309/job/156323815288)
matched all 29 [capture requests](prototypes/workbench/macos/README.md#u109--investigate-a-missing-window-header)
across two full probes and the five-frame package pilot. Both constructed
views counted 37,951 of 41,088 header pixels. The original failure in
[W16](https://github.com/david-hoffman/meridian-optics/pull/249)
remains unexplained. Keep [#250](https://github.com/david-hoffman/meridian-optics/issues/250)
open. The [stock Mac recurrence](https://github.com/david-hoffman/meridian-optics/issues/250#issuecomment-7896639300)
on [#290](https://github.com/david-hoffman/meridian-optics/pull/290)
at `0a6b1fb` had correct optics and dimensions but an entirely uniform
buffer, zero navy pixels and no extra discarded pass. The probe now
checks a renderer callback for the constructed lens before its single
capture. Five negative controls failed on Linux and the valid 1,024 × 642
image matched the original bytes. The [Mac rerun](https://github.com/david-hoffman/meridian-optics/actions/runs/50694797920/job/156430039030)
on `ebec001` matched all 29 requests. Both constructed views painted
frame 59 and counted 37,951 of 41,088 header pixels on the single
request at frame 60.

The [next blank image](https://github.com/david-hoffman/meridian-optics/issues/250#issuecomment-7897835414)
came from the study at step 68 on `28f05f7`, after the constructed lens
passed. It was entirely transparent. The [unchanged rerun](https://github.com/david-hoffman/meridian-optics/actions/runs/50700930812/job/156453055542)
passed all 29 captures. Both study images had 31,017 header pixels.
The [new capture check](prototypes/workbench/macos/README.md#u109--which-paint-preceded-the-readback)
merged in [#301](https://github.com/david-hoffman/meridian-optics/pull/301)
as `2f36e86`, matching the reviewed `8148c8a` tree. Six PR checks and
four post-merge checks passed. Both [Mac jobs](https://github.com/david-hoffman/meridian-optics/issues/250#issuecomment-7898523334)
matched all 29 requests. It observes the intervening renderer
callback for each pending read. All 48 Linux captures across four
workflows passed. The study image matched the earlier build exactly
at 1,024 × 642. A missing callback, stale frame, dimension mismatch,
transparent buffer and other negative controls stopped on the first
request. No fallback image or relaxed threshold. Keep #250 open.
The [next failure](https://github.com/david-hoffman/meridian-optics/issues/250#issuecomment-7903003099)
on `eb4bfd0` came from the reopened +6° F-line comparison. The callback
ran at frame 140 and pass 152 with the expected size. The next frame
returned a fully transparent buffer. The [two Linux controls](docs/mac-readback.md)
distinguished skipped and zero-filled reads. Both failed at the original
header check. The Mac cause remains open.

[U109 and W29](https://github.com/david-hoffman/meridian-optics/pull/341)
merged as `350af53` with the reviewed `f7d57eb` tree and eight passing
checks. The [private diagnostic](docs/mac-readback.md#reproduce-the-private-readback)
instruments a disposable copy of the locked reader alongside the stock
probe. Both Linux controls passed all 12 frames. The ninth read showed
framebuffer 0, GL_BACK and both error flags clear. Skipping it left
the sentinel intact. Simulated zeros produced a separate classification.
Both failed the original paired header check. The full Linux X11
walkthrough passed with 85 captures and the workbench tests passed
with 242 successes and two ignored. The [Mac trial](https://github.com/david-hoffman/meridian-optics/issues/250#issuecomment-7904427356)
passed all 41 captures. At step 100 the private Mac read showed
framebuffer 0, GL_BACK, both flags clear and 32,286 header pixels.
The previous failure remains unexplained. Preserve stock and private
results when following [#250](https://github.com/david-hoffman/meridian-optics/issues/250).

[F06 and U110](https://github.com/david-hoffman/meridian-optics/pull/255)
merged as `d8ad2c9`, matching the reviewed `0824c5a` tree. All ten
Linux and Mac checks passed. The [developer guide](docs/development.md)
covers an opt-in pre-commit hook and Python
lint checks. Local Linux tests exercised both directions of partial
staging. In six paired runs nextest reduced the median from 3.297 to
2.947 seconds. Keep Cargo for doctests and shared-process races.

[U110](docs/storage.md#u110--share-a-file-error) previews a file
operation, category, app version and platform in the File menu.
At 510 × 570 on Linux, opening the menu left the clipboard alone.
Tab then Enter and a separate click copied only the preview. A
successful Open cleared it. Repeat this on a Mac. Study exports,
automatic recovery, trace failures and crashes have no such report.
Keep local errors and journal contents out of support issues.

[U112](docs/foreground.md#u112--keep-the-previous-ray-during-history)
merged in [#262](https://github.com/david-hoffman/meridian-optics/pull/262)
as `66622b7`, matching the reviewed `e1b1976` tree. Six checks passed.
Both [AppKit sequences](https://github.com/david-hoffman/meridian-optics/actions/runs/50665074072/job/156336279204)
held plot 1 through Insert, Undo, Redo and Undo, then showed 2,048
rays at 39.263 µm on plot 5. The Linux control passed at both sizes
and rejected an early result and a lost selection in separate builds.

[U113](docs/linked-views.md#u113--read-the-spot-after-cancellation)
merged as `c20930b` in [#263](https://github.com/david-hoffman/meridian-optics/pull/263)
with the same tree as `a606a72`. All six checks passed. The
[new panel](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7892749415)
identifies the previous radius beside the spot, replacing the delta
with a Retry hint or tracing status. The 510 × 570 keyboard trial and
1,280 × 820 pointer trial on X11 both kept pin 5 at 39.263 µm. The
new result was 388.281 µm, +349.018 µm from the pin. Separate signed
angle and decimal projections matched at both sample counts.

[U114](docs/build-singlet.md#u114--check-the-prediction-before-moving-the-detector)
and [U115](docs/recovery.md#u115--correct-a-rejected-paste-in-a-recovered-copy)
merged in [#264](https://github.com/david-hoffman/meridian-optics/pull/264)
as `4f4bcb3`, matching the reviewed `5afef87` tree. All six checks passed.
The [screenshots](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7893082277)
show the old and updated workflow.
On Linux X11 the 510 × 570 and 1,280 × 820 windows showed the predicted
minimum before refocusing and identified the unapplied paste. Keyboard
and pointer focus both gave 13.108 µm. Recovery kept the last valid lens
on Escape. Another copy applied both corrections, giving 78.481 µm at
a 48 mm gap. Independent meridional traces matched both results.
The first [Linux CI run](https://github.com/david-hoffman/meridian-optics/actions/runs/50667817098/job/156344808607)
at `786e5a9` missed **736 rejected** after a second prediction line
moved the button. The same failure reproduced locally. A single line
restored the original click and the test selected ray 2047 on S1 again.

[U116 and U117](https://github.com/david-hoffman/meridian-optics/pull/267)
merged as `89ca6b0` and [U118](https://github.com/david-hoffman/meridian-optics/pull/269)
as `e3041bf`. The merged trees matched `304e171` and `962a8ca` respectively.
All ten checks on the first change and six on the second passed. Both
Linux and Mac ran the workbench suite and native probes.

[U116](docs/linked-views.md#u116--follow-the-aperture-through-a-reorder)
identifies the clipped surface in the displayed layout and ray path
when the grid order has changed. On Linux X11 with 1,048,576 rays,
moving `rear` up put it in row 1. After Cancel the old plot
still showed ray 728320 at S2 rear. Retry cleared the ray, a new click
selected S1 and Undo restored the original order. Both orders passed
670,720 rays at 2,827.650 µm RMS. A separate calculation confirmed
the clipping heights and spot radii at both sample counts.

[U117](docs/screen-reader.md#u117--hear-whether-a-paste-changed-the-lens)
adds the outcome of a rejected paste to the focused field description.
The old Linux build announced the gap error alone. The release build
with this change completed the diagnostic and **No cells changed** on
Enter and on keypad Enter. Both playbacks had 227 active 20 ms blocks
in the final private Orca trial. Escape restored the original radius.
After recovery, AT-SPI reported the full error in the focused field.
Pasting both corrected values cleared the description before Enter.
In one continuous edit Orca reported an invalid radius, twice reported
the same gap error for different bad pastes, then announced −51 mm
after correction and −50 mm after Undo. The [X11 replay](docs/screen-reader.md#correct-several-errors-without-leaving-the-field)
also checked the gap and RMS after correction and Undo.
No recordings or private speech tools are part of the repository.

[U127](docs/screen-reader.md#u127--hear-which-action-could-discard-your-edits)
merged in [#300](https://github.com/david-hoffman/meridian-optics/pull/300)
as `8b71a72`, matching the reviewed `288e7ea` tree. Six PR checks and
four post-merge checks passed.
It focuses Keep editing on entry to the unsaved changes prompt. A delayed
accessibility click from a previous prompt no longer targets the
current buttons. X11 retained the invalid radius of 0 on Escape and
Enter. Cancelling Open kept the unsaved minimum-RMS detector gap.
Orca silently adopted the focused button from window focus, so a
status message supplies the warning in that case. From a field the
button description alone avoids duplicate speech. The private Linux
audio test completed all eight targets. Listening and VoiceOver remain
deferred under U23.

[U128](docs/path-entry.md#u128--return-to-an-unfinished-edit)
merged in [#303](https://github.com/david-hoffman/meridian-optics/pull/303)
as `12ad6f8`, matching the reviewed `12d9d15` tree. Six PR checks and four post-merge checks
passed. It returns keyboard focus to a live
prescription draft when Open is cancelled or fails. The original
Debian 13 X11 build lost focus on cancellation, a missing file and a
version 1.1 study. The fixed build copied the exact rejected pair and
Escape returned to −50 mm at 1,280 × 820 and 510 × 570. The scripted
sequence retained the same recovery bytes until successful Open.
All 235 enabled workbench tests passed in debug and release. Two
opt-in probes stayed excluded. Repeat native dialogs on real desktops.

[U129](docs/recovery.md#u129--when-recovery-cleanup-fails-after-save)
merged in [#306](https://github.com/david-hoffman/meridian-optics/pull/306)
as `e510bf9`, matching the reviewed `cfd45d4` tree.
Six PR checks and four post-merge checks passed. It keeps a failed directory sync pending
after removing a recovery checkpoint. The old Debian 13 X11 build
cleared the warning at two seconds without a second call. With the fix
two injected I/O errors left the warning visible until the next sync
succeeded. The saved lens matched the journal model byte for byte.
Exiting before backoff retried once. A second failure at exit was
reported on standard error. A fresh edit replaced the removed journal
and survived interruption. All 16 journal tests passed, including
substituted names and directories. Device power loss remains untested.

[U130](docs/recovery.md#u130--which-copy-needs-attention)
merged in [#311](https://github.com/david-hoffman/meridian-optics/pull/311)
as `7b7e29b` with the reviewed `5d6ce53` tree. Six PR checks and
four post-merge checks passed. It separates cleanup from recovery
updates and unavailable storage. In two private Debian 13 runs Orca
finished “Project saved” followed by the cleanup warning once. Two
injected failures left the saved bytes intact. In a separate run a
fresh edit replaced the warning and survived termination. All 236
enabled workbench tests passed. The VoiceOver repeat belongs to deferred U23.

[U131](docs/recovery.md#u131--return-to-an-unfinished-edit)
merged in [#313](https://github.com/david-hoffman/meridian-optics/pull/313)
as `8c9d9f6` with the reviewed `b5e65b0` tree. All eight PR checks and
six checks on main passed. It restores keyboard focus when
a user leaves the recovery picker. Escape at 1,280 × 820 and Close at
510 × 570 both returned the exact rejected paste in the Debian 13 X11
workbench. The old build left no entry focused. A separate interruption
test kept the draft after cancelling replacement and restored a
51.125 mm radius after confirming. The original checkpoint stayed
unchanged. See [#310](https://github.com/david-hoffman/meridian-optics/issues/310).

[U132](docs/linked-views.md#u132--compare-spots-during-a-focus-sweep)
and U133 merged in [#318](https://github.com/david-hoffman/meridian-optics/pull/318)
as `5b621b1` with the reviewed `8a141c5` tree. All six PR checks
passed. U132 fixes a stale comparison when a
designer pauses during a drag, then moves again. Both controls failed
the first-frame test before the fix. They now show the previous plot
number and hide the difference from the pin until the new result is
ready. On Debian 13 X11 the chart held ±80 µm at a 50.599725 mm gap.
It counted 1,108 hits outside the view, with all 2,048 still reaching
the detector. Automatic fitting returned on release. Undo and Escape
both restored the full original detector gap in separate tests.
See [#316](https://github.com/david-hoffman/meridian-optics/issues/316).

[U133](docs/editing.md#u133--paste-a-two-row-prescription)
uses one paste to replace both radii and both gaps. On Debian 13 the
X11 clipboard preserved the mixed units and typographic minus. After
Enter the saved lens had radii 52 and −51 mm and gaps 6.25 and
48.125 mm. Saving after Undo and Redo reproduced each complete file
byte for byte. The [test](https://github.com/david-hoffman/meridian-optics/issues/317)
covers one revision and no mutation before Enter. The combined
workbench suite passed 241 tests with two opt-in probes excluded.

[U135](docs/editing.md#u135--correct-a-rejected-row-move)
and W26 merged in [#330](https://github.com/david-hoffman/meridian-optics/pull/330)
as `b9fe0da` with the reviewed `6e8f4d2` tree. All eight PR checks
and all three main workflows passed. U135 fixes a lost keyboard target
after a rejected row move. The original X11 workbench left the cell
highlighted but Copy returned nothing. The regression failed before
the fix. Pointer and AccessKit activation now return focus to the
original cell and retain the error. On Debian 13 the corrected −51 mm
rear radius could move first. Undo and Redo reproduced both saved
files byte for byte. Reopening kept `front` as the stop in row 2.
All 2,048 rays passed. The 3,421.323 µm RMS matched an independent
ring calculation. The workbench passed 242 tests with two opt-in
probes excluded. See [#329](https://github.com/david-hoffman/meridian-optics/issues/329).

The [private Debian trial](https://github.com/david-hoffman/meridian-optics/issues/329#issuecomment-7902339041)
reproduced the clipboard failure in the earlier build. The upgraded
application passed the correction, and the rolled-back application
reopened the moved lens and saved an identical copy. Purge preserved
the project. [Scaled X11 trials](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-7902349624)
passed at 1×, 1.5× and 2×, including compact 1× and 2× windows.
The known AT-SPI cache warning recurred. The [Linux job](https://github.com/david-hoffman/meridian-optics/actions/runs/50733237585/job/156551732710)
also checked the native labels and saved files. The [Mac job](https://github.com/david-hoffman/meridian-optics/actions/runs/50733237585/job/156551732380)
passed the focus regression in the test harness.

[U138](docs/editing.md#u138--enter-a-plane-radius) accepts Inf,
Infinity and ∞ in Radius. [#346](https://github.com/david-hoffman/meridian-optics/pull/346)
merged as `2d02ecf` with the reviewed `f63e0c1` tree. All six PR checks passed.
All three become the standard plane shape. Before the change the
editor rejected Inf and flagged a valid plane ahead of the actual
bad gap in a pasted rectangle. Both regression cases now pass.
On Debian 13 the workbench passed 243 tests with two opt-in probes
excluded. The native X11 check typed inf, undid and redid it,
pasted ∞ and reopened a new copy. AT-SPI confirmed the first
surface was still the stop. The first test expectation omitted
the stop label. The corrected check validated the full name and
the same [rendered frame](docs/screenshots/plane-radius.png).
Both focal lengths read 100.000 mm and all 2,048 rays passed.
See [#343](https://github.com/david-hoffman/meridian-optics/issues/343).
Physical desktop input remains open on Linux. Listening is deferred.

The full U138 X11 walkthrough finished with 100 captures and 180 AT-SPI
checks. The existing cache warning recurred. [Shared with the designer](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7904816098).

[U139](docs/editing.md#u139--drag-a-surface-by-its-row-number) adds a
grip to visible surface numbers. [#348](https://github.com/david-hoffman/meridian-optics/pull/348)
merged as `b71c44f` with the reviewed `0fee638` tree. All six PR checks
passed. [Shared with the designer](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7904998078).
It shares validation and history with Move up and Move down. The first
implementation used the last pointer position in the frame. A release
outside followed by motion over the second row reordered the lens.
The corrected test covers both event orders and uses the actual release
position. A draft, scrolling, hidden grid, focus loss or newer revision
cancels the move. The grip adds no tab stop.

On Debian 13 the workbench passed 249 tests with two probes excluded.
The first X11 check saw no rejection message after a timed gesture.
A diagnostic run reached the expected error. The test now observes the
pending drop destination through AT-SPI before releasing the button.
Both the invalid move and the corrected move passed with this check.
Undo and Redo saves matched the two previous files byte for byte.
Reopening preserved the stop. The 200-row blank-lens workflow,
repository checks, six offline browser cases and release workspace
tests passed. See [#345](https://github.com/david-hoffman/meridian-optics/issues/345).
Keep physical Mac and Linux input checks open.

[U140](docs/linked-views.md#u140--zoom-a-locked-comparison) adds
wheel zoom to the layout and spot. [#350](https://github.com/david-hoffman/meridian-optics/pull/350)
merged as `0de4320` with the reviewed `cd4cc41` tree. All six PR checks
passed. [Shared with the designer](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7905245378).
The [Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/50753501910/job/156615591700)
saw 32,286 masthead pixels and no GL errors on private read 9. U109
remains open.
Before the change the layout grip stayed put and the spot remained
at ±80 µm after wheel events. The two regression tests now verify
cursor anchoring, the shared projection, picking, focus and Fit.
Two further cases cover short panels, modifiers, high resolution
scrolling and detector drags. The Debian 13 workbench passed 253
tests with two opt-in probes excluded. The X11 test matched the
two original plot crops after Fit and the two saved JSON files byte
for byte. AT-SPI confirmed revision 2 and 13.108 µm against 39.263 µm
with all 2,048 rays. The known cache warning recurred. See
[#347](https://github.com/david-hoffman/meridian-optics/issues/347).
Repository checks, six offline browser cases, release workspace tests
and the independent review passed. Physical mouse and trackpad
evaluation remains open.

[U141](docs/screen-reader.md#u141--read-the-spot-scale-while-zooming)
and [U142](docs/linked-views.md#u142--finish-the-wheel-walkthrough-at-the-saved-focus)
merged in [#360](https://github.com/david-hoffman/meridian-optics/pull/360)
as `79a9b59` with the reviewed `b297bbc` tree. All six PR checks passed.
The changes address
[#355](https://github.com/david-hoffman/meridian-optics/issues/355)
and [#357](https://github.com/david-hoffman/meridian-optics/issues/357).
The initial egui test found no zoom button. The 955 px test caught
overlapping controls before tightening narrow button padding. On
Debian 13, keyboard and wheel crops matched at ±20 µm and restored
the same ±80 µm framing. AT-SPI reported the y range and 46 shown
and 944 pinned hits outside. The first full run failed when Undo left
a checkpoint after that walkthrough. A controlled interruption reproduced
the recovery prompt consuming the next name click. Redo now clears
that draft through the application. Both saved files stay byte-identical.
Independent reviews passed. Workbench Clippy and 254 tests passed,
with two opt-in probes excluded. The full private X11 session passed
109 captures and 195 AT-SPI assertions. The known cache warning persists.
The separate wheel run also passed without AT-SPI. Precommit, Ruff,
repository checks, six offline browser cases and release workspace tests
passed. The browser check rejected a new tracker row added mid-run, then
passed on the matching staged board and tracker. Human listening is deferred.
The [Mac probe](https://github.com/david-hoffman/meridian-optics/actions/runs/50757001193/job/156626919553)
in #354 still saw 32,286 header pixels and no GL error on read 9. U109
remains open.

[U143](docs/imaging-study.md#u143--choose-a-lens-and-return-to-its-prescription)
merged in [#364](https://github.com/david-hoffman/meridian-optics/pull/364)
as `a986625` with the reviewed `d02eb34` tree and six passing checks.
It closes
[#359](https://github.com/david-hoffman/meridian-optics/issues/359).
An X11 probe entered from compact Plots with rear radius −51 mm.
Neither the return button nor Escape after widening restored focus.
Copy left the clipboard sentinel unchanged in both. The new egui
test also failed at 510 px. Both exits now reveal the selected cell.
The File menu identifies the examples and retains both shortcuts.
The [compact menu](docs/screenshots/study-menu-compact.png) fits at
510 × 570. The narrow title only shows the save status. The X11 test
checks the file name after widening. Both return paths restored
the unsaved radius, Copy and Undo, with identical saved bytes.
The Mac probe now checks egui cell focus on all three study returns.
The native VoiceOver evaluation is deferred under U23.
On Debian 13 the targeted studies passed 44 captures and 56 AT-SPI
checks. Clippy, 261 workbench tests (two opt-in probes excluded),
Ruff, repository checks, six offline browser cases, release workspace
tests, precommit and independent review passed. The full X11 run passed
119 captures and 210 AT-SPI checks. After the last assertion the private
display logged an XIO error at teardown. The driver exited successfully.
The separate Linux control of the Mac harness passed all three focus
checks, 12 rendered frames and five detector states.
In the [hosted Mac probe](https://github.com/david-hoffman/meridian-optics/actions/runs/50769065948/job/156666939260),
read 9 counted 31,908 of 41,088 header pixels after the label change.
The GL error flags were clear. Keep U109 open for an actual failure.

[U144](docs/focus-curve.md#u144--explore-a-range-without-changing-the-lens)
in [#369](https://github.com/david-hoffman/meridian-optics/pull/369)
at `66a9690` on `development/detector-sweep` addresses
[#362](https://github.com/david-hoffman/meridian-optics/issues/362).
The modal inspects two limits in mm using the committed exit bundle.
Only the inline curve changes the detector on click. The initial X11
checks found a missing action, header overlap at 955 × 570 and a near
label at x = −33 after resizing. The compact header and recentering
fixes kept the controls visible down to 510 × 570. Done and Escape
preserved the selected cell, file bytes and Undo history. The sweep
passed at 1×, 1.5× and 2× in separate X11 sessions.

The four clear and four clipped endpoint radii agreed with independent
signed meridional traces, direct projections and the CPU to 10⁻⁸ µm.
The Mac script's first Linux control used the wrong 19.939 µm target
for the current gap. That was the 8 mm **beam** with 2,048 hits.
The 4 mm front **aperture** with a 10 mm beam passes 1,312 rays. The
independent trace gave 19.967618203 µm, matching the earlier X11 result.
The corrected control passed all 12 frames with the original readback order.
Debian 13 passed workbench Clippy, 267 tests (two opt-in probes excluded),
125 full X11 captures and 224 AT-SPI assertions. The usual AT-SPI cache
warning persisted. Ruff, repository checks, six browser cases, locked
release tests, precommit and independent numerical and UI review passed.
[Pair of sweep examples sent for review](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7908134358).
The later U111 review is complete. Physical keyboard checks remain
open on Linux. VoiceOver is deferred.

The [U17 notice commands](docs/workbench-licenses.md#generate-and-check)
in #346 verified 253 registry packages, one
vendored dependency and 258 texts on Debian 13. Ordinary verification
returned zero. The release command returned one and printed all three
pending items. Four workbench notice tests passed. Disabling the
release rejection in a disposable copy failed the new check. The
changed digest test preserved the prior notice file. Keep the release
review open in [#33](https://github.com/david-hoffman/meridian-optics/issues/33).

W28 and W30–W31 cover
the clipped boundary and dispersive reference cases separately.

[U118](docs/screen-reader.md#u118--hear-whether-the-project-was-saved-or-opened)
confirms file outcomes through a persistent accessibility status.
Save As and two further saves each produced “Project saved” with
Orca on Linux. Open reported success, then keyboard navigation read
the corrected rear radius and gap (−51 mm and 48 mm). The full stored
JSON matched. A missing file gave “Open failed” instead of the same
“frame” response as a successful Open. A separate trial covered a
Save As collision. No path or raw file error enters the live result.

[U119](docs/debian-pilot.md#u119--check-the-application-source-before-comparing-packages)
found three source files from a later revision beside an older private
Linux executable. The original 53 inputs matched `3c2b250`. A rebuild
reproduced that executable byte for byte. All 60 current inputs matched
`e3041bf`. The Xfce and offline Debian 13 trials installed, upgraded,
rolled back and removed the packages. All six focus saves matched.
Apply the source check to future Linux trials. Repeat the comparison
for the Mac build before drawing conclusions about release inputs.

[U120](docs/screen-reader.md#u120--repeat-a-save-after-focus-returns)
repeated the file test with two controlled lock delays on the private
Linux build. Orca read the corrected radius before both repeated save
confirmations. All 25 targets finished and the resulting bytes matched
the 21-message trial. Keep the recorder tolerance at 100 ms.
In a [keyboard conflict trial](https://github.com/david-hoffman/meridian-optics/issues/268#issuecomment-7893777635)
Orca reported “Save failed” after an outside edit. Saving a new copy
kept the external file unchanged. The new copy and its backup held
the expected current and previous gaps.

[U121](docs/path-entry.md#u121--which-project-will-save-update) adds
**File → Show project path**. Ctrl+Alt+P on Linux or Command+Option+P
on Mac requests the current destination. The keyboard trial on Linux
distinguished two copies of the same filename after a failed Save As.
The File menu worked at 510 × 570 and 1,280 × 820. The clipboard marker
and the previous error report survived. A reused Close button passed
the AT-SPI inspection but Orca ignored its second focus event. A new
identity on each opening restored [both spoken paths](docs/screen-reader.md#u121--identify-the-destination-after-a-failed-save-as).

[U119–U121](https://github.com/david-hoffman/meridian-optics/pull/273)
merged as `dd79ade` with the reviewed `59e11a5` tree. Six PR checks
and four post-merge checks passed. The [upgraded Debian application](https://github.com/david-hoffman/meridian-optics/issues/272#issuecomment-7894518262)
kept the correct path and gap through a collision. [Both builds](https://github.com/david-hoffman/meridian-optics/issues/272#issuecomment-7894687939)
recovered each other’s interrupted edits using the same schema. The
installed studies passed on virtual X11 through rollback and removal.

[U122](prototypes/workbench/macos/README.md#u122--distinguish-two-project-folders)
checks the shortcut, two Unicode paths, a rejected overwrite and the
return to row 200. The Linux control passed twice. An independent
81-digit vector trace gave 128 transmitted rays and 3.768847229153922 µm
RMS at 48.93712567890123 mm. [PR #275](https://github.com/david-hoffman/meridian-optics/pull/275)
merged as `9907b64` with the reviewed `3a00f09` tree. Six checks passed.
The [ordinary and private Mac probes](https://github.com/david-hoffman/meridian-optics/issues/274#issuecomment-7895100826)
both verified all four native focus transitions. Physical keyboard
routing and listener checks remain open.

[U123](docs/storage.md#u123--when-a-save-needs-confirmation) fixes a
false save confirmation after the project was replaced and its folder
failed to sync. In Debian 13 X11 trials, the old retry skipped the sync
and Undo could hide the difference between the editor and disk. With
the fix, retry checks identity and bytes before another sync. After
Undo the checkpoint held 49.152542372881356 mm, the file held
48.62540776710226 mm and Open required confirmation. Persistent errors,
successful retry, failed backup sync and external replacement passed.
See [#276](https://github.com/david-hoffman/meridian-optics/issues/276).
These injected errors cannot establish durability through power loss.

[PR #277](https://github.com/david-hoffman/meridian-optics/pull/277)
merged as `599980e` with the reviewed `bcf29dc` tree. Six PR checks and
four post-merge checks passed. The [installed release trial](https://github.com/david-hoffman/meridian-optics/issues/276#issuecomment-7895240036)
repeated the fault cases. [Orca and the Mac probes](https://github.com/david-hoffman/meridian-optics/issues/40#issuecomment-7895275909)
checked the two paths. The [offline Debian trial](https://github.com/david-hoffman/meridian-optics/issues/276#issuecomment-7895453477)
preserved the saved lenses across downgrade and removal.

[U124](docs/screen-reader.md#u124--identify-the-glass-after-unpinning)
merged in [#281](https://github.com/david-hoffman/meridian-optics/pull/281)
as `85b0247` with the reviewed `d0d304c` tree. Six PR checks and
four post-merge checks passed.
It keeps S2 N-F2 in the accessible chart name after unpinning and
reopening a glass trial. The old chart spoke only the source title.
At 0° the independent weighted calculation gave 714.136537 µm for
all three lines and 782.603758 µm for F. [Orca](https://github.com/david-hoffman/meridian-optics/issues/280#issuecomment-7895971777)
completed the updated single and paired names on a virtual output.
U118 added an initial status bar in flat review. The current pair
is at stops 10 and 12. A saved study identifies the embedded media
without retaining the trial history.

**Deferred U23** — When resumed, check whether a listener can choose the right folder
from the path alone, close the dialog and resume editing the same cell.
Repeat with similar names, punctuation and non-ASCII characters.
Keep independent listening and VoiceOver open in [#40](https://github.com/david-hoffman/meridian-optics/issues/40).

## Check existing work first

* Keep original designs and review earlier saves from the prototype.
  [U66–U68](docs/long-prescription.md#u66-and-u67--keep-a-draft-while-changing-focus)
  fixed draft loss around menus and [composition](docs/ime.md#u68--compose-a-prescription-value).
  [U71–U74](docs/long-prescription.md#u71-and-u73--undo-before-saving)
  fixed Undo immediately before Save, accessibility selection followed
  by paste and history after removing a selected row. Confirm the
  intended values and the destination row.
* Recompute designs that depend on an exact aperture tie. At
  (0.01875, 0.025000000000000005) m, [D12](docs/radius.md) gives a
  radius one binary64 step above 0.03125 m. The old result admitted
  a ray through that aperture. Check clipping again before comparing
  spots. Refraction can still accumulate roundoff near a rim.
* The [recovery journal](docs/recovery.md) contains plaintext draft
  data. Use synthetic projects in isolated test profiles. Never commit
  personal designs, local recordings, private builds or credentials.

### Supporting desktop measurements

For the [singlet](docs/build-singlet.md), 2,048 rays should reach the
detector at both gaps. Moving from 49.152542 to 48.625408 mm reduces
the RMS radius from 39.263 to 13.108 µm. In the separate [row 200
fixture](docs/long-prescription.md), the beam and sampling differ.
Expect 128 rays and 2.463 then 3.769 µm. Both [Mac probes](https://github.com/david-hoffman/meridian-optics/actions/runs/50647216860/job/156280455471)
matched the edited bytes, including the Unicode copy. Keep the single
and pinned counts distinct when checking [dense views](docs/linked-views.md#u86--which-hits-are-outside-the-view).
Some redraws exceed one frame.

In [U101](docs/long-prescription.md#u101--read-the-selected-radius-in-both-themes)
the selected rear radius improved from 4.442:1 to 5.879:1 in the light
palette and from 4.358:1 to 5.768:1 over the error fill. X11 at 1× and
2× gave the same results. Retain theme and scale checks for physical Linux.
In [U102](docs/foreground.md#u102--switch-the-palette-while-a-new-lens-is-tracing)
three million-ray inserts showed the requested palette and previous
result in the same tracing frame. X11 took 60.56–116.35 ms across six
shortcuts. This includes polling and frame transfer.
[U103](docs/recovery.md#u103--restore-the-last-gap-on-row-200) restored
the rejected 0 mm draft over the valid 48.93712567890123 mm gap in
fresh Linux and Mac processes. Both Mac builds preserved the original
file and journal and reopened the exact edited copy.

The [replacement test](docs/storage.md#u104--exit-just-before-replacing-the-project)
retained both original formats and their backups on Linux and macOS
after exiting before rename. [U108](docs/recovery.md#u108--keep-crash-tests-independent-of-file-locks)
isolates crash-test launches from parallel file lock checks. The [linked view checks](docs/linked-views.md#u105--check-a-rejected-path-in-a-native-window)
selected ray 2047 on S1 and cancelled, committed and undid a detector
move. [Both Mac builds](https://github.com/david-hoffman/meridian-optics/actions/runs/50656614283/job/156309848128)
passed at 1,024 × 642. All five RMS readings matched the independent
calculation. During rapid Insert, Undo, Redo and Undo, Linux X11 showed
lens revisions 2 through 5 with plot revision 1. The final image
matched a settled sequence byte for byte in three million-ray trials.

[U125](docs/recovery.md#u125--recover-after-an-installed-upgrade-or-rollback)
merged in [#297](https://github.com/david-hoffman/meridian-optics/pull/297)
as `28f05f7`, matching the reviewed `a0e1f47` tree. Six PR checks passed.
Four post-merge checks passed after the U109 rerun above.
The [installed trials](https://github.com/david-hoffman/meridian-optics/issues/293)
exercised three private Debian 13 builds in two pairs. Both restored a rejected paste
in an untitled copy and saved the committed detector gap exactly.
Upgrade restored 48.93712567890123 mm and rollback 47.68712567890123 mm.
The three original files, two journals, two recovered files and unrelated
file survived removal. The detached spectral pair passed a second trial
on the same launcher code. This interrupts the app in a software-rendered
Linux container. Installer interruption belongs to R03.

[U126](docs/recovery.md#u126--read-a-row-200-draft-with-the-other-mac-probe)
also merged in #297. The [two Mac probes](https://github.com/david-hoffman/meridian-optics/actions/runs/50699803019/job/156445802156)
exchanged the interrupted row 200 edit in both directions. Their binaries
had different hashes. Each produced the same canonical copy as the
two Linux controls. Both U103 checks passed. These are test executables.
The [source build checks](#m2--evidence-and-remaining-work) cover the regular application.

## Earlier research and development

The following research predates the M2 pause. It is background for
a future restart and does not authorize new work.

* **M3** has [paired spectral studies](docs/imaging-study.md), portable
  exports and [independent replay](docs/trace-evidence.md) of 13,006
  records with 45,062 surface hits. A [repeat private Debian installation](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-7893083113)
  at `5afef87` passed the study, lens study and glass trial walkthroughs
  before rollback and removal. See the [installed study trial](docs/installed-singlet.md#i04--reopen-a-study-after-installation).
  [I19](docs/installed-singlet.md#i19--reopen-the-same-study-after-rollback)
  merged in [#279](https://github.com/david-hoffman/meridian-optics/pull/279)
  as `00fb304`, matching the reviewed `d7ad1dd` tree. Six PR checks
  and four post-merge checks passed.
  [Both installed Debian builds](https://github.com/david-hoffman/meridian-optics/issues/278#issuecomment-7895780274)
  recomputed 39.263 µm offline and 45.825 µm from a detached copy
  with a changed detector gap. All 2,070 ray records per export
  matched the independent trace within 10⁻¹² m.
* [I20](docs/trace-evidence.md#i20--check-the-desktop-comparison)
  merged in [#283](https://github.com/david-hoffman/meridian-optics/pull/283)
  as `a507543`, matching the reviewed `c07c8de` tree. Six PR checks and
  four post-merge checks passed.
  Both [Mac probes](https://github.com/david-hoffman/meridian-optics/actions/runs/50690262406/job/156415670147)
  and the X11 export and re-export checked 12,816 rays and 32 metric
  rows for Crown and Achromat. The old scripts accepted a duplicate
  ray, an incorrect d-line coordinate and uniform spectral weights.
  Both updated scripts rejected each mutation.
* [I21](docs/debian-pilot.md#i21--reopen-a-spectral-pair-after-rollback)
  merged in [#286](https://github.com/david-hoffman/meridian-optics/pull/286)
  as `f54ddc7` with the same tree as reviewed `62e5c3d`. Six PR checks and
  four post-merge checks passed.
  Two offline Debian 13 trials reproduced all eight files. The upgraded
  app and the earlier version reopened only study.json at +6° F and
  displayed 89.363 and 56.981 µm. Each restored the saved editor at
  13.108 µm. I19 passed again. Check physical input and a clean Mac
  installation separately.
* [I22](docs/trace-evidence.md#i22--check-projected-focus-and-distortion)
  merged in [#288](https://github.com/david-hoffman/meridian-optics/pull/288)
  as `927ecb0` matching the reviewed `4476d68` tree. Six PR checks and
  four post-merge checks passed.
  Both Mac probes and both Linux exports independently checked the
  focus axes and distinguished chief from centroid distortion. The
  installed Debian versions agreed with the v1 tracer to 6.939 × 10⁻¹⁷ m
  and 2.503 × 10⁻¹³ percentage points. An independent 56-digit
  calculation minimized centered variances for 12,288 area samples.
* [I23](docs/study-export.md#i23--confirm-the-exported-folder)
  merged in [#290](https://github.com/david-hoffman/meridian-optics/pull/290)
  as `26988fa` with the same tree as reviewed `ebec001`. All six PR checks
  and four post-merge checks passed.
  Both platforms detected all five directory sync failures for a pair
  and four for a single. The X11 app retained the destination and
  retried after errors before and after publishing study.json. Both
  full walkthroughs passed, as did Debian upgrade, rollback and
  removal. Keep the parent stable and check any leftover directory
  before retrying. Clean Mac installation and physical use remain open.
* [I24](docs/common-focus.md) merged in
  [#352](https://github.com/david-hoffman/meridian-optics/pull/352)
  as `5542893` with the reviewed `d0caa9c` tree. All eight PR checks
  passed. [Shared with the designer](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7905492562).
  I24 adds the opt-in CPU method `Design::compare_with_focus`. For the saved achromat,
  moving from 95.390000 to 94.938860 mm lowers weighted RMS from 27.672
  to 22.545 µm but raises axial RMS from 1.026 to 16.172 µm.
  All 28 comparison rows matched the independent three-plane reference
  within 5 × 10⁻¹³ mm and 2 × 10⁻¹² µm on Debian 13. An independent
  reviewer found a field order that hid a 0.5 m minimum. The signed
  expansion now preserves it in all six orders. Two reviewers approved
  the additive API, preserving both existing report types. See
  [#349](https://github.com/david-hoffman/meridian-optics/issues/349).
  Repository checks, release workspace tests, six offline browser cases,
  Clippy and 253 workbench tests passed. Two opt-in desktop probes were
  excluded. No change to saved gaps, production sampling, GPU routing or
  desktop layout.
* [I25](docs/common-focus.md#i25--a-rear-aperture-can-hide-lost-rays)
  merged in [#354](https://github.com/david-hoffman/meridian-optics/pull/354)
  as `a9e20d8` with the reviewed `cd5aa5a` tree. All six PR checks passed.
  The crown test uses a 4.925 mm rear semi-diameter.
  The 32- and 64-ring grids both missed an axial loss of 0.505077%.
  Polar sectors and horizontal chords agreed on 97.714203% weighted
  transmission and a 97.855004 mm optimum. A separate vector trace
  confirmed the nine CPU grids within 4.7 × 10⁻¹³ mm in gap and
  3.6 × 10⁻¹² µm in RMS. The I24 output remained byte-identical.
  Tests cover the clear limit, mirrored fields, 1,782 edge probes and
  residual angular error with radial refinement. Two independent reviews
  passed. Keep the production sampler unchanged. The two references
  assume connected sections for this specific lens. On Debian 13 the
  staged checks, Ruff, repository verification, six offline browser cases
  and release workspace tests passed.
  See [#351](https://github.com/david-hoffman/meridian-optics/issues/351).
* [I26](docs/comparison.md) merged in
  [#358](https://github.com/david-hoffman/meridian-optics/pull/358) as
  `c16e2f2` with the reviewed `040eeff` tree. All six PR checks passed.
  [Shared the four detector choices](https://github.com/david-hoffman/meridian-optics/issues/254#issuecomment-7906231522)
  with the designer. [Saved and alternative CPU
  bundles](https://github.com/david-hoffman/meridian-optics/issues/353)
  supplied 49,152 area hits and 2,016 fan departures. Each matched the
  independent signed-angle calculation to 0.00000101 µm. Fault tests
  reject wrong gaps, mixed reports, wrong combined RMS and stale chief
  coordinates. The all-field setting improves the +6° achromat radius
  from 58.09 to 43.55 µm at the cost of axial sharpness. The selection
  keeps manual plot ranges fixed. Chromium 156 on Debian 13 passed the
  six offline cases at 1,366 and 390 px. Reviewed the [desktop
  image](docs/screenshots/comparison-focus.png) and phone layout down
  to 320 px. Precommit, Ruff, repository checks with 145 Python tests
  and release workspace tests passed. Both forms of bundle reuse left
  the checked page byte-identical. Independent review found no blockers.
  No new native analysis layout or change to saved examples.
* [I27](docs/imaging-study.md#i27--inspect-the-ray-fan-of-an-edited-lens)
  merged in [#363](https://github.com/david-hoffman/meridian-optics/pull/363)
  as `7b0d7bc` with the reviewed `eb97acf` tree. All six final checks
  passed for the signed meridional fan in
  [#356](https://github.com/david-hoffman/meridian-optics/issues/356).
  The study reads the 21 probes and chief per wavelength from its original
  CPU snapshot. No new rays, document changes or export fields. The range
  includes hidden lines and both designs. The view uses physical stop y in
  mm, matching the CSV. The [editor proposal](docs/workflow-review.md)
  still has a normalized coordinate under consideration.
  Independent signed-angle checks matched the edited 51.125 mm lens and
  +6° pair within 1 pm. Six Rust cases include blocked chiefs, an isolated
  zero despite dark area samples, and a rendering check for a gap between
  two surviving branches. On Debian 13, Clippy and 260 tests passed, two
  opt-in probes excluded. Targeted X11 runs passed 42 captures and 51
  AT-SPI assertions, including +21.421748 µm at −5 mm, both 1,280 and
  510 px widths, identical restored spot crops and a reopened study.
  The full private X11 run passed 117 captures and 205 AT-SPI assertions.
  The known accessibility cache warning persisted. Precommit, Ruff,
  repository checks, six offline browser cases, release workspace
  tests and independent review passed. [Mac read 9](https://github.com/david-hoffman/meridian-optics/actions/runs/50763391380/job/156648052681)
  from #360 still had 32,286 header pixels and no GL errors. Keep U109 open.
  The [first Mac probe build](https://github.com/david-hoffman/meridian-optics/actions/runs/50766076184/job/156657004829)
  failed before launching. The temporary crate linked only top-level
  modules. On Linux the unchanged PR also failed with E0583 on
  `spectral_plot/fan.rs`. Keeping nested Rust paths in the probe fixed
  that build. The same Linux control passed all 12 frames. The new
  [Mac probe](https://github.com/david-hoffman/meridian-optics/actions/runs/50766796145/job/156659406449)
  passed all 12 frames in stock and private runs. Read 9 again counted
  32,286 header pixels with no GL errors.
* [I28](docs/imaging-study.md#i28--check-the-rim-when-the-spot-reports-100)
  merged in [#366](https://github.com/david-hoffman/meridian-optics/pull/366)
  as `995f475` with the reviewed `c3b3bc6` tree. All six PR checks passed.
  The [Mac readback](https://github.com/david-hoffman/meridian-optics/actions/runs/50771360517/job/156674590886)
  still showed 31,908 header pixels without a GL error on read 9. See
  [#361](https://github.com/david-hoffman/meridian-optics/issues/361).
  The CLI originally said 100.000% transmitted and X11 showed 100.00%
  without a warning for the I25 crown on axis. Six actual zero-weight
  probes had clipped at the rear. The CLI and native study now distinguish
  failed probes from full sampled transmission. No change to flux, filling
  of missing departures or correction of the geometric RMS. Release
  analysis produced byte-identical prescription, rays and summary files.
  Independent checks included the 4.9374 mm F-only clear rim, six unresolved
  aims beyond a 5 mm sphere and the 128-ring grid resolving a sampled loss.
  The [paired image](docs/screenshots/study-rim-pair.png) shows two identical
  20.856 µm spots and a warning on the reference alone. Selecting F changes
  its count from six to two. On Debian 13, workbench Clippy, 262 tests
  (two opt-in probes excluded), 121 X11 captures and 215 AT-SPI assertions
  passed. The known cache warning persisted. No XIO at teardown on this run.
  Ruff, repository checks, six offline Chromium cases, release workspace
  tests, precommit and independent review passed. Keep physical checks open.
* [I30](docs/common-focus.md#i30--when-every-spot-translates-without-changing-size)
  in `c293494` fixes [#368](https://github.com/david-hoffman/meridian-optics/issues/368).
  In the I29 negative control the all-plane crown returned a focus at
  21,594,391,719.746 m in debug and release. With image air all its
  colors must move together. The guard checks the actual interfaces
  and surviving lines. It keeps a genuine 365.622989 mm minimum for a
  clipped dispersive image and a 10¹⁵ m minimum for a weak singlet.
  The four independent controls passed in both profiles. Another
  initial fixture treated a dark crown as unresolved. The exported
  rows showed 6,144 known rear clips. A separate sphere case tests
  unresolved rays.
* [I29](docs/prescriptions.md#preview-a-detector-change) in `b761497`
  addresses [#367](https://github.com/david-hoffman/meridian-optics/issues/367).
  Both focus criteria recompile and retrace the trial before creating
  a new file. Independent skew projections without an axial field
  gave 94.189363 mm for RMS and 95.418576 mm for paraxial F.
  The CLI matched within 10⁻⁹ mm and 10⁻⁸ µm. Reopening copies in m,
  mm and µm preserved every other prescription value. The full X11
  run before I31 passed 125 captures and 224 AT-SPI checks.
* [I31](docs/imaging-study.md#i31--compare-two-detector-positions-for-the-same-lens)
  addresses [#370](https://github.com/david-hoffman/meridian-optics/issues/370).
  A native trial of the CLI copy showed two identical titles without
  positions in the ray fan. The new shared header identifies each
  detector. A 510 × 570 trial exposed a clipped chart edge. The
  compact fan now fits at 196 points high. The final paired trial
  verified both positions at 0° and 6°, a compact dark fan and export
  and reopen with the original files unchanged. The private display
  logged a disconnect after the last assertion. The driver exited
  successfully. The separate study run passed 38 captures and 43
  AT-SPI checks. Usual AT-SPI cache warnings persisted.
  On Debian 13 the workbench passed Clippy and 268 tests (two opt-in
  probes excluded). Pinned Ruff, precommit, repository checks with
  148 Python tests, six Chromium cases, locked release tests and
  independent numerical and code review passed. Keep physical and
  human validation open.
* [I32](docs/imaging-study.md#i32--try-different-fields)
  covers [#373](https://github.com/david-hoffman/meridian-optics/issues/373).
  On Debian 13, editing the two fields on a copy preserved the editor,
  lens, detector and original spectrum. A pinned reference remains
  available. Incompatible field lists suppress a paired plot and export.
  The smoke test began with ±3°, an F reference and line weights 2, 1, 3.
  Reopening the saved −3° and +6° trial recovered field 2, weight 3,
  All and an overall RMS of 50.3565 µm. Independent skew traces matched
  both signed centroids, the F ideal height and RMS to 10⁻⁹ mm for
  heights and 10⁻⁸ µm for radii. The study workflow passed 42 captures
  and 48 AT-SPI checks. The private bus still reports cache warnings.
  Another ten captures covered the dark four-field example, row removal
  by pointer and the fan. The first driver expected a trailing zero on
  57.54 µm. The distance formatter removes it. The underlying value is
  57.540355697 µm. A negative control also exposed Enter submitting
  the old number after a rejected multiline paste. The draft now
  requires a correction. Paged addition, cancellation, invalid samples,
  overflow and composition passed. Workbench Clippy and 274 tests
  passed with two opt-in probes excluded. Both independent reviews
  found no blocker. The two release worker tests passed, as did
  precommit, pinned Ruff, make check with 148 Python tests, six
  offline Chromium checks and the locked release workspace suite.
* [I33](docs/imaging-study.md#i33--change-spectral-weights-and-the-reference-line)
  covers [#374](https://github.com/david-hoffman/meridian-optics/issues/374).
  The trial keeps the line identities and order fixed and uses the
  same temporary copy, validation and cancellation path as I32.
  A 510 × 570 Linux run rejected a zero weight. Export and reopen
  preserved the selected C line, F reference and 2, 1, 3 weights.
  Switching only the reference to d changed the +6° distortion from
  −0.1908% to −0.1340%. A 450 × 450 crop of the actual spot matched
  byte for byte. An independent reviewer checked both chief and
  centroid distortion. The native tests passed 278 cases with two
  opt-in probes excluded, 18 release worker cases and all 12 frames
  of the Linux control for the Mac harness. Pinned Ruff, Clippy and
  the independent skew check passed. The full Linux desktop repeat
  passed 134 captures and 239 AT-SPI checks. The existing cache
  warnings persisted.
* [I34](docs/prescriptions.md#i34--check-the-smallest-ray-weight)
  covers [#375](https://github.com/david-hoffman/meridian-optics/issues/375).
  At `d8045d8` the release CLI accepted a 32 × 16 sample request
  that comparison rejected. Three failing controls covered rounding
  on either side of the normal boundary and total overflow. Validation
  and tracing now share the same compensated normalizer. Keep 1.0
  ordinary sums and the independent covariance limit. Both Debian
  CLI profiles rejected the three subnormal examples before export,
  naming the affected field and line. The neighboring field and joint
  cases exported 2,136 and 4,272 records respectively with byte-identical
  debug and release files. RMS matched the independent +6° F result
  of 56.981042315 µm within 10⁻⁸ µm. A tiny spectral weight alone
  can still trigger a numerical diagnostic in the covariance fit.
  At 510 × 570 the Linux worker rejected 1e−322 on F, retained the
  draft and accepted the correction through export and reopen.
  Cancelling after a similar d-line rejection in dark mode kept
  42.4305 µm. Independent numerical and code reviews, 278 native
  tests, Clippy, pinned Ruff, make check with 149 Python tests and
  six offline Chromium cases passed. Locked release workspace tests
  passed, including all five I34 cases.
* [I35](docs/common-focus.md#i35--read-both-focus-choices-from-the-same-trace)
  covers [#378](https://github.com/david-hoffman/meridian-optics/issues/378).
  A single comparison retains its scalar common fit or failure.
  A failed fit still permits the original spot and a valid paraxial
  choice. The CLI and native snapshot share the two choices and
  unit-preserving detector copy. A separate 56-digit skew trace at
  three planes and the independent binary64 projections agreed to
  1.5 × 10⁻¹⁴ mm on gap and 10⁻¹² µm on RMS. At the mixed minimum
  94.189363124 mm, total RMS fell to 26.144685219 µm while the
  −3° radius more than doubled. The F paraxial gap was 95.418575539 mm.
  The afocal clipped-color stack retained its real RMS minimum.
  On Debian 13, 38 focused release cases, workspace Clippy and two
  independent reviews passed.
* [I36](docs/imaging-study.md#i36--focus-a-study-copy)
  covers [#379](https://github.com/david-hoffman/meridian-optics/issues/379).
  Choose Focus… or Ctrl/Command + Shift + P. Minimum RMS uses the whole
  sampled image. Paraxial uses the reference line. Only a recompiled,
  freshly traced copy can replace the result. Cancel takes precedence
  over a simultaneous reply. The plot settings and existing pin survive.
  The summary compares that pin with the current copy, including after
  a second detector move. Export keeps the resulting prescriptions
  and selected field and line. It does not record the transient command.
  On Debian 13, the initial 700 px frame shortened the selection to
  “#…”. Text bounds in the accessibility tree could extend beyond the
  window even when visible. Both now use the same measured text and
  leave room for the indices. Fourteen tested widths and nine X11 captures
  cover the compact, intermediate and wide toolbars. Clippy, 283
  workbench tests with two opt-in probes excluded, 37 release study
  tests and two independent UI reviews passed. The native trial verified
  both detector choices, the disabled choices for a dark pupil, a C fan with an F
  reference, +6° after reopening and both roles' exported field radii.
  The weighted example fell from 50.3565 to 26.1447 µm. The [−3° spot](docs/screenshots/study-focus-weighted-minus.png)
  grew from 14.507 to 30.935 µm.
  A full X11 pass recorded 142 captures and 252 AT-SPI checks.
  The editor exercises started before the toolbar correction. The
  study process used the corrected binary, also checked separately
  with the stock and weighted trials.
  The Linux control for the Mac probe verified the two choices,
  reload and all 12 frames. It supplies egui events. It cannot qualify
  physical keyboard input, VoiceOver or native panel approval.
  A [clean Debian install](docs/debian-pilot.md#repeat-with-the-i36-release-build)
  of the two stock release builds also passed the I21 detached-pair
  sequence through upgrade, rollback and purge. The independent
  comparison covered 12,816 rays and 32 metrics in each replay.
  Pinned Ruff, staged checks, make check with 149 Python cases, the
  six offline Chromium checks and locked release workspace tests passed.
* **M4** has reference problems for [wavefront](docs/wavefront-reference.md),
  [diffraction](docs/diffraction-reference.md) and [tilt](docs/tilt-reference.md).
  The [local conic evaluator](docs/conics.md) supports sag and normals.
  The clearance check leaves 130 of 1,190 pairs unresolved at 256 splits. Never admit
  an unresolved pair. [W12](docs/conics.md#w12--locate-a-pure-conic-contact-on-a-segment)
  agreed with a separately derived radical calculation on 3,189 segments
  and 14,100 stress cases on Linux and macOS, including both binary64 bounds.
  This stops at contact with the vertex sheet. W01–W03 stay open.
  [W13](docs/conics.md#w13--find-the-first-contact-with-polynomial-sag)
  selected the first of three roots and matched an independent exact
  calculation on all 741 resolved cases on Linux and macOS. Of the seven
  unresolved intervals, three contain incident hits and two contain
  tangencies. Never treat them as lost rays.
  [W14](docs/conics.md#w14--test-the-aperture-at-the-contact) matched
  3,623 exact conic cases on Linux and macOS. [W15](docs/conics.md#w15--clip-the-first-polynomial-contact)
  matched all 245 boundary cases and the 741 resolved W13 segments,
  retaining the same seven unresolved intervals. A clipped first hit
  stops the ray even if a later hit falls within the clear radius.
  [W16](docs/conics.md#w16--follow-a-contact-through-refraction)
  follows the resolved controls to the detector. On Linux and Mac, all 61
  heights focused at 25 mm with 32.25 mm optical path. An independent
  105-digit calculation confirmed the axial and skew polynomial cases.
  Keep critical-angle uncertainty and unresolved hits distinct from
  physical losses. The product uses planes and spheres.
* [W17](docs/optics.md#w17--optical-length-to-the-detector)
  merged in [#292](https://github.com/david-hoffman/meridian-optics/pull/292)
  as `2505b5b` with the reviewed `3c21ecd` tree. Eight PR checks
  and six post-merge checks passed.
  Both platforms verified 12,878 optical paths and 128 missing arrivals.
  The maximum difference from v1 chords on both hosts was 1.527 × 10⁻¹⁶ m.
  Using the incident parameter fixed a 6.14 µm error for a nearly
  transverse ray. [Paired G01 runs](docs/benchmarks.md#w17--ordinary-trace-cost)
  retained exact output parity. The million-ray scalar singlet ran
  1.5–3.9% slower by median trace time. Recheck on dedicated hardware.
* [W18](docs/wavefront-reference.md#w18--signed-phase-on-a-traced-plane)
  merged in [#294](https://github.com/david-hoffman/meridian-optics/pull/294)
  as `6f38e00` with the reviewed `2082c59` tree. Eight PR checks
  and six post-merge checks passed. It reports signed phase for a plane wave at an explicit image-space
  plane. A 60-digit calculation checked 729 outputs to 5.671 × 10⁻¹²
  waves on Linux and Mac. Translating the axial coordinates exposed a rounded
  radius error. Using the relative gaps fixed it. Reject absolute paths
  spaced too coarsely to resolve 10⁻⁸ waves. Keep losses unphased.
* [W19](docs/wavefront-reference.md#w19--modes-over-the-launch-disk)
  merged in [#298](https://github.com/david-hoffman/meridian-optics/pull/298)
  as `2ce8d83` with the reviewed `40d3d65` tree. Eight PR checks
  and six post-merge checks passed.
  It projects W18 phase over a uniformly illuminated launch disk. Reversing
  the incident slope flips the fitted x tilt from +0.74922460 to
  −0.74922460 waves. The residual stays at 0.39747772 waves.
  Debug and release CSVs matched exactly on Linux. An independent 60-digit
  integration checked all 20 projections. The worst final discrepancy
  was 4.494 × 10⁻¹⁰ waves on both hosts. Refine both grid dimensions.
  A lost ray rejects the fit. The grid excludes the rim.
* [W20](docs/wavefront-reference.md#w20--phase-at-the-exit-pupil)
  merged in [#307](https://github.com/david-hoffman/meridian-optics/pull/307)
  as `b280c0a` with the reviewed `caa2b6c` tree. Eight PR checks
  and six post-merge checks passed. It continues each outgoing ray to the
  paraxial image of the stop. The axial 5 mm singlet ray gives
  −3.23763607 waves at the virtual pupil. On Linux and macOS, 1,458 samples
  agreed with a 70-digit direct calculation to 5.482 × 10⁻¹² waves.
  Debug and release CSVs matched byte for byte. The real pupil in
  index 1.2 gave +52.44017636 waves. Four deliberate errors failed
  their controls. Reject inadequate spacing in curved surface z,
  path terms and OPD. Continue W02 with pupil weighting. No diffraction prediction follows from these samples.
  I05 and the physical desktop gate stay open.
* [W21](docs/wavefront-reference.md#w21--is-the-focus-beyond-the-pupil)
  merged with U131 in [#313](https://github.com/david-hoffman/meridian-optics/pull/313).
  It requires the sphere center
  to be provably beyond the exit pupil. The old Linux build accepted
  40 out of 1,036 positions on or upstream of the exact pupil. The
  fixed debug and release builds rejected all 1,036 and passed all
  1,714 separated controls. They also rejected 941 unresolved
  downstream neighbors. The W20 results matched byte for byte.
  See [#309](https://github.com/david-hoffman/meridian-optics/issues/309).
  Ordering alone cannot bound the phase error near collimation.
* [W22](docs/wavefront-reference.md#w22--one-finite-object-point)
  and W23 merged in [#315](https://github.com/david-hoffman/meridian-optics/pull/315)
  as `1aacf0f` with the reviewed `d172653` tree. Eight PR checks
  and six checks on main passed.
  W22 traces from a common object point with changing direction. [#312](https://github.com/david-hoffman/meridian-optics/issues/312)
  compares 1,012 plane and pupil samples against a 70-digit calculation.
  The maximum discrepancy was 3.261 × 10⁻¹¹ waves on Debian and
  2.961 × 10⁻¹¹ waves on both hosted systems. Debug and
  release CSVs matched exactly. Correcting an omitted 3 mm stop offset
  in the independent skew construction gave +4,443.59579 waves at the
  virtual pupil. A curved stop test checks both signs. The W20 CSV
  stayed byte-identical.
* [W23](docs/sampled-diffraction.md) computes a
  monochromatic point spread and complex transfer from a supplied
  pupil. On Linux the W07 tilt moved the peak by (+1, −0.5) µm.
  Reversal conjugated the transfer at 250 cycles/mm. A separate
  correlation checked all 64 asymmetric bins. The 2,048² release
  case retained 90.5953% within 4 µm. See [#314](https://github.com/david-hoffman/meridian-optics/issues/314).
  The supplied-field solver also supports W24.
* [W24](docs/sampled-diffraction.md#w24--contrast-from-two-colors)
  and W25 merged in [#325](https://github.com/david-hoffman/meridian-optics/pull/325)
  as `8303e79` with the reviewed `80249d7` tree. All eight PR checks
  and all three main workflows passed. W24 sums detected energies at
  one physical pixel pitch. Opposite tilts in two colors cancelled transfer
  at 250 cycles/mm with weights 13 and 16. The continuum balance
  left 0.000083 residual at k = 32. Direct field and correlation sums
  checked all 64 bins of a separate asymmetric pair. Reject unresolved
  weighted pixel contributions. See [#322](https://github.com/david-hoffman/meridian-optics/issues/322).
* [W25](docs/singlet-contrast.md) carries annular
  flux to the traced virtual pupil of the axial singlet. On Debian 13
  independent overlap integrals gave +0.034560 at paraxial focus,
  +0.113623 at minimum RMS and −0.005983 at 48.75 mm, all at
  100 cycles/mm. The finest FFT agreed within 0.000060. The coarsest
  grid missed the reversal with no phase warning. See [#324](https://github.com/david-hoffman/meridian-optics/issues/324).
  The [first Linux packaging check](https://github.com/david-hoffman/meridian-optics/actions/runs/50730132791/job/156541890914)
  rejected two example test entries in the pinned core manifest.
  Run both example suites explicitly in `make check` alongside the
  benchmark. The manifest and packaging checks remain unchanged.
* [W26](docs/singlet-contrast.md#w26--can-one-wavelength-predict-the-sign)
  integrates a synthetic 500–730 nm band with the constant-index
  singlet at 48.75 mm. The continuous transfer at 100 cycles/mm
  changed from −0.003856 at the midpoint to +0.001656 across the band.
  Two independent integrals agreed. At 32 bins the spectral and pupil
  errors nearly cancelled. Missing phase scaling, flat energy and a
  shifted bin center each failed the checks. See [#327](https://github.com/david-hoffman/meridian-optics/issues/327).
* [W27](docs/field-illumination.md) merged in
  [#332](https://github.com/david-hoffman/meridian-optics/pull/332)
  as `eb4bfd0` with the reviewed `5ca5459` tree. All eight PR checks
  passed. It checks the area map of a tilted beam on the virtual exit plane.
  At slope +0.05 the chief crossed at −0.091 µm, the illuminated
  area center was +3.598 µm and the power center was +2.556 µm.
  Independent rim and launch-disk integrals and a complex-step
  derivative checked three fields. Removing or transposing the shear,
  shifting the launch disk, adding a cosine and using uniform exit
  irradiance all failed. See [#331](https://github.com/david-hoffman/meridian-optics/issues/331).
  W03 needs wavelength-specific traces for dispersive designs.
* [W28](docs/field-illumination.md#w28--a-thin-crescent-reverses-the-power-centroid)
  merged in [#339](https://github.com/david-hoffman/meridian-optics/pull/339)
  as `2ac6309` with the reviewed `f690c65` tree. All eight PR checks
  and the three main workflows passed. It checks flux before normalization.
  At +0.05 both naive 64-ring grids gave the wrong sign. Resolving
  the rim gave 78.414502103 µW and −3.927234 µm at 64 rings. The
  independent overlap and chord calculation gave 78.414502300 µW
  and −3.927303 µm. On Debian 13 the reversed field, clear disk,
  centered 64% throughput, blocked annulus and unexpected losses
  passed the release checks. See [#334](https://github.com/david-hoffman/meridian-optics/issues/334).
  The example assumes an unvignetted rear surface and supplies no PSF.
* [W29](docs/field-illumination.md#w29--two-clear-rays-reach-one-pupil-point)
  merged with U109 in [#341](https://github.com/david-hoffman/meridian-optics/pull/341).
  It locates a radial fold at 4.698427722 mm.
  Two clear rays reach x = 2 mm. The independent 75-digit calculation
  and Debian 13 CPU traces agree on opposite determinant signs.
  At 32, 128 and 512 rings the W25 profile accepts the regular disk
  and rejects the folded disk before image normalization. See
  [#338](https://github.com/david-hoffman/meridian-optics/issues/338).
  The one-fold proof applies only to the example prescription.
* [W30](docs/dispersive-pupil.md) and W31 merged in
  [#344](https://github.com/david-hoffman/meridian-optics/pull/344)
  as `9196321` with the reviewed `7fcbce4` tree. All eight PR checks
  passed. W30 checks pupil geometry, signed OPD, phase and launch power for the
  six on-axis cases. The release tests and the 60-digit Python
  comparison passed on Debian 13. The largest mean error at 64 rings
  was 1.053 × 10⁻⁵ waves. An independent angle trace confirmed the
  rim results. Reusing the d-line ray paths reversed the F phase
  sign for both lenses. See [#340](https://github.com/david-hoffman/meridian-optics/issues/340).
  This reference carries 25π µW in launch annuli for each line.
  W31 separately checks sampled exit power and image normalization.
* [W31](docs/dispersive-pupil.md#w31--contrast-at-the-saved-detector)
  predicts signed contrast of +0.126268 for the
  crown and +0.302439 for the achromat at 100 cycles/mm on axis.
  Freezing the glass at the d line gives the wrong sign for crown C.
  Two independent integrals agreed to 12 decimal places. The Debian
  13 release example passed both designs at five sampling densities.
  The W25 and W26 CSVs matched the prior implementation byte for byte.
  See [#342](https://github.com/david-hoffman/meridian-optics/issues/342).
  This model assumes lossless scalar diffraction at the saved detector.
  Keep general off-axis predictions and the product workflow open.
* [W32](docs/dispersive-pupil.md#w32--which-colors-still-carry-contrast)
  in [#371](https://github.com/david-hoffman/meridian-optics/pull/371)
  on `development/dispersive-cutoff` addresses
  [#365](https://github.com/david-hoffman/meridian-optics/issues/365).
  The new bins reuse each W31 transform. At 187.5 cycles/mm, only F
  contributes to the 1:2:1 mix. Signed transfer is −0.000524470 for
  the crown and +0.007973860 for the achromat. The coarsest crown
  F grid gives the wrong sign here and at 162.5. All lines vanish
  at 212.5. Independent disk and chord integrations agreed to 12
  decimal places. A separate evaluation of the 160 sampled rows
  found all 70 out-of-support magnitudes below 1.82 × 10⁻¹⁶. The
  weighted mixture agreed within 1.12 × 10⁻¹⁶. The original 40-row
  `--contrast` output matched byte for byte. On Debian 13 the four
  release example tests, repository checks (147 Python tests), six
  offline browser cases, locked release tests, precommit, Ruff and
  independent review passed. These two cases leave W02 and W03 open.
* [W33](docs/dispersive-pupil.md#w33--axial-contrast-after-common-focus)
  measures a real tradeoff on the saved four-field achromat. I35
  reduces the weighted geometric RMS from 27.672 to 22.545 µm,
  but signed axial transfer at 100 cycles/mm changes from +0.302439
  to −0.013148. Keeping the old phase predicts +0.305056.
  The first new test assumed a shift above one wave in every color.
  Independent 60-digit traces show a roughly 568 nm rim change, more
  than one wave only for F. Check the signed OPD and unwrapped waves
  of all three colors. Independent radial gradients and direct pupil
  correlation verified all 40 half-cell samples, with worst signed
  transfer difference below 3.89 × 10⁻⁸. The W31 and W32 CSVs match
  their previous versions byte for byte. On Debian 13, Ruff, the five
  example tests, make check (152 Python tests), all six browser cases
  and the locked workspace release suite passed. See [#381](https://github.com/david-hoffman/meridian-optics/issues/381).
  Keep off-axis diffraction and the general product gates open.
* **M5** covers the [centered design study](docs/design-tools.md).
  M6 source acceptance is recorded above. Keep Lab research parked. Signing and publication
  require separate authorization.
* **GPU** experiments run separately. The product uses the CPU. The [prototype](prototypes/gpu/README.md)
  matched the guarded sweep over 2,236,928 rays with 12 CPU retries on
  software Vulkan and hosted Metal. One launch differed in the native
  trigonometric inputs. Fixed inputs reproduced all 36 terminal
  coordinates bit for bit. A fresh Debian 13 SwiftShader release sweep
  with W24 matched all statuses. Six deferred rays passed and six
  clipped at S10. The maximum singlet displacement was 0.004777 µm
  rounded upward. The [hosted replay](https://github.com/david-hoffman/meridian-optics/issues/6#issuecomment-7902057465)
  matched both archived G07 logs byte for byte. [G02](https://github.com/david-hoffman/meridian-optics/issues/6)
  needs independently confirmed physical devices. Record driver and
  host, parity, failures, memory, first use and 30 warm trials on each.
  [G03](docs/compute.md) requires at least a 2× end-to-end p95 speedup
  against the fastest qualified CPU path and all accuracy and robustness
  checks. Leave routing off until the evidence supports it.

## Architecture and verification

[meridian-core](docs/architecture.md) owns SI geometry and the scalar
f64 reference. The product tracer accepts planes and spheres.
[meridian-project](docs/prescriptions.md) owns validation, immutable
revisions and file workflows. Version 1.0 uses constant indices
and an on-axis collimated beam. Version 1.1 adds the [spectral
comparison](docs/imaging.md). The more general finite-object solver
remains a library API. Exports write the summary last and can leave
an incomplete directory after interruption.

## Resume from a fresh checkout

1. Check the owner instruction at the top. Leave development paused
   unless the owner has explicitly authorized a restart. After authorization,
   read [AGENTS.md](AGENTS.md), this file, README, ROADMAP and TRACKER.
   Inspect `git status -sb`, `git branch -avv`, remote PRs, issues and
   current CI runs. Preserve any in-flight edits and use the latest verified
   branch. Never overwrite remote work or assume an earlier run covered a new commit.
2. Fetch the locked dependencies with `cargo fetch --locked`. Run
   `make check` and `cargo test --workspace --release --locked`. Run the
   [saved design walkthrough](docs/prescriptions.md) in fresh directories.
3. From `prototypes/workbench`, use `cargo fetch --locked`, then
   `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`,
   `cargo test --locked` and `cargo build --locked`. Run the platform
   smoke script and inspect the images. See its README for dependencies.
4. Resume the earliest active or ready item, split independent tests from
   implementation and seek independent review for physics. Record test
   evidence, update this file and TRACKER, then run `make preview` and both
   verification commands. Commit and push coherent increments. Merge only
   after independent review and successful required CI. Signing and
   publication need separate authorization.
