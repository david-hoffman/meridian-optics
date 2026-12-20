> **Historical record through f8001ad.** Use the [current handoff](DEVELOPMENT_STATE.md) for open work and the [tracker](TRACKER.md) for task status.

# Development state · 20 December 2026

## Current checkpoint

M1 passed both target CI platforms. M2 is evaluating a [native singlet workbench](prototypes/workbench/README.md). M3 has a verified file-based comparison and a [paired native spectral study](docs/imaging-study.md). G02 needs physical devices. The [tracker](TRACKER.md) owns task state, and
[the roadmap](ROADMAP.md) defines exit tests. The target remains an
offline MIT 1.0 release candidate through M6, with a separately measured
GPU decision. The Lab rows remain parked.

## Start here

* U69 (#143) in [PR #151](https://github.com/david-hoffman/meridian-optics/pull/151)
  on `development/prepared-notices` verified [both private
  installations](docs/debian-pilot.md#u69--install-the-private-linux-builds-with-matching-notices)
  with separate notices for each executable. Keep U17 open.
  Independent review and six checks passed on `14bc324`. The
  reviewed tree matches main at `ec316aa`.
* **Recheck designs that depend on a ray exactly at a rim.**
  D12 (#160) in [PR #162](https://github.com/david-hoffman/meridian-optics/pull/162)
  on `development/radius-midpoint` corrected the [CPU
  radius](docs/radius.md). At (0.01875, 0.025000000000000005) m the
  old calculation returned 0.03125 m. The correct value is one
  binary64 step higher. An axial ray formerly admitted through a
  plane at this aperture must be clipped. Preserve the exact
  interval checks in any new surface code. Independent review and
  all eight checks passed at `90332e8`. The reviewed tree matches
  main at `b8c25a7`.
* **Check earlier saved values.** U71 (#148) in [PR #161](https://github.com/david-hoffman/meridian-optics/pull/161)
  on `development/history-order`
  fixes [Undo before Save](docs/long-prescription.md#u71-and-u73--undo-before-saving).
  On `31a7a90`, a rapid Save could retain 6 mm after Undo restored
  the 5 mm front gap. U73 (#150) fixes [paste after an accessibility
  action](docs/long-prescription.md#select-a-cell-through-accessibility)
  that could set the front gap instead of the rear. U74 (#154)
  covers [Undo after removing a selected row](docs/long-prescription.md#u74--undo-when-a-row-disappears).
  Independent review and all six checks passed at `d412053`.
  The reviewed tree matches main at `a76d3f0`.
* U76 (#158) in [PR #167](https://github.com/david-hoffman/meridian-optics/pull/167)
  on `development/trace-labels` returns focus to the
  [cell after row commands](docs/long-prescription.md#u76--edit-after-a-row-command).
  U75 and U76 passed independent review and all six checks at
  `4c524e8`. The reviewed tree matches main at `bf99818`.
* U78 (#163) in [PR #170](https://github.com/david-hoffman/meridian-optics/pull/170)
  on `development/return-and-pin` restores the
  [originating cell](docs/long-prescription.md#u78--resume-editing-after-save)
  on keyboard Save and cancellation without taking focus from a new control.
* U72 (#149) in [PR #157](https://github.com/david-hoffman/meridian-optics/pull/157)
  on `development/stale-plot-input` keeps
  [previous traces](docs/linked-views.md#u72--inspect-a-previous-trace-safely)
  available for inspection while disconnecting links to a changed
  grid. Retry before using the old plot values for a new lens.
  All six checks passed on `c9c3276` after independent review.
  The tree matches main at `c9f2452`.
  U75 (#155) in #167 on `development/trace-labels` identifies the
  [displayed and pinned results](docs/linked-views.md#u75--compare-the-shown-and-edited-revisions)
  in compact and wide windows. U79 (#164) in #170 keeps
  the [pinned radius](docs/linked-views.md#u79--read-the-two-rms-radii)
  visible after a dense retrace without changing ray selection.
  Independent review and all six checks passed for U78 and U79
  on `ccaaf78`. The reviewed tree matches main at `92afb55`.
* U100 (#225) in [PR #226](https://github.com/david-hoffman/meridian-optics/pull/226)
  on `development/desktop-check` supplies the
  [offline row 200 walkthrough](Desktop-check.html) for U01 and U05.
  The download and two comparisons need only a browser. The edit
  needs the native workbench. On Debian 13 at 1× and 2×, the
  browser download opened with 128 rays and 2.463 µm RMS. The
  zero gap failed on row 200. Escape, the corrected gap, Undo,
  Redo, Save As and both reopens gave the expected 2.463 or
  3.769 µm. The 42,266-byte saved copies matched the CLI.
  Offline Chromium at 1366 and 390 px rejected swapped files,
  a one-byte change and an obsolete read after reselection.
  Keep the F04 summary free of example IDs so that full-text
  search for U100 returns this task alone. Both Linux controls
  passed the eleven-frame sequence and the saved file check.
  The [Apple Silicon run](https://github.com/david-hoffman/meridian-optics/actions/runs/50640350014/job/156258913742)
  at `af0d8ef` checked the original and copies in both native
  probes. Both completed eleven frames. Keep physical input,
  speech, Safari and clean desktop installation open.
* F04 (#223) in [PR #224](https://github.com/david-hoffman/meridian-optics/pull/224)
  on `development/tracker-ids` preserves all earlier
  task IDs and extends each series from 99 to 999. The previous
  parser rejected U100 even when U99 was complete. Offline tests
  with temporary U100 and U101 rows verified search, Ready and
  prerequisite labels at 390 and 1366 px. All 160 existing rows,
  nine stages and 129 CPU samples were unchanged. Rebuild with
  `make preview` after updating the tracker.
  Independent review and all four checks passed at `6f68794`.
  The reviewed tree matches main at `c519df2`.
* W11 (#221) in [PR #222](https://github.com/david-hoffman/meridian-optics/pull/222)
  on `development/asphere-clearance` checks
  [whole-aperture separation](docs/conics.md#w11--clearance-over-the-full-aperture).
  Repeat the three split budgets on Linux and macOS. Only a
  strictly positive bound clears an interval. Keep W01 open for
  ray intersections, refraction and integration.
  All eight checks passed at `f1876ed`. Both platforms reproduced
  [the three budgets](https://github.com/david-hoffman/meridian-optics/issues/221#issuecomment-7888599933)
  for 1,190 exact minima. At 256 splits 130 pairs remained
  unresolved. No crossing or touch was admitted.
  The [integrated Linux and macOS runs](https://github.com/david-hoffman/meridian-optics/actions/runs/50645731779)
  repeated all 1,190 pairs and the 251,745 radius checks.
  Independent review and all eight checks passed at `dd39303`.
  The reviewed tree matches main at `288a606`.
* G07 (#219) in [PR #220](https://github.com/david-hoffman/meridian-optics/pull/220)
  on `development/retry-inputs` compares
  [fixed and host-generated rays](prototypes/gpu/README.md#g07-fixed-launch-comparison).
  At `e1d9de1` the [two CPU logs](prototypes/gpu/README.md#what-changed-at-launch-1036441)
  differed only at launch 1036441. With the same inputs every
  terminal bit matched. Repeat the comparison on the new head
  independently of the live sweep. Keep G02 open.
  Both prior logs matched the [second hosted run](https://github.com/david-hoffman/meridian-optics/actions/runs/50637464738)
  at `f1876ed` byte for byte. The repeated Mesa and SwiftShader
  Vulkan sweeps each checked 2,236,928 rays and deferred twelve.
  The CPU transmitted six and clipped six. All four no-adapter
  controls used CPU f64. No physical device was qualified.
  Both [integrated logs](https://github.com/david-hoffman/meridian-optics/actions/runs/50645254357)
  at `fd7f830` repeated the 46 archived rows from each host.
  Independent review and all six checks passed at `fd7f830`.
  The reviewed tree matches main at `b89db81`.
* U99 (#217) in [PR #218](https://github.com/david-hoffman/meridian-optics/pull/218)
  on `development/installed-singlet` checks
  [construction in an installed application](docs/installed-singlet.md).
  Use `--build-singlet` for the keyboard-only editor trial after
  upgrade. Keep the original U60 focus workflow available for
  older versions. U05 still needs clean Linux and Mac desktops.
  Repeated on the network-disabled Debian 13 runtime without
  a toolchain. Pin and Best RMS showed 39.263 and 13.108 µm
  with 2,048 hits. Undo and reopen restored the original gap.
  The constructed lens survived rollback and removal with SHA-256
  `139cbd2d01cbdc52fae52eba8ed7be33313df5f7d8c6a8783c7e53b724e872bb`.
  All 35 packaging checks passed on Python 3.12 and 3.13.
  Independent review and all six checks passed at `6875746`.
  The reviewed tree matches main at `9f7dc73`.
* U98 (#215) in [PR #216](https://github.com/david-hoffman/meridian-optics/pull/216)
  on `development/appkit-composition` checks
  [marked text and a Unicode filename](prototypes/workbench/macos/README.md#u98--compose-a-path-on-the-mac).
  Require both Apple Silicon runs to show the five phases in
  order. Real input sources and candidate placement remain open.
  Both [initial Apple Silicon runs](https://github.com/david-hoffman/meridian-optics/issues/215#issuecomment-7887787221)
  at `5224342` verified marked text, cancellation, a new
  composition, commit and reopen. The two Linux controls
  matched that sequence and verified all eleven frames.
  The [integrated Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/50642783580/job/156266506280)
  reproduced both five-step sequences and reopened the edited lens.
  Independent review and all six checks passed at `5d4223a`.
  The reviewed tree matches main at `5c2cf26`.
* U97 (#213) in [PR #214](https://github.com/david-hoffman/meridian-optics/pull/214)
  on `development/scale-hover` clears a
  [stale tooltip](docs/path-entry.md#u97--hover-after-a-display-change)
  after a scale change. Preserve U89 composition and test held
  buttons and new input. Physical checks remain open in U01.
  A further Debian 13 regression check paired the optimized fix
  with the U90 editor. Both recovered the rejected paste and
  saved identical copies. All eight X11 window captures with
  1,048,576 rays matched U88 pixel for pixel, including
  selection of ray 4110, the compact counts and Unpin.
  Independent review and all six checks passed at `15d6db8`.
  The reviewed tree matches main at `a64b6b5`.
* W10 (#211) in [PR #212](https://github.com/david-hoffman/meridian-optics/pull/212)
  on `development/stationary-sag` tests [stationary
  sag](docs/conics.md#w10--stationary-sag) after rounding the
  fourth- and sixth-order coefficients. Preserve the separate
  W08 and W09 totals. Verify both CPU platforms before merging.
  Both [initial runs](https://github.com/david-hoffman/meridian-optics/issues/211#issuecomment-7887349393)
  at `171920e` preserved the signs and zeros in 4,320 cases.
  The largest differences were one ulp in sag and two ulps
  in each transverse normal component. The axial component
  matched exactly. Keep W01 open for tracing and root selection.
  Independent review and all four checks passed at `c54cb27`.
  The reviewed tree matches main at `d6735ed`.
* U96 (#209) in [PR #210](https://github.com/david-hoffman/meridian-optics/pull/210)
  on `development/recovery-compatibility` checks [recovery
  in both directions](docs/recovery.md#u96--recover-in-another-linux-build)
  between two Linux builds. Preserve both ordinary interruption tests.
  Repeated each direction on Debian 13 with the U84 and U86
  integration builds. All four restored copies had SHA-256
  `3e717c5c628ecff5b44ed62ea4e09bc9b34af62a466da97b7e684844e8854a9c`.
  The v1 journal and 1.0 project schema stayed the same.
  Independent review and all six checks passed at `34b708c`.
  The reviewed tree matches main at `65d74cd`.
* U95 (#207) in [PR #208](https://github.com/david-hoffman/meridian-optics/pull/208)
  on `development/apple-replacement` rehearses
  [local replacement and rollback](docs/macos-local-install.md#u95--replace-and-restore-a-local-mac-build)
  in the same process as both existing Mac pilots. Inspect the
  stock, private and restored launch results on Apple Silicon.
  Keep U05, U17 and the cross-version release checks open.
  On `0ab0ac2` the [Apple Silicon run](https://github.com/david-hoffman/meridian-optics/actions/runs/50626369817/job/156215102353)
  verified all three launches and normal quits at one path.
  Both payloads and the two nearby project files stayed intact.
  The Linux control repeated eleven frames, three study exports
  and five recomputed RMS values. Both builds are version 0.1.0.
  The [integrated Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/50638778114/job/156253944665)
  repeated the three launches and verified both payloads at every step.
  Independent review and all six checks passed at `4154f8d`.
  The reviewed tree matches main at `519c08e`.
* U94 (#205) in [PR #206](https://github.com/david-hoffman/meridian-optics/pull/206)
  on `development/orca-charts` checks [Orca flat
  review](docs/screen-reader.md#u94--hear-both-f-line-charts-with-orca)
  for both F-line plots. Keep the editor trials separate. Check
  spoken units with a listener and test VoiceOver under U23.
  On the repeated Debian 13 trial, Orca read 37.431 and
  782.604 µm. The two chart messages completed with 920 and
  926 active 20 ms blocks. Undo interrupted the first detector
  announcement after 55 blocks. The next completed with 291.
  Both chart messages, four focus and eight keyboard messages
  matched the recorded checks. All three routes rejected
  reordered dispatcher timestamps. Keep recordings local.
  Independent review and all six checks passed at `5a75ee3`.
  The reviewed tree matches main at `53071e2`.
* U93 (#203) in [PR #204](https://github.com/david-hoffman/meridian-optics/pull/204)
  on `development/appkit-history` checks
  [Command-Z and Shift-Command-Z](prototypes/workbench/macos/README.md#u93--appkit-history-shortcuts)
  from the Mac content view on row 200. Check both Apple Silicon
  builds for the ordered press and release reports, followed by the
  matching gap, RMS and saved copy. Keep U01 open.
  The Linux control at `99fb91b` repeated both pairs, all eleven
  frames, three exports and five plotted RMS values. The original
  [Apple Silicon job](https://github.com/david-hoffman/meridian-optics/actions/runs/50623036246/job/156204754671)
  covered both AppKit pilots. The [integrated Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/50636367323/job/156246414953)
  repeated both pairs at revisions 3 and 4 on both builds.
  Independent review and all six checks passed at `d964207`.
  The reviewed tree matches main at `b8aa713`.
* U92 (#201) in [PR #202](https://github.com/david-hoffman/meridian-optics/pull/202)
  on `development/gtk-portal` verifies [native Open
  and Save As](docs/path-entry.md#u92--native-gtk-dialogs) on
  Debian 13 with the full workbench. Use the opt-in GTK command
  separately from the typed path test. Keep U16 open for AppKit.
  Repeated both GTK sequences with the unchanged reviewed script,
  the optimized binary and the private U91 binary. Each restored
  both gaps after two cancellations. The separate typed route
  rejected an invalid path and saved the corrected Unicode name.
  Independent review and all six checks passed at `399ae7a`.
  The reviewed tree matches main at `0adced1`.
* U91 (#199) in [PR #200](https://github.com/david-hoffman/meridian-optics/pull/200)
  on `development/xfce-menu` verifies [keyboard launch
  through Science](docs/debian-pilot.md#u91--launch-from-the-xfce-applications-menu)
  for the two private U69 releases. Repeat the menu and GIO trials
  separately. Keep clean desktop qualification (U05), file pickers
  (U16) and redistribution (U17) open.
  The repeat used `647ef9b` and the rebuilt `945dade` application.
  The new executable reproduced the retained binary byte for byte.
  All nine saves from Xfce, the GIO prefix and the offline container
  matched. The 32 packaging controls passed under Python 3.12 and 3.13.
  The [installed editor trial](https://github.com/david-hoffman/meridian-optics/issues/217#issuecomment-7887922214)
  in [PR #218](https://github.com/david-hoffman/meridian-optics/pull/218)
  extends the check to a newly constructed and reopened singlet.
  The [keyboard replay](https://github.com/david-hoffman/meridian-optics/issues/217#issuecomment-7888068745)
  at `0ff69fc` also passed in offline Debian 13 through rollback
  and removal. Observe Tab and Shift+Tab by role and name.
  Independent review and all six checks passed at `8c509ff`.
  The reviewed tree matches main at `f560eb1`.
* U90 (#197) in [PR #198](https://github.com/david-hoffman/meridian-optics/pull/198)
  on `development/compact-recovery` exercises
  [an interrupted edit behind Plots](docs/recovery.md#u90--inspect-plots-with-an-unfinished-edit).
  The extra Linux trial runs with AT-SPI after the wide trial.
  It leaves the editor, recovery format and optical calculations
  unchanged. Keep physical input and speech qualification open.
  The repeat at `a7c48c2` confirmed the previous-plot label
  with 13.108 µm RMS and restored the full paste after interruption.
  Both release executables had the same SHA-256.
  Independent review and all six checks passed at `b4c5d03`.
  The reviewed tree matches main at `0f69240`.
* G06 (#195) in [PR #196](https://github.com/david-hoffman/meridian-optics/pull/196)
  on `development/gpu-retry-evidence` checks [individual
  guarded launches](prototypes/gpu/README.md#g06-replay-of-guarded-launches).
  Recheck the archived Vulkan data independently, then inspect the
  fresh G06 output from each host. Do not infer retry IDs from G05
  aggregate counts or use the replay for performance comparisons.
  At `4712249` both [hosted runs](https://github.com/david-hoffman/meridian-optics/issues/195#issuecomment-7887690991)
  deferred the same 12 IDs. Launch 1036441 differed by four
  binary64 steps in x and one in y between the CPU replays.
  Independent review confirmed the same rounded radial height,
  20.039876 nm outside the aperture. Both clipped. The logs do
  not establish identical launch bits or explain the difference.
  Both [Vulkan](https://github.com/david-hoffman/meridian-optics/actions/runs/50632479449/job/156234227370)
  and [Metal](https://github.com/david-hoffman/meridian-optics/actions/runs/50632479449/job/156234227718)
  repeated their individual CPU records exactly on `151b1f9`.
  In the [G07 replay](https://github.com/david-hoffman/meridian-optics/issues/219#issuecomment-7888266779)
  at `e1d9de1` one native launch x differed by two binary64
  steps. Sending identical launch bits to both hosts made all
  36 hit coordinates match. Repeat both logs when integrating
  [PR #220](https://github.com/david-hoffman/meridian-optics/pull/220).
  The Metal sweep checked 2,236,928 rays on Apple Paravirtual.
  Physical qualification and routing remain open.
  Independent review and all six checks passed at `151b1f9`.
  The reviewed tree matches main at `8d990e7`.
* U89 (#193) in [PR #194](https://github.com/david-hoffman/meridian-optics/pull/194)
  on `development/wayland-display-change` exercises
  [live density changes](docs/path-entry.md#u89--change-displays-while-composing)
  during Pinyin composition on two virtual Wayland outputs.
  A front-radius tooltip could obscure the rear cell after Save.
  The saved model stayed correct. See [the separate U97 checks](https://github.com/david-hoffman/meridian-optics/issues/213#issuecomment-7887568373)
  and [PR #214](https://github.com/david-hoffman/meridian-optics/pull/214).
  Keep the physical U01 and U23 checks open.
  Independent review and all six checks passed at `db3b3b7`.
  The reviewed tree matches main at `d84cd7f`.
* W09 (#191) in [PR #192](https://github.com/david-hoffman/meridian-optics/pull/192)
  on `development/conic-cancellation` retains a second
  [square root correction](docs/conics.md#w09--opposing-sag-terms)
  for nearly opposite conic and polynomial contributions.
  Independent review and all eight checks passed at `c48efd8`.
  The reviewed tree matches main at `128112c`.
* U88 (#189) in [PR #190](https://github.com/david-hoffman/meridian-optics/pull/190)
  on `development/spot-rms-viewport` keeps the displayed
  [RMS circle](docs/linked-views.md#u88--rms-circles-at-a-locked-scale)
  off the scale and labels. The Linux million-ray check compared
  eight captures including the [selected ray](docs/screenshots/paired-outside.png).
  Independent review and all six checks passed at `3ff4744`.
  The reviewed tree matches main at `e84666d`.
* U87 (#187) in [PR #188](https://github.com/david-hoffman/meridian-optics/pull/188)
  on `development/private-apple-launch` stages the
  [private release](docs/dispatch-updates.md#u87--private-release-launch)
  with the U83 notices. The [integrated Apple Silicon run](https://github.com/david-hoffman/meridian-optics/actions/runs/50628052779/job/156220351773)
  matched the exact release digest after normal quit and verified
  all eleven separate debug frames for both builds. Linux reproduced
  the private notice digest from the locked graph and rejected the
  stock executable substitution. Keep U17 and U05 open.
  Independent review and all six checks passed at `153f899`.
  The reviewed tree matches main at `f79c23e`.
* U86 (#184) in [PR #186](https://github.com/david-hoffman/meridian-optics/pull/186)
  on `development/separate-clip-counts` shows [offscreen
  counts](docs/linked-views.md#u86--which-hits-are-outside-the-view)
  for the displayed and pinned traces separately. The release
  X11 test with `--dense-pair-only` and AT-SPI matched all counts.
  Independent review and all six checks passed at `be9bad6`.
  The reviewed tree matches main at `b08986a`.
* U85 (#183) in [PR #185](https://github.com/david-hoffman/meridian-optics/pull/185)
  on `development/paired-spot-projection` prepares two
  [clipped layers](docs/dense-plots.md#u85--preparing-two-clipped-layers)
  concurrently when both need the large scan. The two counts now
  have separate labels under U86.
  Independent review and all six checks passed at `f995b24`.
  The reviewed tree matches main at `b1ae729`.
* U84 (#181) in [PR #182](https://github.com/david-hoffman/meridian-optics/pull/182)
  on `development/accessible-study-results` exposes
  [study results](docs/screen-reader.md#u84--imaging-study-chart-names)
  through chart names. Run the X11 study checks with AT-SPI enabled.
  Keep U23 open for listening tests and VoiceOver.
  Independent review and all six checks passed at `19b006e`.
  The reviewed tree matches main at `8ef1ade`.
* U83 (#179) in [PR #180](https://github.com/david-hoffman/meridian-optics/pull/180)
  on `development/private-apple-notices` checks
  [private notices](docs/workbench-licenses.md#u83--private-apple-silicon-notices)
  against the U77 build. The hosted notice body and executable
  binding matched the [offline replay](https://github.com/david-hoffman/meridian-optics/issues/179#issuecomment-7886592957).
  Retain all three U17 distribution holds.
  Independent review and all six checks passed at `e4c03b4`.
  The reviewed tree matches main at `fccde2d`.
* U82 (#176) in [PR #178](https://github.com/david-hoffman/meridian-optics/pull/178)
  on `development/study-window-checks` extends the
  [native window test](prototypes/workbench/macos/README.md#u82--verify-three-study-exports)
  to the edited lens and single-glass trial. Both hosted Mac
  builds verified eleven frames. The private Foundation branch still needs
  redistribution review. No pilot is a release.
  Independent review and all six checks passed at `98a2ae3`.
  The reviewed tree matches main at `4acb2de`.
* U81 (#174) in [PR #177](https://github.com/david-hoffman/meridian-optics/pull/177)
  on `development/study-this-lens` adds
  [Study this lens](docs/imaging-study.md#study-this-lens) to the
  File menu. Check the source under the study toolbar. A committed
  edit can be studied and exported without saving the source.
  U81 passed independent review and all six checks on `6c9731c`.
  The reviewed tree matches main at `8914b61`.
* U80 (#172) in [PR #175](https://github.com/david-hoffman/meridian-optics/pull/175)
  on `development/checked-study-copy` adds an explicit
  [study copy](docs/project-versions.md#u80--create-a-checked-study-copy)
  for a one-wavelength project with a first-surface stop. The
  v1.0 source remains editable. Open the new v1.1 file in the
  imaging study. Keep the cross-version save guards. U03 and R02
  remain open for the full project workflow and compatibility policy.
  U80 passed independent review and all six checks on `38bdefd`.
  The reviewed tree matches main at `200af17`.
* I17 (#165) in [PR #171](https://github.com/david-hoffman/meridian-optics/pull/171)
  on `development/glass-trial` checks a
  [single glass substitution](docs/glass.md#i17--try-a-different-glass-at-one-surface)
  at the original detector. I18 (#166) in [PR #173](https://github.com/david-hoffman/meridian-optics/pull/173)
  on `development/native-glass`
  adds the [native glass selector](docs/imaging-study.md#try-another-glass).
  Test the saved pair by reopening study.json and checking the glass
  in each role. A standalone trial retains its source project title.
  I18 passed independent review and all six checks on `ae2869f`.
  The reviewed tree matches main at `c4f1832`.
  Independent numerical review and all six checks passed on
  `84a36e2` for I17. The reviewed tree matches main at `f93b16e`.
  The [fixed-detector replay](https://github.com/david-hoffman/meridian-optics/issues/165#issuecomment-7885722382)
  verified 144 distances against a separate Decimal calculation
  and recomputed all field and line centroids and RMS radii from
  24,576 exported area hits. Keep the detector fixed for this
  comparison. The large differences include defocus.
* W08 (#156) in [PR #168](https://github.com/david-hoffman/meridian-optics/pull/168)
  on `development/conic-profile` verifies [local
  sag and normals](docs/conics.md#w08--local-cpu-profile) without
  adding surface types. Use the same rounded height for each domain
  decision. Keep W01 intersections and W02 integration gated on I05.
  The [independent rim check](https://github.com/david-hoffman/meridian-optics/issues/156#issuecomment-7885215846)
  distinguishes 2,688 finite rims from their immediate neighbors
  on each side. For opposing fourth-order terms, see the separate precision
  correction in #192 (W09). The two-ulp maximum in the original
  W08 sweep applies only to those samples. Independent numerical
  review and all eight checks passed at `beb4d90`. The reviewed tree
  matches main at `7a876c9`.
* U65 (#137) in [PR #144](https://github.com/david-hoffman/meridian-optics/pull/144)
  on `development/linux-client-inputs` verifies the [second KDE
  omission](docs/kde-blur.md#u65--check-the-remaining-decoration-client).
  The stock workbench graph is unchanged. Keep U17 open.
  All six checks passed at `05f809e` after independent review.
  The reviewed tree matches main at `108a85c`.
* The last merged change at this checkpoint is [PR #224](https://github.com/david-hoffman/meridian-optics/pull/224),
  `c519df2`. The [new project tutorial](docs/build-singlet.md) covers construction,
  refocus and reopening. Use the [tracker](TRACKER.md) and check the latest PR
  status before continuing. Earlier checkpoints below record the development
  sequence and their original test conditions.
* U49 (#91) verified a separate [private Linux build](docs/kde-blur.md#u49--reproduce-the-private-linux-build)
  without the unused KDE blur client. The original dependency graph
  and all three distribution holds remain.
* I12 (#88) merged with all six checks passing. Use its exact
  [sampling comparison](docs/imaging.md#matching-two-projects)
  before linking two results.
* U50 (#97) merged after six successful checks. The [typed path
  editor](docs/path-entry.md) owns its composition and undo history.
  Confirm the full path in the input before sending Enter in X11 tests.
* I11 (#87) merged after six checks passed on `aa36e42`. The [paired
  plots](docs/imaging-study.md) share field, line and scale. See the
  [reference](docs/achromat.md) for energy radii and signed shifts.
* I13 (#93) merged after six checks on `14f4bbf`. Use the
  [portable study record](docs/study-export.md) to retain the
  complete inputs for each role.
* I14 (#94) merged after independent review and six checks on
  `671c130`. The [native export](docs/imaging-study.md#export-a-comparison)
  writes both roles to a new directory. The tree matches main at
  `807cda5`. I15 (#98) on `development/reopen-study` restores the
  [saved selection](docs/imaging-study.md#reopen-a-study) and retraces
  both designs. PR #107 merged after independent review and six checks
  on `c423244`. The tree matches `639fe9d`. The integration run on
  Linux passed 126 workbench tests, 60 X11 captures and eight control
  frames. The editable lens and its original save path stayed intact.
* I16 (#99) on `development/trace-evidence` archives [the ray
  comparison](docs/trace-evidence.md). Inspect the signed differences
  and missing observations by sample and surface. Keep I05 open.
  PR #109 merged after review and six successful checks on
  `35ae892`. Its tree matches main at `66afe85`.
* U51 (#104) in [PR #110](https://github.com/david-hoffman/meridian-optics/pull/110)
  on `development/apple-inputs` verified the [selected generated
  files](docs/apple-bindings.md#verify-the-native-compiler-inputs)
  in the native Apple Silicon build. All six checks passed on
  `bbfed73`. The reviewed tree matches main at `d703708`.
  Keep Intel, linker and redistribution checks separate.
* G05 (#108) in [PR #112](https://github.com/david-hoffman/meridian-optics/pull/112)
  on `development/metal-sweep` checks [all eight cases](prototypes/gpu/README.md#hosted-metal-parity)
  on Metal. The original [Apple Paravirtual run](https://github.com/david-hoffman/meridian-optics/actions/runs/49758968948/job/153314297787)
  covered 2,236,928 rays and retried 12 on CPU. [PR #140](https://github.com/david-hoffman/meridian-optics/pull/140)
  on `development/metal-evidence` preserves the
  [transcript and table](prototypes/gpu/README.md#g05-hosted-metal-results).
  The [integrated Metal job](https://github.com/david-hoffman/meridian-optics/actions/runs/50598778043/job/156128741133)
  matched every archived row apart from timing. PR #112 merged after
  independent review and all six jobs passed on `ef49f3e`. The tree
  matches main at `5bca563`. The transcript in #140 passed review
  and all six jobs at `b434ba7`. That tree matches main at `f2378d2`.
  Automatic routing remains disabled.
* U52 (#111) in [PR #115](https://github.com/david-hoffman/meridian-optics/pull/115)
  on `development/dialog-contrast` fixes [dialog error and
  selection colors](docs/path-entry.md#u52-error-and-selection-contrast).
  After independent review all six jobs passed on `61efac6`.
  The tree matches main at `f108b73`.
* U53 (#113) in [PR #116](https://github.com/david-hoffman/meridian-optics/pull/116)
  on `development/mac-long-lens` extends the [window check](docs/long-prescription.md#u53-integrated-window-check)
  to the last gap of a 200-surface prescription. [Apple Silicon](https://github.com/david-hoffman/meridian-optics/actions/runs/50600479581/job/156134037991)
  repeated all nine native frames. The reviewed tree at `ef869ea`
  passed all six checks and matches main at `c6d80d1`. Physical
  keyboard input and display changes remain open.
* W04 (#105) in [PR #120](https://github.com/david-hoffman/meridian-optics/pull/120)
  on `development/conic-reference` publishes [reference cases](docs/conics.md)
  for conic and even polynomial surfaces. Production tracing remains
  limited to spheres and planes. The independently checked reference
  at `4dc7cb9` passed all four jobs and matches main at `f703be2`.
* W05 (#119) in [PR #122](https://github.com/david-hoffman/meridian-optics/pull/122)
  on `development/planar-phase` verifies [signed phase and disk modes](docs/wavefront-reference.md).
  All four checks passed after independent review at `6b10a3e`.
  Its tree matches main at `8418a0f`. Keep W02 open for the traced pupil.
* W06 (#129) in [PR #134](https://github.com/david-hoffman/meridian-optics/pull/134)
  on `development/diffraction-reference` verifies the
  [ideal circular pupil](docs/diffraction-reference.md). Keep W03
  open for a sampled pupil with traced phase and spectral weights.
  All four jobs passed on `42004b4` after independent review.
  Its tree matches main at `76fb623`. W07 in #152 checks the sign
  and orientation with a tilted pupil.
* U55 (#117) in [PR #124](https://github.com/david-hoffman/meridian-optics/pull/124)
  on `development/apple-link-map` checks the [private Mac link](docs/apple-bindings.md#hosted-apple-silicon-results).
  Cargo can copy or hard-link the application. Verify both files by
  content. The [integrated Apple job](https://github.com/david-hoffman/meridian-optics/actions/runs/50602349065/job/156139945800)
  verified the eight release archives. After independent review all
  six checks passed on `e0bb98b`. The tree matches main at `14a89b0`.
  See #153 for the subsequent binding of the staged application to
  the same link evidence. All U17 holds remain open.
* U54 (#114) and U56 (#118) in [PR #126](https://github.com/david-hoffman/meridian-optics/pull/126)
  on `development/surface-focus` restore
  [cell focus and input order](docs/long-prescription.md#u54-and-u56--editing-by-surface-name).
  After independent review all six checks passed on `be3ccc1`.
  The [Apple Silicon probe](https://github.com/david-hoffman/meridian-optics/actions/runs/50603032774/job/156142060271)
  repeated all nine frames. The tree matches main at `1ab4333`.
* U59 (#125) in [PR #130](https://github.com/david-hoffman/meridian-optics/pull/130)
  on `development/clipboard-owner` fixes [Copy and Cut](docs/path-entry.md#u59-copy-and-cut)
  after a click on a heading. A drag alone may leave the unedited
  grid cell focused. All six checks passed after independent review
  on `6824ebc`. The tree matches main at `0a980c6`.
* U57 (#121) and U58 (#123) in [PR #128](https://github.com/david-hoffman/meridian-optics/pull/128)
  on `development/wayland-composition`
  verified [Pinyin input](docs/path-entry.md#u57-and-u58--pinyin-on-wayland)
  in Save As at both scales. All six jobs passed on `85e37ef` after
  independent review. The tree matches main at `f2885c7`. Run the
  two Sway checks in sequence.
* U60 (#127) in [PR #133](https://github.com/david-hoffman/meridian-optics/pull/133)
  on `development/debian-runtime` verified the [offline installation](docs/debian-pilot.md#u60--clean-debian-13-runtime)
  with Wayland EGL and D-Bus in the pilot runtime dependencies.
  All six jobs passed at `8607277` after independent review.
  The tree matches main at `a98efc7`. Keep U05 open for clean
  desktop installation.
  Keep the isolated U10 grid checks, real input and speech gates.
* [PR #138](https://github.com/david-hoffman/meridian-optics/pull/138)
  on `development/rapid-cell-entry` covers four editor checks.
  U61 (#131) preserves [rapid input across cells](docs/long-prescription.md#u61--rapid-entry-across-cells).
  Recheck projects entered with an earlier build. On `4ba8088`,
  55, Tab, 6 and Enter could store 556 mm and leave the gap at 5 mm.
  U62 (#132) adds [keyboard access](docs/linked-views.md#u62--browse-all-trace-records)
  to all detector and surface records. U63 (#135) clears the previous
  save confirmation on a draft. U64 (#136) verifies [complete AT-SPI
  snapshots](docs/path-entry.md#u64--read-the-whole-accessibility-tree).
  Independent review and all six jobs passed on `a64fd5b`. The
  merged tree at `bca5be0` matches that revision. Linux repeated
  the rapid-entry replay. The hosted Mac verified nine frames.
* **Review earlier saved prescriptions.** On `f3a77ef`, typing 57
  over a 51 mm draft just before Open could leave 51 after Keep editing.
  Escape in File or Trace details could cancel a draft behind it.
  Provisional IME text could overwrite the recovery record. U66 (#139),
  U67 (#141) and U68 (#142) in [PR #147](https://github.com/david-hoffman/meridian-optics/pull/147)
  on `development/queued-actions` cover
  [draft ownership](docs/long-prescription.md#u66-and-u67--keep-a-draft-while-changing-focus)
  and [candidate confirmation](docs/ime.md#u68--compose-a-prescription-value).
  Keep earlier originals until the entered values are checked.
  All six checks passed on `b41519d` after independent review.
  The reviewed tree matches main at `5506059`.
* W07 (#145) in [PR #152](https://github.com/david-hoffman/meridian-optics/pull/152)
  on `development/tilt-reference` checks [signed shifts and transfer
  phase](docs/tilt-reference.md) with independent pupil integration.
  Keep W03 open for a traced pupil, spectral weights on physical axes,
  sampling warnings and comparison with this signed fixture.
  All four checks passed at `daaf3a8` after independent review.
  The reviewed tree matches main at `4efe6d4`.
* U70 (#146) in [PR #153](https://github.com/david-hoffman/meridian-optics/pull/153)
  on `development/apple-release-inputs` matched the
  [compiler inputs and staged executable](docs/apple-bindings.md#u70--match-release-inputs-to-the-private-application)
  for the same private link. Keep U17 open. All six checks passed
  on `df30977` after independent review. The tree matches main at
  `9ac4c11`. The [fresh Apple job](https://github.com/david-hoffman/meridian-optics/actions/runs/50610920555/job/156166851150)
  repeated all 146 input checks and the eight archive checks. The
  normal build still linked six live rows from dispatch 0.2.0.
* U77 (#159) in [PR #169](https://github.com/david-hoffman/meridian-optics/pull/169)
  on `development/private-foundation` checks a [private Foundation
  build](docs/dispatch-updates.md#u77--private-foundation-build)
  without dispatch 0.2.0. The [second Apple Silicon job](https://github.com/david-hoffman/meridian-optics/actions/runs/50595753555/job/156119310680)
  at `62f325f` passed the callback probe, input and link checks
  and nine native frames. Keep the normal dependency graph unchanged
  and the U17 redistribution review open. All six checks passed
  on `289f475` after independent review. The tree matches main at
  `f729a30`. The [integrated Apple run](https://github.com/david-hoffman/meridian-optics/actions/runs/50616178036/job/156183399650)
  repeated both 146-input checks, the main-thread and worker
  callbacks, object destruction, exit and both nine-frame tests.
* Next review the remaining physical desktop and licensing checks
  under U01, U16, U17 and U23. Use the row 200 comparison on
  the test machine. Keep the clean installation trial separate.
  F05 (#227) will archive the trial records and keep active
  checks in the main handoff. W12 (#228) is a separate reference
  for the first incident or grazing contact on a pure conic.
  Compare the exact sheet and parameter bounds on both platforms.
* M2 remains provisional. U01 and U23 need hardware input and speech, U16
  needs an affirmative Mac picker selection, and U17 needs redistribution
  review. Compare a clean installation on both target desktops before U05.
  G02 needs physical Vulkan and Metal devices. The scalar CPU remains the
  authority. Do not publish or sign any release.

## Related development branches

The final change in this series is #226. Check its live state
and the current main branch before starting a new change.

### Independent review before integration

The following source revisions passed independent review on their
original bases. Check each original parent against its integrated
tree, including any earlier changes to docs and the board. A squash
can cause Git to duplicate a test even in a file with no conflict
markers. Compare all code, test, data and workflow files directly
with the reviewed child. Review any changes before merging. Run
the required checks again on the resulting revision.

| Area | Original PR and reviewed head | Evidence to repeat |
| --- | --- | --- |
| Editing | #157 `5651c78`, #161 `f12a2e3`, #167 `25b3af1`, #170 `153a404` | Cancel a retrace, inspect the previous result and retry. Check queued Undo and Save, accessible paste, row focus and both pinned radii. |
| CPU geometry | #162 `15dc412`, #168 `71548c5`, #192 `3ccd697` | Repeat the exact midpoint checks and the independent local sag and normal comparisons. Preserve the opposing-term controls in #192. W08 does not validate intersections. |
| Private Apple pilot | #153 `9c90bee`, #169 `62f325f`, #180 `884741a`, #188 `e77fb9b` | Match the release inputs, link, notice and launched executable for each variant. Keep the corrected callback probe. No redistribution approval. |
| Glass and studies | #171 `cffaa7e`, #173 `4c96121`, #175 `6031dbc`, #177 `d008046`, #178 `5ced0e5`, #182 `08239f5` | Compare independent fixed-focus samples, preserve the source, reopen both study roles and verify accessible labels and window captures. |
| Paired plots | #185 `7182901`, #186 `5482154`, #190 `3098b76` | Compare serial and parallel projection meshes and selection. Check separate counts and the RMS viewport with the million-ray pair. |
| Asphere clearance | #222 `f1876ed` | Check the 1,190 exact pairs, split budgets and all 251,745 radius checks. Keep W01 open. |
| Fixed CPU inputs | #220 `2d394c2` | Check all 12 launch pairs against the independent solver and compare the 36 S10 fixed hit words between hosts. |
| Installed singlet | #218 `0ff69fc` | Use only keys in the installed Debian editor, compare the spots and check preservation through removal. |
| Mac composition | #216 `5224342` | Check both five-phase reports, the edited copy and reopen. Keep physical input open. |
| Scale hover | #214 `9ae8d06` | Verify the cleared tooltip, both display orders, actual click target and saved lens. |
| Stationary sag | #212 `171920e` | Require both signs, all 4,320 profiles and the original 5,484 cases on both platforms. |
| Linux recovery | #210 `0ab3d80` | Verify both reader directions against the same two older builds and repeat ordinary recovery. |
| Local Mac replacement | #208 `0ab0ac2` | Check both pilots and the original, private and restored launches. Keep cross-version upgrades open. |
| Orca speech | #206 `472fa86` | Use flat review to read both F-line names. Check the private playback and both editor routes. |
| Mac shortcuts | #204 `99fb91b` | Check both Command-Z pairs in the AppKit probes and the full gap and RMS on row 200. Keep physical input open. |
| Native chooser | #202 `52fc2e4` | Exercise native GTK Save As, Open, cancellation, history and the exact files on X11. Repeat typed paths separately. |
| Linux launcher | #200 `945dade` | Verify the private U69 builds from the Xfce menu, the default GIO prefix and the offline Debian container. Keep U05 and U17 open. |
| Compact recovery | #198 `a7c48c2` | Repeat the two interruptions with AT-SPI. Verify the focus, draft error, copied text, checkpoint and full saved models. |
| Display changes | #194 `0f61a75` | Require both buffer submissions while moving between virtual outputs during provisional input. Test cancellation and commit in both directions. |
| GPU evidence | #196 `4712249` | Verify 12 launch IDs, six transmissions and six clips against the independent decimal trace. Check Metal and Vulkan separately. Routing stays off. |

## Working and verified locally

* M1 passed `make check`, the license audit and locked release tests on
  Debian 13 x86-64. The final run had 50 Rust checks including doctests and 10
  Python tests. An independent reviewer repeated the offline build, checked
  malformed files and numerical boundary cases and approved the source.
* M0 was green at `0d1a21f` on x86-64 Debian 13 with Rust 1.90.0. The fixed
  offline [focus lab](Meridian.html#focus) remains a separate experiment.
* D01–D05, D07 and D08 implement [prescription 1.0 and CPU bundles](docs/prescriptions.md).
  On Linux the 128 × 16 singlet transmitted 2,048 rays. Moving the detector
  from 49.152542 to 48.625408 mm reduced the centroid RMS radius from
  39.262813 to 13.108176 µm. The exported best-focus copy was reopened.
* The [independent Python calculation](docs/validation.md) checks 2,880
  launches over seven designs, including clipped, afocal and diverging
  cases, total internal reflection and a mathematically optimal detector
  inside glass. Review exposed exact sphere tangencies being classified as
  misses or transmissions and a coincident pupil rim losing only some
  azimuths. D07 and D08 have regression tests. The loader also checks the
  formatted size limit and rejects positional arrays masquerading as objects.

## Architecture and remaining risks

`meridian-core` has no dependencies. It owns SI geometry, first-order
matrices, sampling and the scalar f64 backend. `meridian-project` owns the
validated source and immutable revision, CPU jobs and exports. A physical
detector must clear all cap edges. Exports use a new directory, stream
bounded path chunks and write the summary last. Interrupted exports may
leave an incomplete directory. See [third-party notices](docs/third-party.md)
for the audited headless graph.

Prescription 1.0 uses constant indices and on-axis collimated input.
Version 1.1 supports the [spectral comparison](docs/imaging.md) of
infinite objects with the stop at the first plane. The more general
finite-object solver remains a library API. Internal aperture ties after
refraction can depend on accumulated roundoff. See the [grazing
tolerance](docs/batch.md). Geometric spots omit diffraction, reflection
and absorption. No fabrication accuracy, end-user installation, physical
Mac desktop or device acceleration is certified. Preserve CPU f64
scientific output.

## Branches, issues and next steps

* M1 [PR #11](https://github.com/david-hoffman/meridian-optics/pull/11)
  merged into `main` as `821f7f7`. The original Ubuntu and macOS export
  failure at `95c3cae` was resolved by the shared compensated norm in D09.
  Both OSes passed the [push](https://github.com/david-hoffman/meridian-optics/actions/runs/49722653329)
  and [PR](https://github.com/david-hoffman/meridian-optics/actions/runs/49722660402)
  suites at `635d739`. The offline board passed Chromium checks in memory
  at 390 and 1366 px, covering Ready, search, both presets and arrow keys.
* [PR #14](https://github.com/david-hoffman/meridian-optics/pull/14)
  merged as `ed5b7a1`. U06 and U07 passed 200-row native Linux grid
  workflows on X11 at 1× and 2× and private Sway with live scaling,
  including clipboard, pointer, draft recovery and focused-cell AT-SPI.
  The accessibility client logged a cache warning. U08 resolved an
  Ubuntu keyboard dependency. Retain libxkbcommon-x11-0 in packaging.
  All eight push and PR jobs passed at `bb1af00`, including the
  [desktop matrix](https://github.com/david-hoffman/meridian-optics/actions/runs/49723637126).
  This [prototype](prototypes/grid/README.md) uses synthetic data.
* I01–I03 [PR #22](https://github.com/david-hoffman/meridian-optics/pull/22)
  merged as `c4e0bd0` after six green checks at `3ee595d`, including
  [both PR platforms](https://github.com/david-hoffman/meridian-optics/actions/runs/49724482731).
  The changes passed independent
  numerical review, Linux debug and release tests (83 Rust checks,
  14 Python tests) and the notice audit. [Two CC0 glasses](docs/glass.md)
  are pinned by revision and digest. Six stationary-path reference rays
  and a 54,000-target sweep checked the [aiming solver](docs/field.md).
  I06 (#16) covers exact cumulative weight thresholds. I07 (#17)
  checks the reference image scale in immersion.
* Run the [comparison](docs/comparison.md) and [convergence test](docs/achromat.md).
  The independent calculation checked all 12,816 exported records. The
  100 mm doublet reduces on-axis RMS radius from 20.86 to 1.03 µm at
  the shared detector. At +6° R80 improves while R50 worsens. Both
  designs' field RMS values changed by less than 0.002 µm after refining
  the pupil from 32 × 16 to 128 × 64. Offline Linux Chromium passed all
  32 field, line and diagram settings, zoom and sample paging from 320
  to 1440 px. Test native Safari separately.

## In progress and next actions

1. U01 (#5) remains open. U10 [PR #25](https://github.com/david-hoffman/meridian-optics/pull/25)
   merged as `8285c50`. All eight jobs passed at `f232777`. Four arm64
   [macOS frames](https://github.com/david-hoffman/meridian-optics/actions/runs/49724802185)
   visually confirmed row 200, invalid draft and recovery. The runner
   provided 1000 × 642 then 640 × 480 at 1×. Events were app-local. Before
   adoption verify physical keyboard, candidate-list IME, mixed-density
   displays, screen-reader speech, dialogs and a loaded worker on both
   platforms. Keep the toolkit out of the project and optics crates.
2. U09, U12 and U14 [PR #30](https://github.com/david-hoffman/meridian-optics/pull/30)
   merged as `86e7da8` after four green checks at `d08e833`. These implement [transactional edits](docs/editing.md) and [latest-only
   CPU jobs](docs/worker.md). Independent review found double rounding
   in equivalent units, now covered by regression tests. A 991-triplet
   unit sweep and 40 repetitions of the eight worker tests passed. The
   worker reuses exit rays on focus changes, rejects stale completions and
   caps selection storage. Compiler diagnostics still expose row and field
   information as text. U15 [PR #37](https://github.com/david-hoffman/meridian-optics/pull/37)
   merged as `8a241f0` after six green checks at `2ee09bf`. It checks pupil, fit and projection
   passes every 4,096 samples or sooner. A separate review repeated the
   optimized worker suite 30 times. This bounds work between checks,
   without promising a particular latency.
3. U11 [PR #32](https://github.com/david-hoffman/meridian-optics/pull/32)
   merged as `9c56a07` after four green checks at `75f7e44`. It adds [local saves](docs/storage.md).
   Eight repository and 20 independent Linux checks passed. Review
   exposed stage and backup corruption, access checks and filename limits.
   The corrected implementation verifies identity and contents again
   before publication. It assumes cooperative local writers. The
   desktop supports explicit recovery copies for named documents. U25 adds automatic
   discovery below. Migration remains U03 and R02 work.
4. G01 [PR #27](https://github.com/david-hoffman/meridian-optics/pull/27)
   merged as `fce6261` after all four CI jobs passed. Four benchmark tests passed
   in debug and release plus the complete optimized parity matrix. See
   [measured latency, memory and raw data](docs/benchmarks.md). Independent
   review reproduced all 32 timing summaries, the two 256-ray reference
   cases and scalar parity across 53,340 additional boundary inputs.
   This shared Linux host was sometimes throttled. Repeat the CPU timings
   alongside each device measurement.
5. [PR #31](https://github.com/david-hoffman/meridian-optics/pull/31)
   merged as `550f265` after six green checks at `43e5f8c`. The
   [G02 prototype](prototypes/gpu/README.md) passed on SwiftShader and
   Mesa lavapipe. On each, 2,236,928 rays matched CPU terminal status and
   surface after 12 guarded retries. G04 (#26) covers precision loss,
   critical branches and fallback. The [hosted
   Metal smoke](https://github.com/david-hoffman/meridian-optics/actions/runs/49725746484)
   used Apple Paravirtual and reported no status mismatch on four small
   cases. The adapter was correctly excluded from hardware qualification.
   Require real Vulkan and Metal measurements under [the compute
   gates](docs/compute.md). Software devices can test the protocol only.
   Keep automatic routing disabled.

6. U18 [PR #42](https://github.com/david-hoffman/meridian-optics/pull/42)
   merged as `7c4444c` after six green checks at `dfcff32`. It integrates the actual
   singlet. The [walkthrough](prototypes/workbench/README.md) opens
   the sample, edits a radius, checks 1,312 of 2,048 rays after clipping,
   restores full transmission, refocuses, undoes, redoes, saves, refuses
   a collision and reopens. Debian 13 X11 passed with AT-SPI, light and
   dark themes and narrow mode. The cache warning persisted. Local controls
   for the [Mac frame check](prototypes/workbench/macos/README.md) passed
   at 1× and 2×. At `b7103e1` the Mac validated focus and undo before its
   642-point desktop prevented the 680-point resize. U28 (#46) requests
   a 600-point height. All five [arm64 runner frames](https://github.com/david-hoffman/meridian-optics/actions/runs/49728000269)
   passed inspection on the rerun. With 2,048 rays Best RMS moved from
   39.262813488 to 13.108175889 µm. Undo restored 39.262813488 µm.
7. U13 and U20 (#23 and #36) include calibrated [linked views](docs/linked-views.md)
   and [through-focus RMS](docs/focus-curve.md). Independent reviewers
   checked 19,957 rays and 13,247 projections respectively. U19 and U21
   fixed first-render precision loss and interrupted detector drags.
   The number of rays affects initial view construction and drawing cost.
   Measure responsiveness on large documents before desktop qualification.
8. U16 (#29) native GTK chooser tests passed in private X11 and Wayland
   sessions. Test macOS file selection separately. [PR #47](https://github.com/david-hoffman/meridian-optics/pull/47)
   merged as `36f8f32` after ten checks at `c4330ef`.
   U22 and U24 passed the [X11 IME exercise](docs/ime.md) with a local
   Noto fallback. The running workbench saved and displayed a Unicode
   filename. U23 [Orca results](docs/screen-reader.md) include a
   keyboard-only stall on one of three launches. U30 (#49) reproduced a deadlock below.
   Physical Mac input and monitor transitions remain unverified. U17 (#33) checked
   [254 package records](docs/workbench-licenses.md). Keep binary releases
   on hold for [KDE protocol obligations](docs/kde-blur.md), Apple SDK terms and dispatch
   [attribution](docs/dispatch.md). The notice verifier and stricter release check are separate.

9. U25 [PR #51](https://github.com/david-hoffman/meridian-optics/pull/51) merged as
   `56d6511` after six green checks at `110ac96`. It adds a private local
   [journal](docs/recovery.md) for unsaved designs and pending edits.
   The source and draft remain separate. A Linux interrupted-process test
   confirmed the exact Unicode paste, restored keyboard focus, Save As,
   unchanged source and explicit deletion. Independent stress tests
   interrupted an 8 MiB write and completed 288 concurrent updates. Five
   initial recovery worker tests passed in 20 repetitions. The final
   workbench passed 42 tests with one conditional system-font test
   skipped. Thirteen independent cases covered loading-time input, close
   requests, overlapping dialogs, live previews and publication. The
   accessible Linux run caught a crash when a restored field took focus
   before its node existed. Focus now waits for that control to be drawn.
   The Linux release suite passed 123 tests before the path split.
   At `1874363` the hosted Mac rejected the test's raw 0xff filename
   before the journal ran. The fixed fixture passed with Unicode files
   on both platforms and raw Unix filenames on Linux. The additional raw path round trip runs on
   both platforms without requiring such a file to exist. Input received while loading must stay with
   the disabled window. Enter, Escape and paste have regression coverage.
   Hardware power-loss behavior remains unverified. U31 (#50) blocks
   unsupported in-place changes between 1.0 and 1.1.
10. U26 (#44) measures dense plots. U27 (#45) caught a frame where the
   previous status remained visible after editing. The fix requests a
   second layout pass before presentation. No stale status was observed
   in the repeated Linux runs up to 1,048,576 rays. U29 (#48) covers the
   debug overlay on sustained drags and tests the displayed target.

11. U16 and U31 [PR #54](https://github.com/david-hoffman/meridian-optics/pull/54) merged as `4090434` after six green checks at `62fce68`. It tests native
   dialog cancellation and [project version integrity](docs/project-versions.md).
   A 1.0 launch disk and 1.1 projected stop disk differ for a powered
   front surface. Moving the stop to the rear in the example gives
   39.262813 vs 43.172442 µm centroid RMS. The independent 70-digit
   meridional calculation and CLI agreed across five valid cases.
   A sixth rejects an overfilled stop. A separate round trip preserved
   1,024 floating-point values in 64 hand-edited files. Local Linux
   control passed typed cancellation, Save As and reopen. The [hosted Mac](https://github.com/david-hoffman/meridian-optics/actions/runs/49731052892)
   cancelled the native Open and Save sheets with the document unchanged,
   then verified typed save and reopen. Accepting a real selection remains open.
   The full Linux run passed 126 Rust checks in both modes, four
   benchmark checks, 15 Python tests and mobile and desktop board controls.
12. U32 (#52) and U33 (#53) are local installation experiments. Test
   fresh installation, launch, dependencies, upgrade and removal in
   isolation. Keep binaries private pending U17 and separate authorization
   for production publication.

13. U30 [PR #55](https://github.com/david-hoffman/meridian-optics/pull/55) merged as `06057e5` after ten green checks at `4472705`. It fixes a [queued-writer
   deadlock](docs/accessibility-lock.md) in the Linux adapter.
   Repeated private Orca tests, the integrated workbench and grid
   smoke tests, the driver regression and both platform dependency
   graphs passed locally. A working 1.90 build uses one shared, pinned
   copy under the upstream MIT option with Chromium terms retained.
   Remove the override once the toolkit resolves the upstream fix.
   U23 still needs audible speech and improved field announcements.

14. U26 and U29 [PR #57](https://github.com/david-hoffman/meridian-optics/pull/57) merged as `a1adb89` after six green checks at `c11e34a`. They keep a [bounded
   detector display](docs/dense-plots.md) and the complete scalar result.
   The integrated workbench passed 46 regular tests in both build modes.
   The separate timing test ran at both populations. A reviewer checked
   72 single-pass slider moves, pinned selections and all visible marks
   in a 66,049-ray case. The [native Linux run](docs/foreground.md)
   measured Open, Best, Undo, Insert, Cancel and Retry with the actual
   million-ray desktop. On this VM Cancel took 42 ms to acknowledge
   and Retry took 848 ms. U34 (#56) is investigating the first-paint
   and pinned resize outliers. U23 is testing repeated editor focus and
   committed gap announcements. U32 and U33 need isolated install tests
   against the audited source. Verify each on the appropriate OS.

15. U32 and U33 [PR #60](https://github.com/david-hoffman/meridian-optics/pull/60) merged as `d205956` after six successful checks at `a6242d2`. It tested isolated installs
   without uploading binaries. The [Debian 13 pilot](docs/debian-pilot.md)
   launched two builds through GIO. The three saved prescriptions retained
   a 48.62540776710226 mm gap after upgrade, rollback and purge. A negative
   check rejected a changed beam. Interrupted launches left no test processes.
   The [Mac bundle pilot](docs/macos-local-install.md) passed five portable
   checks. Hosted Apple Silicon macOS 26.7.3 passed launch, private
   recovery, quit, dependency inspection and five bundled probe frames. U17 reviewed [1,009 generated files](docs/apple-bindings.md)
   and [dispatch alternatives](docs/dispatch-updates.md). No supported
   stable upgrade removes the legacy dependency. Maintain the distribution hold.
16. U35 (#58) measures idle CPU and wake-up. U36 (#59) reproduced lost
   keyboard focus on Surface 200 when reducing a loaded workbench from
   1280 × 820 to 640 × 580. Verify scrolling, focus, clipboard and undo
   on the last row. U16 needs human confirmation of native Mac selections.
   U34 moves view preparation off the foreground in an isolated experiment.
   Review cancellation, fit reuse and late completions before adopting it.

17. U16, U23 and U36 [PR #64](https://github.com/david-hoffman/meridian-optics/pull/64) merged as `306718a` after six checks at `e644e0d`. It covers input, focus
   and file selection. The [200-interface test](docs/long-prescription.md)
   exercises a 4 mm beam and 25,600 interactions at each of two gaps.
   Both scales preserved cell focus through a compact resize. An extra
   regression protects intentional scrolling when the footer changes.
   Linux Orca [repeated announcements](docs/screen-reader.md) passed.
   Twenty-one gap announcements matched their source decimals and units.
   The final Linux desktop passed 49 regular tests and five probe
   frames. The independent 110-digit vector check agreed with both
   70-digit meridional cases. The [native and bundled Mac probes](https://github.com/david-hoffman/meridian-optics/actions/runs/49734103941/job/153206909910)
   verified eight cells, gap metadata, native focus, F2 editing and
   Escape returning focus. Audible delivery and VoiceOver remain open. The [manual Mac mode](prototypes/workbench/macos/README.md) needs
   human approval of two panels. Apple does not allow the program to
   generate that approval. A synthetic test caught an unintended write
   in an early test helper. The guard now rejects all twelve wrong choices
   before dispatch. No unexpected paths were accessed in the final trace.
   U37 (#61) covers exact counts on clipped resizes. U38 (#62) checks
   caret CPU usage. U39 (#63) adds a separate launch diameter control.

18. U34, U35 and U38 [PR #65](https://github.com/david-hoffman/meridian-optics/pull/65)
   merged as `093f645` after six successful jobs at `5413706`. They move [view
   preparation](docs/worker.md) off the UI and use a [steady caret](docs/idle.md).
   The same single worker prepares the full table, density overview and
   through-focus fit before publishing an immutable result. The worker
   API remains independent of graphics. Independent checks caught delays
   in cancellation on long prescriptions and disposal under the mutex.
   Both have regressions. Linux passed 128 Rust tests in each core profile,
   four benchmark checks, 16 Python tests, the board and 51 regular desktop
   tests in both modes. The optional million-ray timing test ran separately.
   U37 must preserve the visible sample and exact counts on clipped views.
   A rejected experimental index produced a spurious grid at ±2 µm.

19. U39 [PR #67](https://github.com/david-hoffman/meridian-optics/pull/67)
   merged as `b24b2bc` after six green checks at `b2fd95c`. The [incident beam
   editor](docs/beam.md) preserves pending text in a separate v2
   checkpoint. Version 1 grid records retain their original format.
   Independent review checked 37,620 inputs against the compiler, project
   size boundaries, older readers, composition, paste and stale results.
   Only Apply recompiles geometry. The maximum 4,096-surface model still
   took over 100 ms on Apply in a shared-host trial. Extreme diameters
   can exceed the numerical range of the solver. The workbench labels
   failed results and permits undo.
   Linux passed 137 workspace tests in each profile, four benchmark tests,
   16 Python tests, both board sizes, 60 ordinary desktop tests in each
   profile, five control frames and X11 interrupt and restart checks.
   Fcitx Pinyin cancellation and commitment passed. AT-SPI reported a
   cache warning but returned the expected focused error, RMS and counts.
   U40 (#66) is testing construction from a new one-plane document. Start
   with Insert while the medium is still air. Check the full-precision
   gap against the saved example. U37 (#61) is comparing exact clipped
   views with a full launch-order scan. U01, U16, U17, U23 and G02 retain
   the platform and redistribution limits above.

20. U40 [PR #70](https://github.com/david-hoffman/meridian-optics/pull/70)
   merged as `968389e` after six green checks at `472a345`. It adds **File → New**
   and Command/Control + N. [Build a singlet](docs/build-singlet.md)
   from one plane, save it, refocus, undo and reopen. The Linux desktop
   checks used individual cell edits and an independent two-row paste.
   All 2,048 rays and 4,096 interactions agreed with the reference after
   mapping the IDs. Independent review caught a paste leaking into the
   replacement document, lost focus after cancelling discard and modified
   shortcuts. All three have regression tests. The detector label now
   clears the last plane in the short-gap view.
   Debian 13 passed 68 ordinary desktop tests in each profile, the full
   X11 walkthrough, six app-local control frames, the board, 137 workspace
   tests per profile, four benchmarks and 16 Python tests. The
   [hosted Mac](https://github.com/david-hoffman/meridian-optics/actions/runs/49737563453)
   built the singlet via paste and confirmed 39.262813488 µm RMS at revision 3
   and after reopening at revision 1 in a 1024 × 642 window. The U39 Mac
   artifact showed native focus, sheet cancellation and typed save and
   reopen at 1×. Its 770 × 600 view had only one row visible at a time.
   Keep physical Mac input, speech and clean-desktop installs open.
   Next verify U37 (#61) clipped views including adjacent scales, U41
   (#68) detector placement from signed BFL and U42 (#69) XML provenance
   in the desktop notices. U17 remains open pending release review.

21. U37 [PR #72](https://github.com/david-hoffman/meridian-optics/pull/72)
   merged as `23a32d6` after six checks at `7530ef4`. It uses conservative
   bounds for each group of 16 hits and stores the first real hits of
   the fitted view together. A fixed physical grid lost visible rays at
   large magnification and was discarded. The cache now distinguishes
   adjacent requested ranges even when both round to one screen scale.
   Independent review compared 145 frames including mark identity, meshes,
   picks and outside counts. A separate comparison covered 377 frames and
   31,307,848 hits. See the [measurements](docs/dense-plots.md) for
   the six timing rounds and the additional 3 MiB per million-hit table.
   Debian 13 passed 71 ordinary desktop tests per profile, the million-ray
   release timing probe, full X11 walkthrough and six control frames. Both
   workspace profiles passed 137 tests plus four benchmark tests, and all
   16 Python tests passed. Next test placement from signed paraxial focus (U41) and verify the platform
   source credits (U42).

22. U41 [PR #77](https://github.com/david-hoffman/meridian-optics/pull/77)
   merged as `5575284` after six green checks at `b7d310d`. It adds **Paraxial** and
   Command/Control + Shift + P. The [new project](docs/build-singlet.md)
   now needs three cell edits and one placement. The [guard](docs/first-order.md)
   bounds the transfer and every rim before converting through the source
   units. The workbench also checks the plot's millimetre range. The
   singlet's computed 49.15254237288135 mm gap is one binary64 step below
   the fixture. Repeating the command leaves history unchanged.
   Independent checks included 13 retained conjugate fixtures and a
   rational sweep over 11,034 designs. No invalid placements passed.
   The guard declined 152 mathematically positive targets near contact
   or cancellation. The derived BFL report remains unchanged.
   Review found a same-frame radius paste racing both focus shortcuts.
   The grid now gets the edit first. A separate regression activates
   **File → New** using Enter after an accessibility focus request.
   One loaded X11 Redo sent a stray z into the grid. It did not recur
   on the repeat run. The private synthetic X server now disables key
   auto-repeat for explicit keystrokes. No app input was filtered for
   this test. Physical keyboards still need qualification.
   Debian 13 passed 144 workspace tests per profile, four benchmark
   tests, 16 Python tests and both board widths. The workbench passed
   76 ordinary tests per profile, the full native X11 walkthrough, six
   app-local control frames and a separate release construction run.
   The [hosted Mac](https://github.com/david-hoffman/meridian-optics/actions/runs/49740517777)
   displayed both focus controls, constructed the lens by paste and
   reproduced 39.262813488 µm after reopening at 1×. The explicit
   Paraxial pointer and keyboard exercises ran on Linux.

23. I08 (#73) and I09 (#76) merged in [PR #79](https://github.com/david-hoffman/meridian-optics/pull/79) after eight green Linux and macOS checks. They give
   multi-field projects a separate [comparison worker](docs/worker.md).
   It shares the scheduling code with the spot worker. Only the spot
   path reuses exits. The editable desktop still accepts 1.0 projects.
   The imaging worker accepts a shared immutable 1.1 snapshot, prepares
   views off the UI thread and rejects superseded jobs before publication.
   [Spectral fits](docs/imaging.md) check cancellation between groups
   of at most 4,096 samples, including disk construction, sorted runs
   and weighted thresholds. A single aiming solve and cleanup can still
   delay return. A 256-entry heap avoids a second million-point array.
   Two pretraced stress cases showed about 25% extra analysis time.
   See the [paired timings](docs/spectral-timing.csv) for tracing and
   analysis together. The saved examples exported identical files with
   and without checks. Independent tests compared 4,183 bundles, 947
   interrupts and all 12,816 saved-design ray records. A separate review
   confirmed 216 energy threshold cases. Review exposed two earlier
   solver defects, tracked under D10 and D11 below.
   Debian 13 passed 151 workspace tests per profile, four benchmark
   tests, 16 Python tests and both offline board widths. The workbench
   passed 76 ordinary tests, full X11 input and recovery, and six
   app-local control frames with the shared scheduler. All eight
   Vulkan tests passed on Mesa software Vulkan. Both Mesa and SwiftShader
   matched terminal states over 2,236,928 rays each with 12 CPU retries
   per implementation. Neither device qualifies as physical GPU evidence.

24. D10 (#74) and D11 (#75) merged in [PR #80](https://github.com/david-hoffman/meridian-optics/pull/80) after eight Linux and macOS checks. They correct
   [weighted imaging](docs/spot.md#computation-and-checks) in both paths.
   A ray of weight 2⁻⁶⁰ at x = 1 m followed by unit weight at x = 0
   used to vanish from the centroid, changing the expected distortion
   at ideal height 2⁻⁶⁰ m from zero to −100%. The updated fit uses
   the smaller mixing fraction, and compensates signed detector
   moments at high contrast. Constant coordinates remain exact.
   When x = ±2⁻⁵⁷⁰ m and slopes are ∓2⁻⁵⁰⁷, a covariance product
   can round to zero and hide a real focus at 2⁻⁶³ m. The solver now
   reports unresolved products, including losses in rotation. It may
   reject valid minima. Near underflow, rejection can depend on order.
   The independent exact-rational sweep covered 5,797 cases and 500
   targeted follow-ups. In 36 cancellation cases outside the correction
   threshold, relative centroid error reached 2.34 × 10⁻⁹. The sparse
   radius check improved from 11,156 binary64 steps of error to one.
   See the [criteria and limits](docs/spot.md#independent-numerical-checks).
   Debian 13 passed 161 workspace tests per profile, four benchmark
   tests, 16 Python tests and both board widths. Both saved imaging
   designs exported byte-identical summaries, rays and prescriptions.
   All eight GPU tests passed on Mesa. Both software Vulkan devices
   matched statuses across 2,236,928 rays each with 12 retries each.
   The workbench passed 76 ordinary tests, the native X11 walkthrough
   including recovery, and six Linux control frames for the Mac harness.

25. U42 (#69) merged in [PR #81](https://github.com/david-hoffman/meridian-optics/pull/81) after ten Linux and macOS checks. It records both distinct
   [server-decoration sources](docs/kde-blur.md#server-decoration), the
   blur protocol and the full LGPL text. Both client packages now refer
   to the complete license, even though the two credits are identical.
   The offline collector checks the target, features, archive digests
   and Git object IDs. The Linux job tests the two locked graphs and
   rejects 22 simulated source, platform, version and feature changes.
   On Debian 13 the independent collector check confirmed 254 dependencies,
   258 distinct texts and notice digest `a26b2998`. Both notice tests
   and five Mac staging tests passed, as did 161 Rust workspace tests
   in each profile, four benchmark tests, 16 Python tests and both
   offline board sizes. The release check still fails as
   intended. The checked-in client includes KDE blur. The separate
   experiment that removed it leaves the misc decoration client.
   Continue U17 under #33 for generated bindings, Apple SDK terms and
   historical dispatch attribution before any binary distribution.

26. U43 (#71) and U46 (#84) merged in [PR #86](https://github.com/david-hoffman/meridian-optics/pull/86) after six green checks. They fit the
   [two lens rows](docs/long-prescription.md#compact-windows) at
   770 × 600. Returning from Plots restores the precise cell selection.
   In independent negative controls the second radius region had zero
   contrast in the old layout and removing only the focus handoff broke
   keyboard copy. On Debian 13 the 200-surface fixture passed 12 checks
   at each of 1× and 2× for AT-SPI focus, bounds, values, RMS and exact
   Save As bytes through resizes to 510 × 570.
   A native run also exposed an unrelated rapid-click error when
   inserting a row and selecting its radius. egui counts clicks across
   widgets. The previous build entered a draft and Copy left the
   clipboard sentinel intact. The workbench now checks the same cell
   and revision against the configured double-click interval. The
   same-cell, adjacent-cell and Insert regressions pass. The earlier
   standalone grid remains a separate toolkit experiment.
   Debian passed 80 ordinary workbench tests, a full X11 walkthrough
   including Insert, Copy and recovery, and six Linux control frames.
   Both workspace profiles passed 161 tests each. Four benchmark tests,
   16 Python tests and both offline board sizes passed. The
   [hosted Mac](https://github.com/david-hoffman/meridian-optics/actions/runs/49745113575)
   displayed both rows and the detector controls at 770 × 600. Reopening
   the constructed lens reproduced 39.262813488 µm RMS.

27. I10 (#78) on `development/native-study` adds
   [File → Imaging study](docs/imaging-study.md). The editor remains
   on version 1.0. One separate loader replaces pending study requests
   and discards stale results even when revisions match. Version 1.1
   studies are read-only. A blocked file read can delay another study.
   The comparison worker uses all samples for numerical measurements,
   full axis extents and RMS circles. The view draws up to 4,096
   detector hits. Mark sizes are independent of weights. The common origin and scale persist
   across lines within a field. Changing designs refits the scale.
   The independent geometry check covered 160 renders, including dense,
   clipped and reordered spectra. The largest observed discrepancies
   were 0.000062 logical points for marks and 0.050 points for dashed
   circle endpoints. The independent weighted centers, RMS and energy
   radii agreed within 1.46 × 10⁻¹⁶ m on these fixtures. Scope is
   geometric optics with the documented [sampling](docs/imaging.md).
   Explicit regressions cover mixed document and study input, a grabbed
   but unmoved detector, dirty close, version errors, Undo, path Escape,
   superseded loads, failed reads and unresolved light. Title and error
   strings are bounded before text shaping. At high spectral contrast
   a rounded unity transmission with one lost line shows >99.99%.
   Debian 13 passed 161 workspace tests per profile, four benchmark tests,
   16 Python tests and both offline board sizes. The integrated debug
   workbench passed 36 native X11 frame checks and seven Linux control
   captures for the Mac probe. A 1,031-line test exposed clipped selector
   text. A keyboard test found offscreen Tab focus after scrolling. Both
   fixes passed at 510 × 570, and all 12 study frames and seven Linux
   control captures were repeated. The final workbench passed 99 ordinary
   tests per profile. Two optional timing and font checks were skipped.
   The Mac harness
   switches designs and verifies the +6° F radius of 56.981 µm before
   returning to the unsaved lens, saving it and checking its reopened
   inputs. The first Ubuntu job stopped at an unrelated Microsoft
   repository returning HTTP 403. U48 (#90) confines update and install
   steps to Ubuntu’s signed sources on 24.04 and fails on absent sources
   or index errors. [PR #89](https://github.com/david-hoffman/meridian-optics/pull/89)
   merged after independent review and all 12 checks passed, including
   both hosted desktops, grid and GPU smoke tests. The two hosted Mac
   runs produced byte-identical study frames. Paired plots, view
   persistence and report export stay open.

28. U44 and U45 preserve the launch ID and the first rejecting surface
   when selecting from the sparse layout or full failure table. If a new
   trace changes the failure, selection clears. A pending invalid draft
   retains its own cell. The list distinguishes keyboard focus from
   activation and keeps the focused row visible without creating a
   widget for every sample. Home, End, page keys, arrows, Space, Enter
   and accessibility actions share the same selection. An open dialog
   disables the separate Trace details window, including a shortcut
   and navigation received in one frame.
   On Debian 13 the integrated workbench passed 103 tests per profile
   with the two optional checks skipped, Clippy, notice verification,
   38 X11 frames and seven Linux control frames. Independent X11 trials
   saw the original pointer failure without U44 and the End failure
   with U44 alone. With both fixes, layout ID 1412 and keyboard ID 2047
   selected S1 on the clipped singlet. The [two-plane fixture](docs/linked-views.md)
   linked S2 at both 1280 × 820 and 770 × 600. A 26 mm beam moved the
   first loss to S1 and cleared the stale ray. A synthetic test navigated
   a list of 1,048,576 IDs. [PR #92](https://github.com/david-hoffman/meridian-optics/pull/92)
   merged after independent review and all six CI checks passed.
   Physical Mac input remains open under U01.

29. U47 used Debian 13, Orca 48.1, Speech Dispatcher 0.12 and eSpeak NG
   on a private PulseAudio null sink. Eight sessions reached the first
   radius in ten Tab presses. The final two used `cee7b8c`. The invalid
   radius message produced 133 active 20 ms blocks. Escape restored 50.
   Undo stopped the first gap message after 1.29 s. Best RMS repeated
   it to completion in 6.55 s. The verifier compares Orca text, dispatcher
   events, keystrokes and recorded PCM activity above −45 dBFS.
   Independent checks rejected 51 malformed trials. Each capture logged
   one AT-SPI cache warning. No microphone, speakers, existing desktop or
   external audio service was used. Pronunciation, intelligibility and
   VoiceOver remain unverified under U23. The optional GPL test programs
   are outside the application dependency graph. [PR #95](https://github.com/david-hoffman/meridian-optics/pull/95)
   merged after independent review and all six checks passed.

30. U49 prepared a separate source root, verified the modified winit
   files, notices and dependency graph, then compiled offline against
   a fresh release target. The stock and isolated Linux builds shared
   application revision `2a95db4`. Only the former bound the advertised
   KDE blur manager. Native Sway without XWayland gave seven byte-identical
   PNG pairs and 534 matching accessibility records on each of two runs.
   The isolated build passed 99 ordinary release tests and 36 X11
   captures. A second clean build at `077e777` passed all 103 ordinary
   workbench tests in release mode, 38 X11 captures and the same
   notice and executable checks. Six preparation tests and five audit tests include
   modified source, missing notices and unexpected build origins.
   Separate artifact probes rejected stock, stripped, wrong-architecture,
   missing-marker and forbidden symbol or byte controls. The stock
   notice check passed and the release check failed as intended.
   These checks assume trusted tools and sources. They do not qualify
   shipping a modified dependency or settle redistribution obligations.
   See [the recipe and build hashes](docs/kde-blur.md). PR #96 merged
   after all six checks passed. Some earlier Mac jobs went unassigned
   when GitHub reported limited runner capacity. Retry failed jobs
   after confirming the annotations. Retain both platform checks.

31. I12 adds a GUI-independent comparison of nominal dimensions, signed
   fields, sampling, reference line and relative weights. Use the project
   writer for decimal ties and integer products for weight ratios.
   A one-bit change can move an EE80 threshold to another annulus.
   Independent Python checks agreed on 66,620 weight-vector pairs and
   418,454 mixed-unit pairs. Repeated values retain their source order.
   Tests include reopening, minimum subnormal weights, the last of 4,096
   lines and each mismatch. On Debian 13, `make check`, the locked
   release suite, four benchmark checks, 16 Python tests and both offline
   board sizes passed. The workspace had 165 Rust tests in each profile.

32. U50 scopes composition, cursor and undo history to the active dialog.
   The old implementation opened or saved unconfirmed text, normalized
   newlines to spaces and allowed Ctrl+Z to restore a cancelled path from
   the other dialog. A real X11 test also found that Tab could lose button
   focus on IME deactivation. The shared editor separates composition
   from text, rejects invalid paste and gives cancellation priority.
   The independent review replayed 24 file operations and 42 egui
   interaction cases on Linux, including simulated Mac shortcuts.
   The [XIM test](docs/path-entry.md) cancelled one Pinyin candidate,
   committed 光学 and saved `Étalon光学.json` with Space after Tab.
   Local Linux checks included 110 ordinary workbench tests, 42 X11
   captures and seven app-local probe frames. Two optional probes
   were skipped. Native Mac input-method checks remain open.

33. I11 keeps an immutable pin across repeated loads, failed comparisons
   and cancellation. Returning to the editable lens drops both results.
   Changes to field or wavelength apply to both charts. The +6° F-line
   displacements are −2.453 µm and +0.273 µm, measured relative to each
   design's own combined centroid. The limits stay at ±200 µm. A separate
   70-digit reduction of 162 values agreed within 1.33 × 10⁻¹¹ µm.
   Verification covered 73,728 plotted markers, 224 layout combinations,
   cancellation at 983,040 area samples, duplicate line and field lists
   up to 4,096 entries, and mixed-unit and faint unresolved cases.
   A stale scroll offset had hidden a comparison warning when returning
   to compact mode. Both widths now reset independently on a new load.
   On Debian 13 the debug and release workbench runs each passed 118
   ordinary tests. Two optional timing and font tests were skipped.
   Input is applied before collecting a completed load so a queued
   shortcut cannot alter a new selection before its first paint.
   Linux verification included 49 X11 captures and eight app-local
   probe frames. Hosted macOS passed on `dee03c9` and again on
   `aa36e42` after integration with #101.

34. I13 binds each design to its report inside ImagingSnapshot, writes
   CLI-compatible role folders and 24 columns of metrics and records
   the selection in study.json. The reader uses the embedded inputs
   alone. It checks nested shapes, indices, roles and sampling, then
   returns fresh revision-1 designs. Export assumes a trusted existing
   parent and no simultaneous external changes. It cannot guarantee
   cleanup after a crash. Linux checks reproduced all 672 files from
   96 moved study records, including blocked and unresolved rows.
   Ten CLI replays agreed across 7,009,223 bytes. Tests included two
   8 MiB inputs, 258 duplicate-key mutations, concurrent writers,
   cancellation, collisions and descriptor exhaustion. A directory
   left behind at a four-descriptor limit prompted a cleanup fix.
   The independent table reductions and their measured discrepancies
   are in [the study format](docs/study-export.md). Debian 13 passed
   176 workspace tests in each profile, 118 ordinary workbench tests,
   19 X11 study frames and eight Linux app-local frames.

35. I14 exports the displayed result and an optional compatible pin from
   shared immutable snapshots. It holds the dialog through cancellation
   and reports a completed write even if Escape races with the last sync.
   A Linux X11 trial moved both source files, stopped during the second
   ray table and verified removal of the partial export. Retry to the
   same destination wrote 196,872 launches per role, all 32 metrics rows
   and the +6° F selection. A late Escape left success visible. The
   original unsaved 51.125 mm edit and untouched file were verified.
   Tests include spawn errors, duplicate submission and modal input.
   A deliberately delayed X11 redraw reproduced a missed submission.
   A paste and Enter arriving together correctly leave the dialog open.
   The test now requires a matching clipboard readback before Enter.
   Both profiles passed 176 workspace and 123 ordinary workbench tests.
   The Linux app-local probe passed eight frames and recomputed both F
   radii from the exported rays. The native Mac picker still needs a
   human selection.

36. I15 identifies a saved study or a project by content after a bounded
   read of one regular file. It never loads paths from a study. One
   worker processes a reference and current study in order, publishing
   only a complete pair. A single clears the previous pin on success.
   Failed opens leave the previous pin available for retry. With a pin
   and two large incoming designs, three reports can coexist briefly.
   Private checks covered two full 8 MiB projects, terminal links,
   named pipes, errors in either role, replacement and cancellation.
   X11 reopened moved, renamed single and paired records at +6° F,
   verified roles by the marks in the upper part of each plot and
   checked new exports. Bad reference and line inputs cleared the
   old plots. The original edited lens stayed untouched. Debian 13
   passed 178 workspace and 126 ordinary workbench tests in each
   profile, 60 X11 captures and eight Linux app-local probe frames.
   Two optional workbench checks were skipped. I14 had 54 X11 captures
   with the same path readback guard before opening or saving.

37. I16 used clean revision `1fce3da` on Linux x86-64 for the v1 archive.
   The Python reference freezes all expected values before running
   the CLI or collecting actual CPU paths. Replaying the archive checks
   the keyed differences, totals and missing cells and reruns both
   calculations. The [manifest](data/validation/v1/manifest.json) records
   host, source and observation digests and the worst signed errors.
   A separate 64-digit Decimal ray reconstruction checked each of the
   13,006 samples and each path. Against that calculation, stop, detector
   and fan differences were at most 1.50 × 10⁻¹⁷ m for Python and
   1.62 × 10⁻¹⁷ m for Rust. These observations apply to the specified
   designs, shared glass data and loss controls. I05 remains open.
   Debian 13 passed 178 ordinary workspace tests per profile, four
   benchmark checks, 34 Python tests and a clean archive replay.
   The path probe is skipped during normal workspace test discovery.
   The replay runs it explicitly with all seven input files.

38. U51 recorded both Apple target graphs from the locked archives.
   The 1,002 generated children and seven module roots resolve to 146
   predicted files on each target. An independent Cargo graph check
   confirmed the features. Linux tests exercised actual compiler
   dependency records and malformed variants. A deliberate false gate
   separated from a declaration by a comment or blank line exposed an
   assumption in the predictor. Both cases now require review. Native
   compiler verification does not establish linker retention or resolve
   licensing. The Intel graph has no native run. All ten inventory and
   dependency-record tests, 18 other workbench audit and local package
   tests, make check and the locked release tests passed on Linux.
   The hosted [Apple Silicon build](https://github.com/david-hoffman/meridian-optics/actions/runs/49758651798/job/153287743118)
   on `b1eb357` verified all 146 generated source files in seven
   crates and eight native frames. The merge from main preserves
   the reviewed audit and workflow. The tracker and roadmap record
   the original native result. Linux repeated both graph predictions,
   28 audit and application checks, 126 workbench tests, eight window
   frames, 34 Python tests and 178 workspace tests per Rust profile.
   Desktop and mobile board checks passed. Require new hosted checks
   on the integration commit.

39. G05 adds a strict check on the eight-row numerical sweep. Only
   absence of an adapter permits CPU-only fallback, with parity on all
   four small cases. The Linux required-device job and unrounded engine
   checks remain. Debian 13 passed eight release GPU tests and five
   transcript tests. Both Mesa lavapipe and Chromium SwiftShader checked
   2,236,928 rays each with 12 CPU retries and zero status mismatches.
   A missing Vulkan ICD reproduced all four fallback rows. A read-only
   Mesa shader cache produced an unexpected warning in one transcript.
   The checker rejected that run. Using a private writable cache fixed
   the environment.
   The hosted Mac on `1a68997` subsequently passed the full sweep.
   All ten archived lines in #140 match the hosted job. A fresh
   Debian run on the integrated branch passed eight release tests,
   five transcript tests, the full Mesa sweep and four no-adapter
   CPU controls. The 12 retries were rim cases on the dense three-
   doublet model. These figures cannot establish physical device speed.

40. U52 confirmed low contrast in the Linux export collision frame
   from PR #106. Dialog errors now use the prescription error colors.
   A separate regression reproduced a system appearance change replacing
   the selected palette and restoring the blinking caret. Selecting the
   application theme explicitly keeps both settings. Linux X11 clipboard
   and AT-SPI checks passed on an occupied Unicode path in both themes.
   The weakest measured contrast among the four text samples was 5.60:1.
   Hosted PR #106 passed the Mac workbench check, including export and
   recovery of the unsaved edit. Ubuntu PR #107 restored the two designs
   and then the single at +6° F. The [hosted Mac run](https://github.com/david-hoffman/meridian-optics/actions/runs/49757923657)
   opened the pair after switching to +3° and all wavelengths. Its eighth
   frame showed the restored +6° F pair, both RMS radii and the origin
   note at 1024 × 642. Both hosted jobs used the earlier colors.
   The [PR #110 checks](https://github.com/david-hoffman/meridian-optics/actions/runs/49758651705)
   on Ubuntu and Apple Silicon reproduced the I16 archive with the same
   largest stop, detector or fan difference of 2.602 × 10⁻¹⁷ m.
   Check every individual PR and commit before merging. With the U52
   palette pinned, 127 ordinary debug tests, 60 X11 captures and eight
   Linux app-local frames passed. The two optional checks were skipped.
   During the U53 trial clicking a surface name moved selection without
   restoring keyboard focus. Track the fix separately as U54 (#114).
   After #112 merged, independent review and a fresh Linux run
   confirmed 6.345 and 5.603 for light error and path contrast,
   8.644 and 5.886 for dark. The Unicode destination and marker
   remained unchanged. All 127 ordinary workbench tests, eight
   app-local frames, both board sizes and workspace checks passed.

41. U53 uses the generated 200-surface prescription in the real
   workbench. Debian 13 passed the nine-frame harness, including the
   restored study, invalid draft, exact final gap, undo, redo and save.
   At 770 × 600 the worker returned 2.463196593810 and 3.768847229153 µm
   RMS for the two gaps. An independent Linux replay at five viewport
   and scale combinations checked the same values. Edited and original
   bytes and the temporary file guard were reviewed independently.
   The integrated test uses app-local events.
   [Apple Silicon at `7b73f8d`](https://github.com/david-hoffman/meridian-optics/actions/runs/49761073182/job/153328407334)
   verified the ninth frame at 770 × 600 and Save As. New independent
   review checked draft rollback, all 128 rays and the saved copy.
   The integration with `f108b73` changes only checkpoint and evidence
   files relative to the reviewed head. On Linux the nine frames
   and 127 ordinary workbench tests passed. Separate X11 input at
   770 × 600 confirmed zero-gap rejection, Escape, the full
   48.93712567890123 mm edit, Undo, Redo and Save As. AT-SPI
   reported 2.463 and 3.769 µm, matching the two CLI checks.
   The original bytes were unchanged. The six hosted jobs passed.

42. W04 verified the [published examples](data/validation/conic-reference.json)
   with an 80-digit Decimal reference. An independent direct-sag
   calculation at 102 digits checked 39 entries, three polynomial
   intersections and 305 ideal focusing paths including optical length.
   Both computer algebra and explicit examples distinguish tangent,
   wrong-sheet and multiple incident hits. Mutating the skew A4
   coefficient failed the independent detector checks. Seven reference
   tests passed on Python 3.12 and 3.13. This is validation preparation.
   No project file or production ray path accepts an asphere yet.
   The integration review independently solved the three ray
   fixtures with 112-digit arithmetic and checked every published
   ray value. Across 305 exactly focused rays, the optical path
   from z = −1 mm to the detector was 32.25 mm. The skew detector
   point was (5.214082332099, 4.655328601933) mm. Only the skew
   and polynomial bump roots use hand-selected brackets.

43. W05 defines four prescribed phase examples on a 5 mm radius
   pupil. The physical focus stays fixed. Moving only the reference
   center downstream by 0.1 mm gives −1.23824435170110 waves at the
   rim. The opposite shift gives +1.24317029765256 waves. Tests check
   the signed phase before any wrapping, the axial offset recorded
   in the output and preservation of weak defocus. At 64 panels the
   largest coefficient or RMS error against independent continuous
   moments was 1.285 × 10⁻¹³ waves. Five tests passed on Python 3.12
   and 3.13 on Linux. This does not establish accuracy on a traced pupil.
   Independent closed-form integration at 105 digits confirmed the
   signed rim values. Centered RMS for the two shifts was
   0.357448812681634 and 0.358870792282508 waves. The largest
   64-panel discrepancy was 1.28403 × 10⁻¹³ waves.

44. U55 passed ten private application tests and the six compiler
   input tests on Debian 13. Independent review included a synthetic
   arm64 Mach-O link with one live and one dead symbol attributed to
   the older dispatch archive. Ambiguous inputs, changed paths,
   malformed maps and duplicate keys failed. Linker commands and
   unredacted maps stay in a temporary directory. The hosted job at
   `e988ffc` then passed after replacing the hard-link assumption
   with a regular-file and byte comparison. All eight archives were
   present. The linker credited six live rows to dispatch 0.2.0.
   Unattributed code can be present even with zero rows. Independent
   review checked path and archive identity and distinct dispatch
   versions. The integrated release job passed on Apple Silicon.

45. U54 and U56 passed 137 ordinary debug and release tests with two
   optional tests skipped. Four focus regressions and a strengthened
   navigation test failed before U54. The U56 test on that intermediate
   version could write +29 mm to the wrong surface instead of −29 mm
   on the rear. Sixteen additional independent tests covered both
   event orders, copy, current and invalid drafts, toolbar actions,
   covered cells and multiple releases. A second Linux reviewer checked
   rapid input, access to row 200 and 12 exact saved models across edit,
   undo and redo. With multiple releases the grid cannot infer every
   click target and may ignore ambiguous text. Physical input, listening
   and the separate U59 label selection case still need verification.
   The integration replay repeated the air002 name click, focused
   row 200 and copied 49.152542372881356 mm exactly on Linux X11.
   The nine-frame Linux control checked both study exports. Both
   integrated native jobs passed on `be3ccc1`.

46. U54/U56 completed all 61 X11 captures. U57/U58 passed the two
   Wayland scales, X11 Pinyin and the nine-frame Linux control. With
   the older changing dialog geometry one 2× run stopped at ni ha.
   The revised test observes the first preedit, complete candidate,
   popup buffer, selection, field geometry and the saved prescription.
   A 480-frame independent check covered long candidates and accessible
   labels across themes and scales. The debug and release suites passed
   138 ordinary tests. Two opt-in checks were skipped. U51 matched the
   compiler input prediction on Apple Silicon.
   During integration the Fcitx popup showed 光学 below the fixed
   field and the full composition remained visible above it. Both
   Sway trials reported (414, 400, 452, 16) in logical pixels, saved
   lens光学.json at revision 1 and retained 39.263 µm RMS. X11
   saved Étalon光学.json. No physical keyboard was exercised.

47. U59 reproduced the queued label write with a Unicode filename.
   An independent reviewer exercised both input orders, cell drafts,
   modal input and label drags. On Linux, Copy with an empty selection
   preserved a sentinel. Cut emptied the beam and path fields. Pasting
   the path back and saving reproduced the entire original singlet.
   The workbench passed 139 tests in debug and release, with two
   opt-in tests skipped, plus both Wayland scales, X11 Pinyin and
   the nine-frame Linux control. See the focused commands in the
   [path guide](docs/path-entry.md#u59-copy-and-cut).
   During integration both X11 path and beam replays passed again,
   including overfill, history, rejection of an unsafe paste and
   recovery of an interrupted draft. The two builds used for the
   offline U60 test matched the recorded SHA-256 digests.

48. U60 installed two different debug builds in a clean Debian 13.8
   amd64 container without networking or a compiler. The three user
   launches saved the same 48.62540776710226 mm detector gap. After
   purge all three projects and an unrelated file retained their
   hashes. The unprivileged pilot passed as well. Four portable
   controls passed with ordinary and optimized Python, and independent
   review exercised 30 inventory and status mutations. The local
   daemon needs network access to prepare its public package cache.
   Hosted CI runs only the portable controls and prefix test. Physical
   desktop launch and redistribution approval remain open.
   The integration replay rebuilt both U58 and U59 workbenches.
   Both executable digests and both root-owned package digests
   matched the original evidence. The first offline run filled
   temporary storage during unpacking. After clearing build caches
   the same test with 3.3 GiB free verified all three saved hashes
   and preservation of an unrelated file. The prefix pilot passed.

49. W06 passed all five focused tests on Python 3.12.14 and 3.13.5.
   Both produced the same JSON. A separate 160-digit disk-moment
   calculation checked 1,025 radii, and an overlap series checked
   1,081 frequencies. The maximum absolute discrepancies were below
   1.4 × 10⁻¹⁵ for the signed amplitude, peak-relative intensity,
   encircled fraction and MTF. The tests detected 16 independent
   deliberate errors. The first dark radius is 2.4393398 µm with
   83.77849% of energy inside. These are ideal paraxial values for
   the specified 10 mm disk, 50 mm image distance, 500 nm vacuum
   wavelength and index 1.25.
   Independent integration over a Cartesian disk and a radial
   integral at 86 digits confirmed the 2.05798794 µm half-maximum
   diameter and 0.83778487 enclosed fraction at the first dark
   ring. At half the 500 cycles/mm cutoff, the overlap gives
   0.39100222. Contrast stays positive immediately below cutoff.

50. U61–U64 passed independent review. For U61 the old input sequence
   failed in eight of 16 frame partitions. All 16 passed after the fix.
   Independent native Linux trials covered 21 scenarios and 34 saved
   model checks. Undo and redo each step separately. A zero radius
   followed immediately by Tab and 60 keeps the invalid zero draft.
   Repeat a file or beam shortcut issued in the same frame as typing.
   For U62, a 510 × 570 window reached ray 2047 and S200 from the
   keyboard and allowed Tab to exit. Interior Tab still visits each row.
   U63 preserved conflict, failure and recovery messages on editing.
   The integrated workbench passed 146 tests in both profiles with two
   optional tests skipped, the nine-frame Linux control and a 63-frame
   X11 walkthrough. The focused rapid test also checked the intermediate
   redo and absence of stale save text. A dialog disappeared mid-read
   on Sway at 2×. After U64, five portable controls, 36 independent
   checks, X11 Pinyin and Sway at both scales passed. AT-SPI can still
   print cache warnings. Native Mac checks remain separate.
   During integration the focused X11 test confirmed separate 55 mm
   and 6 mm values, both intermediate history states and the invalid
   draft. In a 510 × 570 window, activating the last list item with
   the keyboard reached detector ray 2047, S200 on the long lens and
   rejected ray 2047. Tab left each list, Shift+Tab returned and Home
   reached its first entry. The five snapshot controls passed. Keep
   the warning about files saved by versions that joined the digits.

51. The Metal job on `1a68997` used the Apple Paravirtual device.
   The transcript checker and an independent review confirmed eight
   rows, 140 chunks and 2,236,928 launches. All 2,236,916 definite
   device statuses agreed with the scalar CPU. The shader deferred
   12 rays near an aperture in the largest three-doublet batch.
   All final IDs and statuses matched in order. The largest point
   displacement was 0.006850957 µm in that batch. No physical GPU
   performance or broader accuracy qualification follows from this run.
   The integration replay verified the transcript, a fresh software
   Vulkan sweep and four no-adapter cases. G06 (#195) in #196
   adds separate evidence for the individual guarded launches. At
   `4712249`, six jobs passed. The [new Metal replay](https://github.com/david-hoffman/meridian-optics/actions/runs/50607207859/job/156155144364)
   and [Linux replay](https://github.com/david-hoffman/meridian-optics/actions/runs/50607207859/job/156155144559)
   deferred the same 12 IDs at S10. Both CPU runs transmitted six
   and clipped six. The CPU hit for ID 1036441 differed by at most
   8.68 × 10⁻¹⁹ m per coordinate between hosts. The printed positions
   for the other 11 matched. Keep G02 open for physical devices and
   leave automatic routing disabled.

52. U65 passed eight preparation, eight audit and two stock notice
   tests. Independent review compared all 221 third-party inventory
   records with U49. The only change was the verified misc record.
   All 3,211 single-byte mutations of three compiler dependency files
   failed as intended. The clean, offline Debian amd64 release used
   the application at `3c2b250`. All 146 ordinary workbench tests
   passed. Two optional tests were skipped. X11 and Sway at both
   scales retained Pinyin, clipboard, accessibility and the saved
   model. See [the private build](docs/kde-blur.md#u65--check-the-remaining-decoration-client)
   for hashes and the scope of the evidence. No installation or
   distribution decision follows from this experiment.
   On integration the unstripped executable again matched the
   documented hash. The audit found Wayland, X11 and AccessKit,
   with no Plasma, KWin blur or KDE server-decoration markers.
   The private X11 replay preserved separate cells and history.

53. U65 passed the 63-capture X11 check on its private release.
   For U66–U68 the workbench at `647ef9b` passed 164 enabled tests
   in debug and release, with two optional tests skipped. Clippy,
   format and notice checks passed. Eleven independent Linux trials
   compared saved lenses, including five one-step undo checks. The
   full X11 run captured 64 frames. The Linux control captured nine.
   XIM passed at both window sizes. Native Sway preserved 51 through
   both preedits and restored it after Undo. The radius rectangle
   stayed fixed within each run, at 430 × 16 logical pixels at 1×
   and 430 × 17 at 2×. The test waits for editor focus and the Fcitx
   cursor update before typing. It samples settled recovery files.
   Unobserved intermediate writes and physical hardware remain outside
   this test. The independent reviewer checked both focus paths and
   eight trace mutations. Workspace checks passed with 178 release
   tests, 51 Python tests, 13,006 rays, 45,062 hits and the interactive
   board at 1366 and 390 pixels.
   The Linux integration run used the optimized workbench and
   checked saved files after Backspace then New. Dismissing File
   preserved the invalid zero draft, its error and Unsaved. Both
   Wayland densities also preserved 51 through provisional input.

54. U69 passed nine Linux audit checks, eight preparation checks, two
   stock notice tests and ten packaging controls. The ten also passed
   under optimized Python. Independent review caught a separate host
   license input and verified the new hash check. The prepared build with
   `647ef9b` application sources passed all 164 ordinary release tests.
   Both package modes passed install, upgrade, rollback and purge with
   matching 48.62540776710226 mm detector gaps under X11. The container
   trial ran offline with no mounts. Repeating both trials with two stock
   debug builds preserved the same projects. Each prepared archive was
   reproduced locally. All 483 references, 220 distinct texts and eight
   recorded file hashes were rechecked. See [the prepared release
   trial](docs/debian-pilot.md#prepared-release-trial). The ordinary
   release gate still rejects redistribution. No production packages
   were generated.
   Integration repeated both private trials. The eight published
   digests matched and all three saved projects survived purge with
   the same hash. Separate physical desktop validation remains open.

55. W07 uses the W05 linear OPD and W06 physical scale. The (+1, −0.5)
   µm displacement puts the phase at −π/2 on the 250 cycles/mm +x
   axis. Integrating the pupil field and the complex overlap for
   seven cases agreed to within 4 × 10⁻¹⁶ in normalized units on
   Debian 13. Python 3.12 and 3.13 produced byte-identical examples.
   Six integration refinements agreed with fourth-order convergence.
   An independent reviewer checked 13 deliberate errors. See the
   [scope and tolerances](docs/tilt-reference.md#accuracy-and-limits).
   This analytic check has no traced-lens or combined-spectrum result.
   A separate high-precision integration checked all 49 complex fields
   and 63 transfer values. The largest absolute differences in
   normalized units were below 3.3 × 10⁻¹⁶ and 2.9 × 10⁻¹⁶ respectively.
   The [symmetry replay](https://github.com/david-hoffman/meridian-optics/issues/145#issuecomment-7884439312)
   matched all 3,600 samples at 225 settings on both Python versions.
   Reversing both slopes mirrored the field and conjugated the OTF.

56. U70 passed four prediction, eight compiler-input and fourteen
   application controls in normal and optimized Python on Debian.
   The synthetic release transcript used seven actual locked source
   archives. One change in each failed as intended. Independent checks
   rejected 51 duplicate owner cases and 22 other input and staging
   faults. The Linux release control confirmed the Cargo package ID
   and default profile shape. These checks cannot replace native
   release records.
   The [hosted Apple Silicon run](https://github.com/david-hoffman/meridian-optics/actions/runs/49776283066/job/153347617121)
   on `9c90bee` matched 146 generated inputs and all eight archives,
   staged the same binary and verified five bundled frames.

57. U72 passed independent review and four regressions that failed
   on the earlier workbench. On Debian, 167 workbench tests passed
   in both profiles. The separate million-ray refocus and clipping
   check passed too. In a 1,048,576-ray X11 trial, cancel after
   inserting a third row and select the first face in the previous
   layout. The earlier build changed the grid to S1. The corrected
   build changed the plotted selection, kept the S3 grid pixels
   identical, blocked Best and completed Retry. All 64 X11 captures,
   nine Linux control frames, workspace tests in both profiles, 55
   Python checks and both board widths passed. Check macOS separately.
   The Linux release replay also checked both cancellation outcomes.
   At 65,536 rays the trace won the race. At 1,048,576 rays the
   cancellation succeeded, Best stayed disabled and Retry completed.
   In a separate [before and after replay](https://github.com/david-hoffman/meridian-optics/issues/149#issuecomment-7884684273),
   clicking the previous front face changed 35,087 grid pixels on
   the earlier build. On the corrected build the same click changed
   1,438 layout pixels and zero of the 52,800 grid pixels.

58. U71 and U73 at `4741dcc` passed 183 workbench checks in both
   profiles and independent review. On Debian, eight isolated X11
   sessions checked 68 combinations of accessible state and file
   contents. Copy before Undo gave the full 6.123456789012345 mm
   value and Copy afterward gave 5. Either Redo shortcut restored
   the full value. The selection survived Save even when keyboard
   focus moved to the frame. Real AT-SPI activation and focus
   produced a 45 mm rear gap and a −57 mm rear radius in separate
   trials. Both restored the original model through Undo and Save.
   Native input can span redraws. Only the in-memory tests force
   all four event splits. Sway at 1× and 2× and X11 Pinyin passed.
   VoiceOver, listening tests and physical devices remain open.

59. U74 passed 187 workbench tests in each profile, strict Clippy,
   66 native X11 captures, the nine-frame Linux control and
   independent review. The workspace checks passed, including 55
   Python tests, 13,006 ray records and both board sizes. Two X11
   trials changed the front radius to 55 mm and inserted a plane.
   With AT-SPI focus on that plane, one and two Undo commands
   followed by Save wrote the complete expected two-surface designs
   at 55 and 50 mm respectively. For ambiguous actions the editor
   asks for Save again, including during a trace failure. After
   clicking Insert, select the highlighted cell before typing.
   Selection alone did not give it native keyboard focus.
   The Linux integration replay repeated the rapid input and
   accessibility workflows against the optimized build. The
   [direct comparison](https://github.com/david-hoffman/meridian-optics/issues/148#issuecomment-7884793400)
   showed that the earlier build saved the previous 6 mm gap.
   The corrected build matched the separate 5 mm Undo file byte
   for byte while Copy retained the original 6 mm. Both [row removal
   trials](https://github.com/david-hoffman/meridian-optics/issues/154#issuecomment-7884839703)
   confirmed focus on the added plane before Undo and compared the
   entire two-surface design on disk after Save.

60. D12 reproduced a transmitted ray in place of Clipped and a
   subnormal radius one step too large. Two independent reviews
   checked the normal-range error bound and integer fallback.
   All 251,745 interval checks passed under Python 3.12 and 3.13.
   A separate review checked 101,768 cases and both directions of
   the six plane and sphere decisions. The 182 workspace tests
   passed in each profile. Four CPU variants agreed on all eight
   G01 workloads. All eight GPU tests and the software Vulkan
   sweep passed with 12 CPU retries among 2,236,928 launches, zero
   status mismatches and a maximum coordinate difference of
   0.009523108 µm. Do not infer hardware performance from these
   results. W08 still needs its own independent checks.
   A separate integer-ratio comparison covered 185,469 additional
   inputs including 10,226 ties. No radius mismatches were found.

61. U75 and U76 passed independent review. All 191 ordinary workbench
   tests passed in debug and release. The X11 run retained 66 native
   captures and passed 71 AT-SPI checks. The nine Linux control frames
   included the long lens and an invalid gap draft. The measured
   compact footer keeps the shown RMS where it fits. A native
   1,048,576-ray trial pinned revision 5 during cancellation and
   retained it through Retry at revision 6. Reviewed frames at
   1280 × 820, 770 × 600 and 510 × 570. An X11 keyboard trial
   reached the new radius entry after Space on Insert and Enter.
   All five successful row commands put the AT-SPI focus on the
   selected cell. Separate tests with no refocus click after Insert
   saved the expected 55 and 50 mm versions after Undo. U78 remains
   open for keyboard Save and cancellation.
   During integration the rapid-entry and AT-SPI trials checked
   the saved designs and that pasted rear values stayed on row 2.

62. W08 independent review found and corrected a near-rim gradient,
   double rounding of a tiny component and false finite results
   at both binary64 range limits. Python 3.12 and 3.13 agree across
   5,448 cases, including 12 earlier false finite results and 12
   nearby resolved controls. The 546 legacy plane and sphere controls
   agree bit for bit. Observed maxima were two ulps in sag and
   2.22×10⁻¹⁶ per normal component. General profiles deliberately
   return Numerical in narrow ambiguity intervals. A separate review
   exercised 23,670 signed radius and domain classifications and
   46,200 near-limit cases. No tracing or file behavior changed.
   The later W09 controls found a 36-ulp sag difference where
   two large terms nearly cancel. Keep that correction and its
   separate fixtures in the integration sequence before W01.

63. U70 on [Apple Silicon](https://github.com/david-hoffman/meridian-optics/actions/runs/49776283066/job/153347617121)
   matched compiler and linker inputs and verified the staged
   executable. Six live rows still refer to dispatch 0.2.0. U77
   prepares a separate unpublished variant. All 40 portable
   checks and the nine-frame Linux control passed. The Linux
   control does not exercise Apple dispatch. Verify the private
   release records, callback, main-thread destruction, run-loop
   exit and all nine frames in the hosted Mac log before closing
   U77. The first Mac run at `2b2edcd` confirmed the private
   link but stopped before the thread checks. Rust 1.90 reproduced
   the incompatible panic strategies with a C-unwind callback on
   Linux. The corrected probe now matches the release dependencies.
   The runner test rejected the old argument. Keep distribution on hold.
   The corrected hosted run passed the main and worker callbacks,
   reentry, bound destruction, explicit run-loop stop and all nine
   frames. The release input check matched 146 files in seven crates.
   The private debug frames do not establish release launch or
   redistribution rights. See #180 and #188 for the later pilots.

64. U78 and U79 passed independent review. Linux X11 and AT-SPI
   confirmed Copy on the original gap, named Save after editing a
   radius to 53 mm and the rear −50 mm cell after activating Save
   or Cancel with Space and Return. Earlier builds left focus on
   the frame. A 1,048,576-ray cancellation and retry kept the
   39.263 µm pin visible inside the 388.281 µm spot. The 16-ray
   test covered coincident rings and Unpin in both appearances.
   The 96-segment closed stroke is centered at the measured radius.
   A small dot means centroid only. Debug and release each passed
   200 tests with two optional checks skipped. The nine-frame
   Linux control also passed. Confirm native CI on the new head.
   The integration run reproduced the [retry image](docs/screenshots/previous-retried.png)
   byte for byte. The older build had no solid gold pixels in
   the central 100 × 93 px. This build showed 82 distributed
   around the pin. Save As on the old build left the frame focused.
   The integrated build restored the 5 mm gap and copied it.
   Space and Return both restored the −50 mm radius after Save
   or Cancel, with no additional click.

65. I17 preserves all inputs except one named outgoing medium in
   a v1.1 imaging project and recompiles every line. Six Rust tests
   exercise the interface, source digest, m/µm/nm bounds, original
   design, fixed detector and study export. Independent Python ray
   construction checked 12,816 more records in the two changed
   designs. A separate 46 and 74 digit decimal calculation checked
   144 distances, including paraxial focal lengths, signed color,
   centroids, RMS radii and best gaps. Maximum CLI discrepancy was
   4.4 × 10⁻¹⁷ m, within the 10⁻¹² m acceptance bound. The singlet
   changes from 35.103 to 731.699 µm weighted RMS and the doublet
   from 27.672 to 801.952 µm. Keep the detector fixed when comparing
   these values. The original examples and glass catalog are unchanged.
   The study selector follows in #173. Keep I05 open for the
   broader independent comparison.

66. I18 passed independent UI review. A successful worker result
   publishes the trial and pins the original together. Cancel or an
   invalid wavelength retains the original. Under X11, the optimized
   build reopened both embedded prescriptions, showing on-axis
   F/d/C radii of 782.604, 700.93 and 667.001 µm for the N-F2
   singlet. The second glass in the doublet changed at S3. Both
   names remained visible at 510 × 570. The UV control preserved
   the 350 nm input and the original 51.125 mm unsaved radius.
   The range message now uses the entered units instead of a
   second unit conversion. Both profiles passed 209 workbench
   tests with two optional skips. The Linux Mac control passed
   nine frames. Check hosted CI on the current head.
   The Linux integration replay exported both glass trials and
   opened each pair from its embedded inputs. For the doublet,
   select +6° and F, replace the glass after S3, export, change
   the selection and reopen. Expect 56.981 and 884.887 µm.
   All four prescriptions and ray tables matched separate CLI
   runs byte for byte, including 25,632 launches. Only the trial
   revision in each summary changed from 1 to 2. Verify the
   edited-lens transfer separately before U03.

67. U80 passed independent numerical review. The 70-digit scalar
   check gives 39.262813 µm on 2,048 hits and 21.840892 µm on 1,392
   hits after reducing the rear semi-diameter to 4 mm. Across both
   designs the two CLI exports agreed on every common area ray.
   The optimized workbench opened the checked study on Linux and
   returned to the unsaved 52.25 mm radius. Negative tests cover
   an overfill hidden by SI rounding, an overflowing exit pupil,
   unresolved rays, a dark field, cancellation, modified samples,
   a later stop, multiple lines, malformed inputs and file aliases.
   The launch and stop versions can round the aggregate flux
   differently. Check the per-line spot and physical rays instead.
   For a second clipping check, set 17 equal-area rings and
   13 azimuths. The separate vector trace at 65 and 105 digits
   brackets the rear aperture of 4 mm at 3.983976352842776 and
   4.154373545965665 mm. It predicts 156 of 221 transmitted rays
   and 23.08904429594558 µm RMS. The optimized workbench showed
   23.089 µm and returned to the unsaved 52.25 mm radius.
   Across 54 copies, all 11,934 area records matched. Use the
   three supported length units, three wavelength units, rear
   semi-diameters of 4 and 10 mm and spectral weights of 7.25,
   10⁻¹⁸ and 10¹⁸. In 20 trials with two different projects
   targeting the same unused path, one complete copy won each
   time. Both source files remained byte-for-byte unchanged.

68. U81 passed independent workflow review. On Linux, File and
   Ctrl + Alt + I both opened the 51.125 mm unsaved radius with
   2,048 detector hits at 13.389 µm RMS. The exported 1.1 design
   included the edit. Reopening left the original file unchanged.
   Undo restored 50 mm. Redo and Save wrote 51.125 mm to the 1.0
   file. A rear stop failed at both widths without moving the stop.
   A separate 1,024 × 1,024 run cancelled during the check, retried
   and returned to the unchanged file. The plot drew 4,096 marks
   and reported 1,048,576 hits. An injected pause before plotting
   verified that the cancelled result cannot publish on retry.
   Both workbench profiles passed 212 tests with two optional skips.
   The Linux control passed nine frames. The workspace passed 205
   Rust tests in each profile and 57 Python tests. Both board sizes
   passed. Next extend the app-local Mac checks to the edited lens
   and glass trial in U82 (#176). Physical input and
   clean installation remain open.
   Repeat the 17 × 13 example from U80 with a 10 mm rear
   semi-diameter. Enter 4000 µm in that cell and study the unsaved
   edit. On Linux the original returned 221 hits at 39.228 µm.
   The edit returned 156 at 23.089 µm with 65 clips, before and
   after reopening. The 243 exported launches and the checked
   prescription matched the separate CLI output byte for byte.
   Undo and Redo switched between the two transmitted counts
   while leaving the source intact. Keep the editable v1.0 lens
   and exported v1.1 study separate.

69. U82 passed independent review. On Linux the standard and private
   Foundation controls each produced eleven frames. A separate
   1024 × 642 run showed both F plots and readouts. The exports
   included the single 1.1 copy, the original comparison and the
   on-axis glass trial. The first check incorrectly assumed field
   zero was on axis. It failed against the rendered field label.
   The source starts at −3° and places 0° second. Match its
   zero-based index 1 in the exported glass pair.
   All five recomputed RMS radii agreed. In disposable copies the
   verifier rejected eight changes to selection, roles, geometry,
   a detector hit and missing or duplicated records. All 40 Apple
   preparation, compiler-input, link and package checks passed on
   Linux. At integration the CLI reproduced all 27,702 launch rows
   across the five prescriptions byte for byte. Independently
   weighting detector hits reproduced the centroids, RMS radii and
   signed y shifts in all 66 metric rows within 10⁻¹² m. Ten of
   eleven Linux frames matched exactly across the two builds.
   Only the fading two-pixel scrollbar varied in the single study,
   including on repeat runs of one binary. The [Apple Silicon
   run](https://github.com/david-hoffman/meridian-optics/actions/runs/50622559609/job/156203254071)
   verified three returns to the unsaved lens, three study exports
   and five RMS radii in each build. The [Linux run](https://github.com/david-hoffman/meridian-optics/actions/runs/50622559609/job/156203254369)
   passed the glass trial including cancellation and reopening.

70. U83 passed independent inventory review. The 142 private package
   identities match stock macOS minus dispatch 0.2.0. Foundation is
   the sole source substitution. Offline Linux runs in two locations
   produced the same 374,937 bytes. The stock notices retained their
   original digest. All 64 audit and packaging tests passed, including
   altered credits, graph drift and substitutions before and after
   rendering. The Linux control verified eleven window frames.
   At integration a separate traversal of the Cargo tree without
   deduplication found 3,471 third-party dependency paths to the
   same 142 packages. All upstream archive hashes matched the stock
   lock. The index’s 271 numbered references covered all 108 texts.
   The standard release check still refused redistribution.
   The [Apple Silicon job](https://github.com/david-hoffman/meridian-optics/actions/runs/50623608243/job/156206538026)
   verified all 146 release inputs and both builds’ eleven frames.
   Prepending the linked private executable’s recorded digest to the
   offline body reproduced the hosted notice digest. Substituting
   the standard executable’s digest failed the comparison.

71. U84 reproduced identical AT-SPI names for the F, d and C charts
   even though their RMS radii differed. After independent review
   each name includes its role, bounded project title, field, spectrum,
   RMS, scale and hit counts. Short combined spectra list the markers.
   The full Linux replay passed with 78 captures. Optimized X11
   runs checked the 51.125 mm edit and the fixed-detector
   glass trial after export and reopening. N-F2 yielded 782.604,
   700.93 and 667.001 µm for F, d and C. The blocked and unresolved
   tests retained distinct reasons. Each workbench profile passed
   214 tests with two optional skips. Both optional tests passed
   separately in release mode. The pinned million-ray clipped resize
   reached 22.519 ms p95 on this shared Linux host. The 11-frame
   control recomputed all five radii. Both workspace profiles passed
   205 tests and the 57 Python checks passed. At integration
   the three focused X11 routes passed 62 AT-SPI assertions
   and produced 42 frames. The former build failed on the names
   of the two on-axis Crown charts. After the fix, 14 observations
   across eight distinct chart names matched the exported glass,
   field, wavelength and hit counts. The largest displayed RMS
   difference was 0.000464 µm or less. The 1280 × 820 comparison
   remained pixel identical. See the [replay](https://github.com/david-hoffman/meridian-optics/issues/181#issuecomment-7886443346)
   and [subsequent Orca check](https://github.com/david-hoffman/meridian-optics/issues/40#issuecomment-7886620848).

72. U85 passed independent review. At ±20 µm, the two-CPU median
   of the 1,048,576-ray clipped resize medians fell from 18.146
   to 11.770 ms over six pairs. The smaller case and single-CPU
   control stayed serial. The 22 pairs retained their respective
   optical results. Single- and two-CPU tests matched marks, meshes,
   offscreen counts, cached frames and nearest picks. The dedicated
   Linux X11 command matched the previous five captures pixel for
   pixel. Ray 4110 remained selectable after resizing. Both profiles
   passed 215 regular workbench tests with two optional skips.
   A separate [46-pair replay](https://github.com/david-hoffman/meridian-optics/issues/183#issuecomment-7886717321)
   included a slower first p95 series at 262,144 rays. With the
   twelve additional pairs retained, the updated build had lower
   p50 in 15 of 16 pairs and lower p95 in 12 of 16 at that size.
   At 1,048,576 rays the median p50 went from 17.703 to 11.705 ms.
   The single-CPU result split evenly. The two builds agreed on
   every optical report. The real window locks at ±30 µm on the
   short axis. The [independent detector calculation](https://github.com/david-hoffman/meridian-optics/issues/184#issuecomment-7886757010)
   confirmed the separate counts expected in U86. Keep U04 open.
   Check both totals after resizing and the single total on Unpin.

73. U86 passed independent review. At 52 mm the original sidebar
   reported 1,346,728 hits outside beside 1,048,576 received. Trace
   details separated the pin from the shown trace. Keep the labels
   distinct even if one count is zero. The first 510 × 570 test
   caught a clipped label. The compact sidebar now groups the RMS
   and its value. Linux X11 and AT-SPI verified the 49.375 and 52 mm
   views, selection of ray 4110, the two counts after resize and
   the single count on Unpin. Both profiles passed 216 ordinary
   workbench tests with two optional skips. The eleven-frame Linux
   control passed.
   At integration the [independent calculation](https://github.com/david-hoffman/meridian-optics/issues/184#issuecomment-7886757010)
   used signed ring heights from 55- and 84-digit Snell solves.
   Every ray reached the detector. At 52 mm the 1280 × 820 window
   showed 1,019,578 outside and 327,150 outside for the pin.
   All twelve paired counts, the single count after Unpin and
   the coordinates of ray 4110 matched the ordinary release build.
   All eight captured frames matched the instrumented window pixel
   for pixel. Both optional tests also passed on Linux.
   Keep U04 open for the complete editor workflow.

74. U87 reproduced the missing launch in the private runner. The
   portable tests initially failed seven checks. They now exercise
   payload substitution, manifest and license changes, a failed
   quit and an unexpected resource. A bundle symlink and a directory
   in place of a license also fail. Independent review confirmed
   the handoff from the link and notice checks. On Debian the seven
   packaging suites passed 47 tests. The private Linux control verified
   eleven frames, three exports and five RMS radii. It skips the
   native release launch. On the [original Apple Silicon run](https://github.com/david-hoffman/meridian-optics/actions/runs/50602810124/job/156141353393)
   at `e77fb9b`, both instances initialized their own recovery
   stores and quit. The private launch digest matched its linked
   executable. Both debug runs verified eleven frames, three
   exports and five RMS radii. Recheck both release identities
   and the notice binding after integration.

   The [later replacement rehearsal](https://github.com/david-hoffman/meridian-optics/issues/207#issuecomment-7886985162)
   at `0ab0ac2` passed three additional launches. The [Linux
   recovery trials](https://github.com/david-hoffman/meridian-optics/issues/209#issuecomment-7887040560)
   compared four saved copies across two build pairs. Keep
   same-version results separate from migration checks.

75. U88 reproduced white dashes crossing Sampled, the y range and
   the 20 µm scale bar. The regression first observed a 400 × 270
   clip instead of the inset 374 × 222 viewport. The fix leaves the
   ring coordinates and ray data unchanged. Independent review and
   217 ordinary workbench tests passed in debug and release. Two
   optional tests were skipped in each. The eleven-frame Linux
   control passed. At 1280 × 820 the selected-ray image changed
   336 pixels in the margins. Across all eight X11 captures no
   interior pixel changed. The 52 mm views including Unpin were
   identical. Ray 4110 and the separate counts still matched.
   The [integration replay](https://github.com/david-hoffman/meridian-optics/issues/189#issuecomment-7887148773)
   checked all eight views at both 1× and 2×. At 2560 × 1640
   the selected-ray image changed 829 margin pixels. All sixteen
   interiors matched, as did the thirteen offscreen counts at
   both scales. Both optional tests also passed on Linux. These
   virtual displays leave physical transitions open under U01.

76. W09 reproduced a loss of 36 ulps in conic sag when the
   fourth-order term almost cancelled the base. Rechecking the
   residual after the first correction reduced the maximum to one
   ulp across 36 new controls. All 5,448 prior probe replies matched
   byte for byte, including the 81 unresolved cancellations. An
   independent rational and 190-digit check of 19,200 additional
   opposing profiles found a peak sag difference of two ulps, down
   from 36. The same 57 cases returned Numerical. All 3,912 separate
   boundary cases retained identical results. Linux passed 206
   ordinary Rust tests per profile, 57 Python tests, ray evidence,
   the board at two widths and the software Vulkan sweep. The
   archived Metal sweep and no-adapter CPU fallback also passed.
   The [paired replay](https://github.com/david-hoffman/meridian-optics/issues/191#issuecomment-7887321832)
   separated twelve changes from 36 ulps to one, twelve unchanged
   one-ulp differences and twelve changes from zero to one.
   A [separate 4,320-profile test](https://github.com/david-hoffman/meridian-optics/issues/211#issuecomment-7887349393)
   in #212 found a worst transverse error of two ulps on both
   platforms. Check it again when integrating that branch.
   Keep the range guards and validate first intersections in W01.

77. U89 uses one private Wayland session per starting density.
   Sway moved the active workspace to the other virtual output
   during the first candidate and back during the second. Check the
   workbench and Fcitx surface logs separately. Independent review
   identified a risk of capture before both frames were submitted.
   The harness now waits for both commits before capture and checks
   the original composition again afterward. It rejects stale, missing,
   replaced and misdirected buffers in the portable tests. Repeat the
   two fixed-scale runs and both `--move` runs serially. All four
   passed with the Linux release binary. The candidate for 光学 used
   328 × 33 and 656 × 66 pixels. Both moves preserved the focused
   path and the original model. Four portable frame checks, five
   snapshot tests and the 217 ordinary release workbench tests passed.
   Keep hardware qualification separate.

78. G06 passed nine device and control tests under llvmpipe and
   SwiftShader. Both returned the same 12 deferred launches on the
   million-ray train and all remaining IDs and statuses matched the
   scalar reference. Six passed and six clipped at S10. The independent
   70- and 100-digit trace differed by at most 3.16 × 10⁻¹⁸ m per
   coordinate. The archived rows matched debug and release. The
   second-surface aperture test separated adjacent binary64 inputs
   that mapped to one binary32 value. Both independent reviews passed.
   The ordinary sweep and four no-adapter fallbacks also passed.
   The probe records retry details only in tests. Keep routing off.

79. U90 passed the wide and compact Linux recovery trials with
   15 captures. The last valid focus was 48.62540776710226 mm.
   AT-SPI reported the row 2 radius entry and the row 2 gap error
   together after returning from Plots. Both interruptions restored
   the complete invalid paste without changing the source. A separate
   frame test preserved the invalid radius and the exact design until
   repair. Removing the focus request in a private negative control
   failed the focused-entry assertion. Independent review and 218
   enabled workbench tests passed in each profile. Two optional tests
   were skipped per profile.

80. U91 exercised the [Xfce panel](docs/debian-pilot.md#u91--launch-from-the-xfce-applications-menu)
   as an ordinary user with a private display and package database.
   The menu, GIO prefix and offline GIO container each reproduced
   the same 48.62540776710226 mm project three times. Every purge
   left the saved files intact. The Science control remained after
   removal. Failure controls reject stale selections and verify
   cleanup using the process handle for the private executable.
   Independent review and 32 package controls passed on Python
   3.12 and 3.13. This covers new panel sessions with the U69
   binaries. A clean desktop, live menu refresh and physical
   keyboard remain separate.

81. U92 repeated [both native file choices](https://github.com/david-hoffman/meridian-optics/issues/29#issuecomment-7885939090)
   through the GTK portal with the private U91 executable and the
   standard optimized build. The separate typed path trial passed. Two
   cancellations preserved Undo and Redo. The saved file restored
   48.62540776710226 mm and the original 49.152542372881356 mm.
   Seven captures showed the five chooser windows and the saved and
   reopened states. Independent review added checks for the expected
   title and the absence of the previous title before moving focus.
   Deliberately cancelling a required Open failed that check. A
   missing or exiting backend, no AT-SPI helper and conflicting
   options also failed. Both standard profiles passed 218 enabled
   workbench tests with two optional skips. The separate [Orca replay](https://github.com/david-hoffman/meridian-optics/issues/40#issuecomment-7885940000)
   verified interruption on Undo and a complete second announcement.
   Listener and VoiceOver checks remain open.

82. U93 checked the event filter in a disposable Rust fixture. Six
   partitions of the two key pairs passed. All 26 incomplete or
   incorrect streams failed to yield a valid pair. The first Linux
   run exposed a test bug when a label overwrote the source path.
   Independent review caught the same error and verified the fix.
   Both Linux controls then passed eleven frames including the last
   row, three study exports and the source preservation check.
   Undo restored 49.152542372881356 mm and 2.463196593810 µm RMS.
   Redo restored 48.93712567890123 mm and 3.768847229153 µm RMS.
   The Linux controls start at egui. Verify both AppKit runs
   separately. Menu routing and physical keyboards remain open.

83. U94 verified the two F-line chart requests on Debian 13 using
   Orca flat review. The first full attempt and two editor runs
   failed the timestamp order check. Keep that check and repeat
   affected captures. The new chart run reported 906 and 916
   active blocks through the virtual sink. The checker rejected
   eight altered copies including a changed measurement,
   a changed role, interrupted playback,
   silence and a short signal. Keep all logs and recordings local.
   The prior U47 captures and a fresh repeat each passed all
   twelve editor checks. In the fresh focus trial Undo stopped
   the detector reading after 54 active blocks. The second
   announcement completed with 288. Independent review passed.
   The test does not establish intelligibility.

84. U95 retains both release links in one process. The standard
   graph and private graph have different notices. Verify both
   payloads before launch and after exit at each step. Also check
   the two adjacent fixture files. Each launch retains U33’s
   independent fresh home requirement. Both builds share version
   0.1.0. Do not infer migration or crash safety from this test.
   Independent review and 53 portable tests passed with Python
   3.12 and 3.13. The tests reject altered payloads, a replaced
   backup, a failed quit and modified or linked project fixtures.
   A failed second rename restored the original fixture. The
   Linux control passed eleven frames. Require the three native
   launches before closing U95.

85. U96 passed independent review. Two Linux pairs used the
   workbench from `0ab0ac2` with the U84 and U86 integration
   builds. Each pair checked all six executable identities through
   Linux procfs. The older build wrote the wide-window checkpoint.
   The current build wrote the compact one. Both readers restored
   the raw rejected paste and the valid 48.62540776710226 mm gap.
   All four copies matched byte for byte. Both same-build
   interruptions also passed. Eight negative controls failed as
   expected, including a duplicate binary and a launcher that
   ran another build. Keep U03 and cross-schema migration open.

86. W10 adds an independent cancellation test to the CPU checks.
   The earlier evaluator failed at case 3986 with a five-ulp
   transverse difference. The W09 evaluator passed all 4,320 cases
   in addition to the 5,484 earlier profiles. The new reference
   agreed with a separate 480-bit calculation on every component
   and retained 80 exactly stationary points at zero sag. Two
   control tests check the closed forms and reject sign loss,
   false zeros and excess rounding error. Both Python 3.12 and
   3.13 passed. No change to production arithmetic.

87. U97 fixes an idle front-radius tooltip that obscured the rear
   cell after returning from a second display. The compositor
   moved the pointer to (640, 410) but the previous hover at
   (180, 230) persisted. The prior build reproduced the stale
   hover in the frame test and on Sway. No wrong edit was observed.
   After the fix the saved frames differed only inside the old
   tooltip at 1× and 2×. Each matched the old cleared frame pixel
   for pixel. Both candidate windows, the saved lens and the
   explicit radius editor matched. The additional click checks
   used a separate virtual pointer. Both workbench profiles passed
   220 tests with two opt-in tests skipped. The Linux control
   checked eleven frames, three exports and five RMS radii.

88. U98 extends the 200-row check after Undo, Redo and Save As.
   The smoke window marks ni hao, clears it, marks guang xue
   and commits 光学. Require the prefix and painted composition
   label at each step. Only a separate Return may save the
   composed filename. Compare the file against the edited copy
   and reopen it. The previous probe failed the new report check.
   Both Linux controls verified eleven frames, five plotted RMS
   radii and all five composition phases at the egui boundary.
   Python 3.12 and 3.13 rejected 17 altered results each. The
   review identified that an empty preedit would skip the Mac
   unmark callback. The helper now requests unmark directly.
   Do not infer a physical keyboard or input method result.

89. U99 uses the upgraded private Debian package in the same
   non-root GIO process as the keyboard save. The installer verified
   both executable identities, their notices and the installed
   inventory without a development toolchain. The new archive
   control first failed because it lacked the one-plane starter.
   With that public fixture, the two-row paste, Undo and Redo
   produced the expected lens. AT-SPI confirmed the 39.263 µm
   baseline alongside 13.108 µm at best focus with 2,048 hits.
   Undo restored the exact initial gap. Save As, a new project
   and Open preserved the design and cleared the pin. The file
   digest survived rollback and purge. With the window focused
   on Xvfb the full editor sequence also passed using only keys.
   The probe checks button and cell focus, including reverse
   traversal to the detector. It stops on ambiguous focus or
   after 32 unsuccessful steps. Keep U05 and U17 open.

90. G07 uses fixed binary64 inputs from the G06 Python generator
   on Linux. Independent builds at two optimization levels matched
   all 72 launch fields, 40 surface fields and 36 archived hit
   coordinates. The debug and optimized Linux comparisons agreed.
   The largest difference from the independent 100-digit trace
   was 3.16 × 10⁻¹⁸ m. Ten Rust tests passed on both llvmpipe and
   SwiftShader. Each full sweep produced 12 CPU retries across
   2,236,928 rays. All four no-adapter cases used the CPU.
   Ten Python tests passed under 3.12 and 3.13. The checker
   rejects missing, repeated, reordered and corrupted records.
   A one-bit change in the mock hit survives the physical tolerance
   and appears in the separate comparison. The old G06 logs
   cannot recover the original inputs. Keep routing disabled.
   All six hosted checks passed at `e1d9de1`. The native launch
   on macOS had x two binary64 steps below Linux for ID 1036441.
   With the same Linux launch the Mac result was bitwise equal.
   Independent review confirmed the archived inputs, matching
   fixed hits and +20.039876 nm margin. The eleventh Python test
   checks the two saved logs separately from live device behavior.

91. W11 first reproduced the polynomial crossing with positive
   axis and rim gaps and two clear adjacent pairs. A narrow stop
   cannot hide the overlap of the outer sheets. The new local CPU
   check bounds the actual difference and its derivative on each
   interval. It withholds approval on insufficient resolution.
   Independent exact minimization and a second factorization
   verified 1,190 cubic gaps, including 207 hidden crossings.
   Both hosts left 404, 142 and 130 unresolved pairs at 0, 8
   and 256 splits respectively. No decision reversed. All 532
   conflict witnesses at the final budget passed exact substitution
   and all 528 clear pairs had positive exact minima. Five Rust
   tests cover additional geometries and failure paths. The
   48 exact touches remained unresolved. The first full run
   exposed a missing nested module in the temporary radius probe.
   Preserving the source layout restored all 251,745 midpoint
   checks. Neither the prescription format nor the product ray
   tracer has changed.

## Resume from a fresh checkout

1. Read [AGENTS.md](AGENTS.md), this file, README, ROADMAP and TRACKER.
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

## Roadmap checkpoint at the same revision

**Current checkpoint** — M0 established the reference. M1 passed its [file workflow](docs/prescriptions.md) on Ubuntu and macOS CI. The [pupil radius check](docs/radius.md) distinguishes adjacent binary64 radii and tests the resulting clipping and grazing decisions. The [weighted spot solver](docs/spot.md) retains faint rays at high contrast and reports unresolved covariance at tiny scales. M2 can [build a singlet from one plane](docs/build-singlet.md) in the [native workbench](prototypes/workbench/README.md) with [paraxial placement](docs/first-order.md), [transactional editing across cells](docs/long-prescription.md#u61--rapid-entry-across-cells), [incident beam control](docs/beam.md), [linked views](docs/linked-views.md#u62--browse-all-trace-records) with keyboard access to rays and surfaces, [version-safe saves](docs/project-versions.md) and [interrupted-session recovery](docs/recovery.md). The [compact recovery test](docs/recovery.md#u90--inspect-plots-with-an-unfinished-edit) restores a pending paste after an interruption in Plots. The [Linux recovery check](docs/recovery.md#u96--recover-in-another-linux-build) also restores a draft in a different build and checks rollback. A new draft [retires the previous save confirmation](docs/long-prescription.md#u63--know-which-values-are-saved). [Previous plots](docs/linked-views.md#u72--inspect-a-previous-trace-safely) stay inspectable during a retrace without changing the edited lens. The [revision labels](docs/linked-views.md#u75--compare-the-shown-and-edited-revisions) identify the displayed gap and pinned result. [Row commands](docs/long-prescription.md#u76--edit-after-a-row-command) and [keyboard saves](docs/long-prescription.md#u78--resume-editing-after-save) return focus to the selected cell. A [gold ring](docs/linked-views.md#u79--read-the-two-rms-radii) keeps the pinned RMS visible over a dense spot. A [checked study copy](docs/project-versions.md#u80--create-a-checked-study-copy) brings a one-line singlet with a first-surface stop into the imaging workspace. [Study this lens](docs/imaging-study.md#study-this-lens) checks the current edit before exporting a separate study. [Changing focus](docs/long-prescription.md#u66-and-u67--keep-a-draft-while-changing-focus) preserves pending edits. [Provisional input](docs/ime.md#u68--compose-a-prescription-value) stays out of the recovery file. [Undo and Copy](docs/long-prescription.md#u71-and-u73--undo-before-saving) keep their order before Save. [Accessible selection](docs/long-prescription.md#select-a-cell-through-accessibility) directs paste to the confirmed cell. A [million-ray trial](docs/foreground.md) exercised cancellation and retry. The [worker](docs/worker.md) prepares dense results in the background. The [clipped spot check](docs/dense-plots.md) preserved launch IDs across resizes. Two [clipped spot layers](docs/dense-plots.md#u85--preparing-two-clipped-layers) can prepare their marks concurrently on CPU. The [offscreen counts](docs/linked-views.md#u86--which-hits-are-outside-the-view) distinguish the two traces at a locked scale. Both [RMS outlines](docs/linked-views.md#u88--rms-circles-at-a-locked-scale) stay clear of the scale bar and labels. Dense plots can still exceed one frame. The [Linux input test](docs/ime.md) passed with Noto installed. [Wayland composition](docs/path-entry.md#u57-and-u58--pinyin-on-wayland) keeps the field fixed during Pinyin input at 1× and 2×. The [live display test](docs/path-entry.md#u89--change-displays-while-composing) follows the candidate list and the path field as they move between the two scales. [After the move](docs/path-entry.md#u97--hover-after-a-display-change), the previous cell’s tooltip clears so both rows are readable. [Copy and Cut](docs/path-entry.md#u59-copy-and-cut) keep the selected input after a click on a heading. [Typed file paths](docs/path-entry.md) keep input-method candidates and undo history local to each dialog. [Dialog errors and selection](docs/path-entry.md#u52-error-and-selection-contrast) retain their contrast across appearance changes. The Linux [screen-reader deadlock](docs/accessibility-lock.md) has a tested fix. [Orca playback](docs/screen-reader.md#u47--orca-speech-through-a-private-virtual-output) passed on a private virtual output. The [compact editor](docs/long-prescription.md#compact-windows) shows both singlet rows at 770 × 600 and keeps selection in a 200-surface project. Selecting a [surface name](docs/long-prescription.md#u54-and-u56--editing-by-surface-name) keeps keyboard focus in the active column. The [long-lens window check](docs/long-prescription.md#u53-integrated-window-check) verified the last gap and worker results through undo and redo on Linux and hosted macOS. A [clean Debian container](docs/debian-pilot.md#u60--clean-debian-13-runtime) installed the private pilot offline and retained three projects through upgrade, rollback and removal. A private [Apple Silicon bundle](docs/macos-local-install.md) launched on hosted macOS. The [desktop notice check](docs/workbench-licenses.md) verifies the Wayland sources. An [Apple binding inventory](docs/apple-bindings.md#u51--predict-generated-source-inputs) matched 146 compiler inputs on Apple Silicon. The Intel prediction awaits a native build. The [release input check](docs/apple-bindings.md#u70--match-release-inputs-to-the-private-application) matched all seven binding archives to the same staged Apple executable. A [private Foundation build](docs/dispatch-updates.md#u77--private-foundation-build) verified main-thread callbacks and nine native frames on Apple Silicon without the older dispatch crate. The [private notice check](docs/workbench-licenses.md#u83--private-apple-silicon-notices) accounts for the 142 dependencies selected with the Foundation patch. The [private launch test](docs/dispatch-updates.md#hosted-release-check) verified the same release and notices through normal quit on Apple Silicon. The [private Mac pilot](docs/apple-bindings.md#u55--interpret-the-private-release-link) matched eight release archives and found six live rows attributed to dispatch 0.2.0. A [private Linux build](docs/kde-blur.md#u65--check-the-remaining-decoration-client) omits the unused KDE blur and server-decoration clients and preserves Pinyin and clipboard input on X11 and Sway. Both [Debian pilots](docs/debian-pilot.md#u69--install-the-private-linux-builds-with-matching-notices) verified notices matched to each executable through upgrade and rollback. In the [installed editor](docs/installed-singlet.md) the keyboard-only test built a singlet, pinned the original spot, refocused and reopened the saved design in the offline container. The [Xfce trial](docs/debian-pilot.md#u91--launch-from-the-xfce-applications-menu) reopened the focused singlet through the Applications menu. The [GTK chooser test](docs/path-entry.md#u92--native-gtk-dialogs) verifies cancellation, history and both project files through the native Linux portal. The [Mac history test](prototypes/workbench/macos/README.md#u93--appkit-history-shortcuts) checks shortcut translation on row 200. The [text client test](prototypes/workbench/macos/README.md#u98--compose-a-path-on-the-mac) follows a Unicode filename from marked text through Save As and reopen. [Orca flat review](docs/screen-reader.md#u94--hear-both-f-line-charts-with-orca) reaches both F-line plots. The [local Mac replacement trial](docs/macos-local-install.md#u95--replace-and-restore-a-local-mac-build) compares both builds at the same application path. Redistribution review, human listening tests, physical Mac input and clean-machine installers remain open. The [M3 optical comparison](docs/comparison.md) runs offline. The [imaging worker](docs/worker.md#imaging-comparisons) can interrupt large fits and suppress superseded results. The [glass selector](docs/imaging-study.md#try-another-glass) compares a [single change](docs/glass.md#i17--try-a-different-glass-at-one-surface) with geometry, detector and sampling fixed. The [native study](docs/imaging-study.md) compares two spectral projects on shared axes and reports signed color shifts. The project library [compares sampling inputs](docs/imaging.md#matching-two-projects) before linking studies. The [window test](prototypes/workbench/macos/README.md#u82--verify-three-study-exports) checks three exports and returns to the same unsaved lens. Each [accessible chart name](docs/imaging-study.md#read-the-chart-with-assistive-technology) identifies the field, spectrum, RMS radius and sampling. The [desktop export](docs/imaging-study.md#export-a-comparison) saves complete [inputs, selection and reports](docs/study-export.md) for one design or a compatible pair. Reopening [one study.json](docs/imaging-study.md#reopen-a-study) retraces both designs and restores the field and spectrum. The [versioned ray comparison](docs/trace-evidence.md) covers 13,006 targets and 45,062 surface hits. The release validation and installation gates remain open. M4 has [analytic conic and polynomial references](docs/conics.md) for normal direction, first intersection and clearance. The [local CPU evaluator](docs/conics.md#w08--local-cpu-profile) returns signed sag and unit normals, including horizontal normals at a finite rim. The [cancellation check](docs/conics.md#w09--opposing-sag-terms) covers nearly equal and opposite conic and fourth-order sag. The [stationary sag test](docs/conics.md#w10--stationary-sag) checks the tiny residuals left when fourth- and sixth-order terms cancel both sag and slope. The [clearance check](docs/conics.md#w11--clearance-over-the-full-aperture) tests every overlapping pair and rejects unresolved gaps. A [planar pupil example](docs/wavefront-reference.md) verifies signed phase and the first four disk modes. A [clear pupil](docs/diffraction-reference.md) gives a 2.43934 µm first dark radius and a 500 cycles/mm incoherent cutoff under the stated ideal conditions. A [tilted pupil](docs/tilt-reference.md) checks image orientation and signed transfer phase. The tracer still accepts only planes and spheres. G01 measured [CPU latency and parity](docs/benchmarks.md). G02 passed [software Vulkan checks](prototypes/gpu/README.md) and awaits physical hardware. The [hosted Metal check](prototypes/gpu/README.md#g05-hosted-metal-results) matched all eight cases on a virtual device with 12 CPU retries. An [independent retry check](prototypes/gpu/README.md#g06-replay-of-guarded-launches) confirmed six transmissions and six clips in a separate software Vulkan run. The [fixed ray comparison](prototypes/gpu/README.md#g07-fixed-launch-comparison) records all input bits for the 12 CPU replays. See [current evidence](DEVELOPMENT_STATE.md). M2 is the first desktop alpha, M3 the first imaging beta. M4–M6 build toward a supported 1.0. Only measured device evidence can qualify GPU previews. CPU-only operation remains supported. Research beyond 1.0 has no delivery commitment.
