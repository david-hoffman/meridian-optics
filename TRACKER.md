# Work tracker

One row per independently verifiable outcome. Status is **Done**, **Active**, **Open**, **Blocked** or **Parked**. An open task is ready when all prerequisites are done. IDs are permanent. Use one uppercase ASCII letter and two digits through 99, then three digits from 100 through 999. Prerequisites are comma-separated or a dash. The last column holds a check, evidence or blocking reason. Run `make preview` after changes. The [roadmap](ROADMAP.md) defines release gates.

| ID | Track | State | Requires | Deliverable | Acceptance or evidence |
| --- | --- | --- | --- | --- | --- |
| F01 | M0 | Done | - | Local project foundation | Main branch, MIT license, Rust workspace, checked task graph and two-OS CI definition. |
| F02 | M0 | Done | F01 | CPU reference trace | meridian-core tests cover the singlet, a plane and failed rays. See docs/optics.md for conventions. |
| F03 | M0 | Done | F02 | Interactive focus experiment | CLI and Meridian.html project the same sampled rays. Compare paraxial and minimum RMS results. |
| F04 | M0 | Done | F03 | Three-digit task IDs | Search and Ready passed the transition from 99 to 100 at 390 and 1366 px. IDs through 999 retain the same graph checks. #223. |
| F05 | M0 | Done | F04 | Current handoff | Archived the previous handoff and roadmap checkpoint. Verified local links and unchanged milestone exit tests. #227. |
| F06 | M0 | Done | F01 | Developer checks | Six hook tests, Ruff linting, a test triage skill and a paired comparison of 234 tests. See docs/development.md. #251. |
| F07 | M0 | Done | F06 | README progress | Six tests cover M0–M6 gates, tracker counts and alternative text. CI checks both outputs. #256. |
| F08 | M0 | Done | F04,F07,U100 | Offline browser workflows | Playwright exercised three pages at two widths. Seven negative controls failed as expected. See docs/development.md. #319. |
| F09 | M0 | Done | F08 | Standalone local files | The offline browser reloaded the focus bookmark, compared actual JSON files and caught five isolated faults. See docs/development.md. #326. |
| F10 | M0 | Done | F09 | Mac offline keyboard check | Headless Chromium on macOS selected Paraxial by typing p. All six cases passed with the same detector and spot checks. See docs/development.md. |
| F11 | M0 | Done | F07,P06 | Design Studio README | Linux X11 release captures show the same refocused triplet in 3D, Spots and Diffraction. The saved file reproduced the 8° selection and 2.615 µm weighted RMS. |
| D01 | M1 | Done | F03 | Prescription v1 | examples/singlet.json round-trips with units, weights, IDs, object, stop and sensor. meridian-project tests reject bad versions and identify row and field. #1. |
| D02 | M1 | Done | D01 | Compile a design | Design retains IDs and revision. Compiled SI surfaces and mixed-ray results equal the built-in fixture in prescription.rs. #1. |
| D07 | M1 | Done | F02 | Sphere tangencies | 200 signed axial ties plus adjacent floats, oblique tangent and near-plane controls pass. See docs/batch.md. #7. |
| D03 | M1 | Done | D02,D07 | Batch diagnostics | CPU batches preserve arbitrary forward launches and ordered optional hits. CSV and JSON compared against seven independent cases. #2. |
| D04 | M1 | Done | D03 | First-order analysis | Matrix tests cover signed EFL, BFL, principal planes, f-number, afocal and immersed designs. See docs/first-order.md. #3. |
| D08 | M1 | Done | D03 | Rotational symmetry on a pupil rim | Disk tests preserve the exact sampled radius across all azimuths. A 0.9375 mm rim and its adjacent interior float distinguish full annuli. #9. |
| D05 | M1 | Done | D03,D08 | General spot and refocus | Weighted 2D centroid, flux, RMS, valid best gap, convergence, complete loss and a minimum inside glass checked. See docs/validation.md. #3. |
| D09 | M1 | Done | D08 | Cross-platform pupil generation | Shared compensated radius at 635d739 passes Ubuntu and macOS CI, including the original singlet export and strict rim tests. #12. |
| D10 | M1 | Done | D05 | Centroid with dominant weights | Retain faint rays in detector moments at high contrast. Signed cancellation and constant-axis checks in docs/spot.md. #74. |
| D11 | M1 | Done | D05 | Underflow in best focus | Unresolved products report Numerical. Sparse tiny RMS agrees within one binary64 step on 24 cases. See docs/spot.md. #75. |
| D12 | M1 | Done | D08,D09 | Radius rounding at midpoints | 251,745 exact rounding checks and plane and sphere decisions passed. See docs/radius.md. #160. |
| D06 | M1 | Done | D04,D05,D09 | Reproduction command | PR #11 passed both OSes at 635d739. The CLI analyzes and reopens a singlet, preserves full bundles and rejects a bad radius. #4. |
| U06 | M2 | Done | D01 | Linux X11 grid | The 200-row prototype passed keyboard, pointer, clipboard, dead keys and focused-cell AT-SPI at 1× and 2×. See prototypes/grid. #5. |
| U07 | M2 | Done | D01 | Linux Wayland grid | Native Sway without XWayland passed clipboard, virtual keyboard, pointer, focus, rollback and live scaling. See prototypes/grid. #5. |
| U08 | M2 | Done | U06 | Clean X11 runtime | Ubuntu CI passed 1× and 2× X11 smoke tests at bb1af00 after adding libxkbcommon-x11-0. Keep it in Linux packaging. #15. |
| U01 | M2 | Done | D01,U06,U07 | Desktop toolkit approved | Owner approved Rust with egui/eframe after the M4 walkthrough, X11 and native Wayland trials. Physical Linux testing remains deferred. #5, #414. |
| U14 | M2 | Done | D02 | Exact mixed-unit editing | One decimal conversion preserves equivalent units, one-ULP changes and history. Independent check across 991 triplets. #24. |
| U09 | M2 | Done | D02,U14 | Prescription transactions | Tested atomic TSV, units, structural edits, invalid drafts, focus previews and bounded undo and redo. See docs/editing.md. #18. |
| U10 | M2 | Done | U06 | Native macOS frames | Inspected four arm64 frames at 1× with 200-row app-local editing and window resize in PR #25. Physical input still open under U01. #19. |
| U11 | M2 | Done | D02 | Atomic project files | Exclusive Save As, guarded replacement, standalone recovery and interrupted writes passed Linux checks. See docs/storage.md. #20. |
| U12 | M2 | Done | D06 | Latest analysis worker | Eight worker tests cover stale completion, cancellation, one pending request, focus-only reuse and shutdown. See docs/worker.md. #21. |
| U13 | M2 | Done | D06 | Linked optical views | Signed sag, calibrated views, clipped endpoints and selection checked against 19,957 independent rays. See docs/linked-views.md. #23. |
| U15 | M2 | Done | U12 | Responsive cancellation | Pupil, fit and projection passes check every 4,096 samples or sooner. Pre-change bits and focus cache survive interrupt and retry tests. #28. |
| U16 | M2 | Done | U11 | File dialogs | GTK and AppKit Save As, Open, cancellation and typed paths passed. Checked file text and Undo on the Mac. See docs/mac-m2-session.md and docs/path-entry.md. #29. |
| U145 | M2 | Done | U65,U119 | Nested KWin comparison | Stock and U65 clients matched focused spots and saved files on native Wayland under nested KWin. See docs/kde-blur.md. #376. |
| U18 | M2 | Done | U09,U11,U12,U15 | Integrated desktop evaluation | Linux editing, clipping, saves and reopening passed. Five hosted Mac frames checked focus, undo, dark and narrow views. #34. |
| U19 | M2 | Done | U09 | First paint precision | Opening the full-precision example leaves revision 1 and no undo entry. Tests cover first render, repeated frames, undo and reopen. #35. |
| U20 | M2 | Done | U12 | Through-focus RMS | 13,247 projections agree within 0.000000000021 µm with an independent high-precision pair calculation. See docs/focus-curve.md. #36. |
| U21 | M2 | Done | U09 | Detector drag cancellation | Escape, focus loss, shortcuts during a drag and hiding the chart during a resize preserve the original revision. #38. |
| U22 | M2 | Done | U06 | Candidate input | Fcitx 5 XIM Pinyin selection and cancellation passed in the grid on Linux X11. See docs/ime.md. #39. |
| U127 | M2 | Done | U117,U121 | Focus the safe choice | Keep editing preserved a live draft. Orca read each pending action and both choices. See docs/screen-reader.md. #299. |
| U136 | M2 | Done | U64,U86 | Removed accessibility nodes | Interrupted role lookup discarded partial labels and focus. Fresh X11 reads passed while other errors still failed. See docs/path-entry.md. #333. |
| U24 | M2 | Done | U06 | Font fallback | Local font fallback restored both Han characters. Checked missing files and both UI families. See docs/ime.md. #41. |
| U25 | M2 | Done | U11 | Recovery journal | Linux crash and restart restored the valid model and rejected paste into an unsaved copy. See docs/recovery.md. #43. |
| U26 | M2 | Done | U12,U13,U15 | Dense workbench | Bounded marks retain real IDs. A million-ray run measured 42 ms Cancel and 848 ms Retry. See docs/foreground.md. #44. |
| U27 | M2 | Done | U12 | Edit frame consistency | Synchronize UI before presenting an edit. No stale status seen in repeated loaded runs at 16,384 to 1,048,576 rays. #45. |
| U28 | M2 | Done | U10 | Hosted Mac resize | Hosted Mac captured and verified all five frames including 770 × 600 in PR #42. #46. |
| U29 | M2 | Done | U27 | Sustained preview | Single-pass drags preserve target, thumb and plot revision. Linux X11 verified 140 sustained moves. See docs/dense-plots.md. #48. |
| U30 | M2 | Done | U06 | Keyboard startup stall | A queued redraw exposed a recursive read. The corrected adapter passed forced contention and native Orca input. See docs/accessibility-lock.md. #49. |
| U31 | M2 | Done | U11 | Project version integrity | Both cross-version saves fail without touching originals. Five CLI results agree with the independent pupil calculation. See docs/project-versions.md. #50. |
| U32 | M2 | Done | U18 | Linux local installation | Debian private install, launch, upgrade, rollback and purge preserved three project files. See docs/debian-pilot.md. #52. |
| U33 | M2 | Done | U18 | macOS local application | Apple Silicon LaunchServices opened and quit a private release app. Five bundled probe frames passed in PR #60. #53. |
| U34 | M2 | Done | U26,U29 | First frame and resize | Prepare the detector table and focus fit in the latest-only worker. A million-ray result took 0.002 ms to collect. See docs/dense-plots.md. #56. |
| U35 | M2 | Done | U18 | Idle and wake-up | Unchanged Linux X11 view used 0.016% of one CPU. A focused field used 25% under software rendering. See docs/idle.md. #58. |
| U36 | M2 | Done | U18 | Long prescriptions | 200 surfaces, last-row editing, resizing and exact saves passed X11 at both scales. See docs/long-prescription.md. #59. |
| U37 | M2 | Done | U34 | Dense clipped plots | Bounds on 16-hit groups preserved 6,900,744 marks in 170 scan comparisons. See docs/dense-plots.md for time and memory costs. #61. |
| U38 | M2 | Done | U35 | Idle text editing | Steady caret matched 14 original visible states. Focused editing used below 0.04% in paired Linux tests. See docs/idle.md. #62. |
| U39 | M2 | Done | U09,U18,U31 | Incident beam diameter | Changing 10 to 25 mm passed 1,312 of 2,048 rays. X11 verified units, history, Pinyin and restored pending input. See docs/beam.md. #63. |
| U40 | M2 | Done | U09,U11,U18 | New optical project | Built a singlet from a plane in air. Saved file reproduced 2,048 rays and 4,096 interactions. See docs/build-singlet.md. #66. |
| U41 | M2 | Done | U18,U40,D04 | Paraxial detector placement | Independent conjugates verify signed BFL, immersion and rim contact. Keyboard, pointer and exact undo covered. See docs/first-order.md. #68. |
| U42 | M2 | Done | U18 | Wayland source notices | Check both server decoration sources, blur, LGPL text and locked target features. Distribution review remains open under U17. See docs/kde-blur.md. #69. |
| U43 | M2 | Done | U36,U40 | Compact prescription | Both rows visible at 770 × 600. Plots to Lens restores keyboard editing and the full-precision gap. See docs/long-prescription.md. #71. |
| U44 | M2 | Done | U13 | Link a failed ray to its surface | Failed layout segments link to the first rejecting surface. A changed failure clears the stale ray. See docs/linked-views.md. #82. |
| U45 | M2 | Done | U13 | Rejected rays by keyboard | X11 reached ID 2047 with End and Enter. Focus, activation and file dialogs tested separately. See docs/linked-views.md. #83. |
| U46 | M2 | Done | U09,U43 | Rapid prescription clicks | Double-click editing requires the same cell and revision. Insert then a quick radius click copies the value without entering an edit. #84. |
| U47 | M2 | Done | U30 | Synthesized feedback | Eight private Orca sessions verified radius errors, Escape, focus and interruptions. See docs/screen-reader.md. #85. |
| U48 | M2 | Done | U08 | Linux CI package sources | Ubuntu 24.04 grid, workbench and GPU jobs passed with distribution sources only on PR #89. #90. |
| U49 | M2 | Done | U42 | Linux build without the blur client | Isolated offline build passed X11, native Sway, protocol, source and notice checks. The distribution hold remains. See docs/kde-blur.md. #91. |
| U50 | M2 | Done | U11 | Confirm file paths | Typed paths passed undo isolation, candidate and multiline rejection, cancellation and retry. See docs/path-entry.md. #97. |
| U51 | M2 | Done | U06 | Audit Apple bindings | Apple Silicon CI matched 146 generated compiler inputs in seven crates. Intel prediction only. See docs/apple-bindings.md. #104. |
| U52 | M2 | Done | U50,I14 | Error and selection contrast | Both themes exceed 4.5:1 for shared errors and path selection after a system theme change. See docs/path-entry.md. #111. |
| U53 | M2 | Done | U10,U36,U43 | Row 200 on macOS | Hosted Mac passed the ninth frame at 770 × 600, both gap references, undo, redo and Save As. See docs/long-prescription.md. #113. |
| U54 | M2 | Done | U36,U46 | Surface name keyboard focus | Verified exact copies, draft focus and navigation through row 200 on X11 at three sizes. See docs/long-prescription.md. #114. |
| U55 | M2 | Done | U33 | Linked Apple inputs | Verified eight release archives on Apple Silicon. Six live dispatch 0.2.0 rows. Rights review pending. See docs/apple-bindings.md. #117. |
| U56 | M2 | Done | U36,U46 | Rapid edits on a new surface | Checked ordered input, ambiguous clicks, signed radius, exact models and undo on X11. See docs/long-prescription.md. #118. |
| U57 | M2 | Done | U07,U22,U24,U50 | Wayland composition | Fcitx cancellation, committed Unicode, clipboard and saved model verified on Sway at 1× and 2×. See docs/path-entry.md. #121. |
| U58 | M2 | Done | U50 | Composition visibility | Stable input rectangle and visible preedit at both scales. Full text in the accessibility tree. See docs/path-entry.md. #123. |
| U59 | M2 | Done | U46,U50 | Clipboard ownership | A focused path, beam or cell draft takes priority over stale label text. Verified Copy and Cut. See docs/path-entry.md. #125. |
| U60 | M2 | Done | U32 | Clean Debian runtime | Checked libraries before adding harness tools. Offline install, upgrade, rollback and purge preserved all three project digests. See docs/debian-pilot.md. #127. |
| U61 | M2 | Done | U56,U59 | Rapid multi-cell editing | 55 mm and 6 mm survive all 16 input partitions. Checked saved values, invalid drafts and separate history. See docs/long-prescription.md. #131. |
| U62 | M2 | Done | U29,U34 | Navigate hidden records | Reached detector ray 2047 and layout surface 200 by keyboard on Linux. Focus and selection checked separately. See docs/linked-views.md. #132. |
| U63 | M2 | Done | U18,U61 | Save confirmation lifetime | Unsaved drafts retire the prior success message. File, conflict and recovery warnings persist. See docs/long-prescription.md. #135. |
| U64 | M2 | Done | U57 | Complete accessibility snapshots | Discard interrupted AT-SPI reads. Keep all focus and label assertions. Two Sway scales and X11 Pinyin passed. See docs/path-entry.md. #136. |
| U65 | M2 | Done | U42,U49 | Private Linux protocol inputs | Excluded two unused KDE clients in a private build. Verified source, compiler records, notices, ELF, Pinyin and clipboard. See docs/kde-blur.md. #137. |
| U66 | M2 | Done | U61 | Draft before toolbar commands | Verified saved radii and undo after typing, paste and deletion before Open and New. See docs/long-prescription.md. #139. |
| U67 | M2 | Done | U61 | Scope draft commands to focus | File, Trace details and plot focus preserve valid drafts and rejected zero. See docs/long-prescription.md. #141. |
| U68 | M2 | Done | U22,U61 | Keep composition provisional | Wayland at both scales kept Pinyin candidates out of recovery until accepted. Tested cancellation and local undo. See docs/ime.md. #142. |
| U69 | M2 | Done | U60,U65 | Private Linux package notices | Prefix and clean Debian installs verified both release notice files through rollback. Purge preserved projects. See docs/debian-pilot.md. #143. |
| U70 | M2 | Done | U51,U55 | Release compiler inputs | Apple Silicon verified 146 generated inputs and eight archives on one release link and matched the staged binary. See docs/apple-bindings.md. #146. |
| U71 | M2 | Done | U66 | History before Save | Queued Copy, Undo, Redo and Save preserve event order. Eight independent Linux sessions verified clipboard, history and disk. #148. |
| U72 | M2 | Done | U44 | Stale plot interaction | Only matching revisions exchange selections. Tested cancellation, a detector press across retrace and compact Undo. See docs/linked-views.md. #149. |
| U73 | M2 | Done | U67 | Accessible focus before paste | Verify the target before paste. Tested all four frame splits, real AT-SPI actions, cell focus, saved values and Undo. #150. |
| U74 | M2 | Done | U71,U73 | History after row removal | Undo can remove a focused row and continue. Verified named Save at 55 and 50 mm. An ambiguous target requires a repeat. #154. |
| U75 | M2 | Done | U72 | Identify the plotted trace | Pin kept revision 5 at 39.263 µm while Retry traced revision 6. Checked 510 and 770 px layouts. See docs/linked-views.md. #155. |
| U76 | M2 | Done | U54,U74 | Keyboard focus after Insert | Copy and Enter reach the selected cell after row commands. Checked keyboard activation and AT-SPI on Linux. #158. |
| U77 | M2 | Done | U51,U55 | Private Foundation experiment | Apple Silicon verified seven archives without legacy dispatch, the main-thread probe and nine frames. Distribution review stays with U17. #159. |
| U78 | M2 | Done | U76 | Cell focus after Save | Keyboard Save and Cancel restore Copy and Enter in the originating cell. A new target or a draft takes precedence. Verified on Linux. #163. |
| U79 | M2 | Done | U75 | Show the pinned RMS circle | Shared axes keep both radii visible after Retry. Checked 16 and 1,048,576 rays, clipping and selection on Linux. #164. |
| U80 | M2 | Done | U31,I03 | Check a study copy | The CLI preserved 4,096 common area records in two 1.0 to 1.1 conversions. Reject unsupported sampling, numerical failure and collisions. See docs/project-versions.md. #172. |
| U81 | M2 | Done | U80,I15 | Study this lens | Linux verified the unsaved radius, export, reopen, history, rear stop rejection and a million-ray cancellation and retry. See docs/imaging-study.md. #174. |
| U82 | M2 | Done | U81,I18 | Native study window checks | Standard and private Apple Silicon builds each verified eleven frames, three study exports and five RMS radii. #176. |
| U83 | M2 | Done | U77,U70,U69 | Private Apple notices | Apple Silicon matched the 142-package inventory and executable-bound notices. Distribution review remains open. See docs/workbench-licenses.md. #179. |
| U84 | M2 | Done | U81,I18 | Accessible study results | Linux AT-SPI distinguished study identity, field, spectrum, RMS and sampling after reopen. Blocked and unresolved fields lack numeric radii. See docs/screen-reader.md. #181. |
| U85 | M2 | Done | U37,U79 | Pinned clipped redraw | All five windows matched. Two-CPU p50 fell from 18.15 to 11.77 ms at 1,048,576 rays. See docs/dense-plots.md. #183. |
| U86 | M2 | Done | U85 | Offscreen hit counts | Separate shown and pinned hits verified from 510 to 1298 px. Unpin leaves the shown count. See docs/linked-views.md. #184. |
| U87 | M2 | Done | U33,U83 | Private release launch | Verified the linked release and notices before launch and after normal quit on Apple Silicon. U17 stays open. See docs/dispatch-updates.md. #187. |
| U88 | M2 | Done | U79,U86 | RMS circle clipping | The displayed RMS and centroid stop at the viewport. Eight X11 images retained every pixel inside the plot. See docs/linked-views.md. #189. |
| U89 | M2 | Done | U58,U68 | Live display change | On two virtual Wayland displays, the path and candidate followed 1× ↔ 2× moves. Escape and selection preserved the intended filename and lens. #193. |
| U90 | M2 | Done | U25,U67 | Compact draft recovery | Restored a rejected paste after interruption in Plots. Checked focus, diagnostic, repair and Undo. See docs/recovery.md. #197. |
| U133 | M2 | Done | U09,U11,U14 | Mixed-unit rectangle | Verified all four cells in one revision. Native X11 Save after Undo and Redo reproduced both complete files byte for byte. See docs/editing.md. #317. |
| U135 | M2 | Done | U116,U133 | Reorder and save | Rejected Move up kept keyboard focus. The corrected move preserved the stop, media and gaps through Undo, Redo and reopen. See docs/editing.md. #329. |
| U138 | M2 | Done | U09 | Plane radius shorthand | Inf, Infinity and ∞ become Plane in Radius. Verified paste, Undo, Redo and native X11 save and reopen with the stop intact. See docs/editing.md. #343. |
| U139 | M2 | Done | U135 | Drag surfaces | Drag by row number. Verified the release location, interrupted gestures, rejection, focus, history and saved stop in docs/editing.md. #345. |
| U140 | M2 | Done | U132 | Zoom both plots | Verified wheel zoom at the pointer and a locked spot comparison, clipping, Fit and unchanged saved bytes. See docs/linked-views.md. #347. |
| U141 | M2 | Done | U140 | Keyboard spot zoom | Wheel and keys produced identical crops. AT-SPI exposed the scale, plotted revision and outside counts. See docs/screen-reader.md. #355. |
| U142 | M2 | Done | U140 | Wheel session recovery | Reproduced the lost click after Undo. Verified checkpoint publication and cleanup with Redo before the next window. See docs/linked-views.md. #357. |
| U143 | M2 | Done | U81,I27 | Return to the edited cell | File names the examples. Both study exits restored the selected rear cell after Plots, with Undo and saved bytes intact. See docs/imaging-study.md. #359. |
| U144 | M2 | Done | U20 | Through-focus limits | Read-only gap limits matched eight independent endpoints. Both exits, invalid bounds and resizing preserved the detector in X11. See docs/focus-curve.md. #362. |
| U147 | M2 | Done | U139,U146 | Prescription viewport | Confine partial rows, clicks and drops to the grid. Verified both edges and installed row 200 history in docs/long-prescription.md. #386. |
| U148 | M2 | Done | U133,U135,U147 | Installed keyboard editing at 2× | Verified mixed-unit paste, rejection, reorder, history and the full model after rollback. See docs/debian-pilot.md. #390. |
| U149 | M2 | Done | U147,I44 | Visible precision | Verified shortened labels and exact clipboard, history and saved data on both sides of a critical angle. See docs/editing.md. #400. |
| U150 | M2 | Done | U149,U144 | Single-ring focus | Verified sampling warnings, cached refocus and independent full-aperture checks in docs/spot.md. #402. |
| U151 | M2 | Done | U150 | Refine the pupil | Doubled rings at a fixed detector, checked clipping, history, limits, recovery and reopening in docs/spot.md. #403. |
| U02 | M2 | Done | U01,D02,U09,U18,U19,U39,U40,U43,U46,U54,U56,U59,U61,U66,U67,U68,U71,U73,U74,U76,U133,U135,U138,U139,U147,U148,U149 | Prescription editor | M4 review and automated Linux checks covered insertion, mixed-unit paste, invalid drafts, corrected reorder and exact Undo/Redo. See docs/editing.md and U148. |
| U125 | M2 | Done | U60,U103 | Installed recovery | Upgraded and rolled-back Debian packages restored the rejected paste and exact gaps. Purge preserved the journals and files. See docs/recovery.md. #293. |
| U126 | M2 | Done | U103,U95 | Mac probe recovery | Both directions between Mac probes produced the same row 200 copy as Linux. See docs/recovery.md. #295. |
| U128 | M2 | Done | U127,U115 | Resume a draft after Open | Cancellation and two failures preserved the focused paste and checkpoint. Successful Open replaced both. See docs/path-entry.md. #302. |
| U129 | M2 | Done | U128,U123 | Retry recovery removal | Two sync failures kept the warning visible. Retry and orderly exit rechecked cleanup, and a new edit survived interruption. See docs/recovery.md. #304. |
| U130 | M2 | Done | U129,U118 | Distinguish recovery from Save | Orca played the confirmed Save and cleanup warning once each through two injected errors. See docs/recovery.md. #308. |
| U131 | M2 | Done | U128 | Return from the recovery picker | Escape and Close returned focus and exact clipboard text to the rejected draft. Successful recovery replaced it. See docs/recovery.md. #310. |
| U134 | M2 | Done | U104,U123 | Interrupted replacement after rename | Both schemas kept the published edit and older journal. Stale Save failed and a new replacement preserved both backups. See docs/storage.md. #321. |
| U03 | M2 | Done | U02,U11,U16,U25,U31,U50,U63,U78,U80,U81,U90,U92,U103,U104,U108,U125,U126,U128,U129,U130,U131,U134 | Safe project storage | Both platforms verified Save As, guarded 1.0 and 1.1 destinations, exact backups, interrupted saves and recovery. See docs/project-versions.md and docs/recovery.md. #405, #412. |
| U132 | M2 | Done | U106,U113 | Focus sweep comparisons | A held slider and layout handle kept the same spot scale. Both hid the stale difference from the pin on the first move after settling. See docs/linked-views.md. #316. |
| U04 | M2 | Done | U02,D06,U12,U13,U15,U20,U21,U26,U27,U29,U34,U37,U41,U44,U45,U62,U72,U75,U79,U85,U86,U88,U105,U106,U107,U132,U140,U141,U142,U143,U144,U150,U151 | Linked layout and spot | Rejected rays identify the surface. Focus and pinned spots share a scale. Cancellation, retry and stale results passed native tests. See docs/linked-views.md and docs/mac-m2-session.md. |
| U91 | M2 | Done | U69 | Xfce keyboard launch | Debian 13 opened the correct private release from Science after install, upgrade and rollback. Purge removed the entry and preserved all files. See docs/debian-pilot.md. #199. |
| U92 | M2 | Done | U11,U50,U78 | Native GTK workflow | Both Linux builds preserved history through cancellation and reopened the exact saved lens using GTK on X11. See docs/path-entry.md. #201. |
| U93 | M2 | Done | U53,U71 | AppKit history shortcuts | Standard and private Apple Silicon probes verified Command-Z and Shift-Command-Z through the saved gap on row 200. #203. |
| U94 | M2 | Done | U47,U84 | Orca chart review | Flat review reached both F-line charts. The complete requests and private playback passed. Human listening remains open. See docs/screen-reader.md. #205. |
| U95 | M2 | Done | U33,U87 | Local Mac replacement | Apple Silicon launched the stock, private and restored bundles at one path. Both payloads and two nearby project files passed. Same version only. #207. |
| U96 | M2 | Done | U25,U90 | Linux recovery between builds | Two Linux build pairs recovered the exact draft and focus in both directions. All four saved copies matched byte for byte. See docs/recovery.md. #209. |
| U97 | M2 | Done | U89 | Hover after changing scale | Clear the old cell tooltip after a display change. Both virtual display orders preserved composition, the saved lens and intentional edits. #213. |
| U98 | M2 | Done | U53,U93 | AppKit text composition | Both Mac builds verified the marked text, cancellation, commit and exact 200-row lens under a Unicode filename. #215. |
| U99 | M2 | Done | U40,U60,U69 | Installed singlet | Used only the keyboard to build, pin, refocus and reopen the singlet in an offline Debian installation. Saved bytes survived rollback and removal. See docs/installed-singlet.md. #217. |
| U100 | M2 | Done | F04,U36,U93 | Offline row 200 check | Linux at 1× and 2× and both Mac probes matched the edited CLI bytes. The browser checked both files locally. See Desktop-check.html. #225. |
| U101 | M2 | Done | U52,U100 | Selected value contrast | X11 at 1× and 2× measured 5.879:1 on the light rear radius and 5.768:1 with the error outline. Both themes kept focus. See docs/long-prescription.md. #230. |
| U102 | M2 | Done | U26,U34,U101 | Keyboard during tracing | X11 showed both palette changes during each of three million-ray inserts. Previous metrics and Undo verified. See docs/foreground.md. #234. |
| U103 | M2 | Done | U25,U100 | Recover a rejected gap | Linux and both Mac probes restored the row 200 draft, saved the exact design and preserved the original file and journal. See docs/recovery.md. #237. |
| U104 | M2 | Done | U11 | Interrupted project replacement | Linux and macOS kept the original and backups for both formats after an abrupt exit. A distinct retry succeeded. #240. |
| U105 | M2 | Done | U13,U62 | Select a rejected ray | Linux and both Mac builds selected ray 2047 on S1 and verified both coordinate rows in the captured window. #241. |
| U106 | M2 | Done | U13,U15,U34 | Detector drag | Both hosts matched five states against the displayed hits and an independent 70-digit calculation. #243. |
| U107 | M2 | Done | U102 | Rapid edits during tracing | Linux X11 showed lens revisions 2 to 5 with plot revision 1. The final full frame matched the settled control. See docs/foreground.md. #246. |
| U108 | M2 | Done | U25 | Recovery test isolation | All 26 storage and recovery tests passed 100 Linux runs with child launches isolated. Both CI hosts passed. #247. |
| U109 | M2 | Parked | U105 | Known issue · intermittent Mac capture | Non-blocking for M2. Keep the first failed read, earlier frames and graphics diagnostics. Investigate on recurrence per docs/mac-readback.md. The later recovery timeout is separate. #250, #412. |
| U110 | M2 | Done | U25 | Private file report | Explicit copy matched the preview by keyboard and pointer at 510 × 570. Success cleared it. See docs/storage.md. #252. |
| U111 | M2 | Done | U25,U41 | Designer feedback | The designer approved Quick Focus placement and live analysis windows, dimmed outdated results and a side-by-side recovery preview. Decisions in #254. See docs/workflow-review.md for the remaining implementation checks. |
| U137 | M2 | Done | U41,U81 | Compare optical design workflows | Four vendor reviews and a reproducible singlet edit informed the Quick Focus and Analysis proposal in docs/workflow-review.md. The designer reviewed it under U111 in #254. |
| U112 | M2 | Done | U107 | History during a pending trace | The native probe checks the selected ray on plot 1 through four edits, then 2,048 rays on plot 5. See docs/foreground.md. #258. |
| U113 | M2 | Done | U75 | Previous spot radius | Keyboard and pointer Retry kept pin 5 at 39.263 µm. The delta reappeared at +349.018 µm with plot 6. See docs/linked-views.md. #259. |
| U114 | M2 | Done | U75 | Predicted best radius | The predicted 13.108 µm at 48.625408 mm matched both keyboard and pointer focus. Undo restored the singlet. See docs/build-singlet.md. #260. |
| U115 | M2 | Done | U90 | Rejected paste explanation | Both sizes identified the rejected pair. Escape preserved focus. A separate correction saved both fields without changing the source. See docs/recovery.md. #261. |
| U116 | M2 | Done | U105,U112 | Reorder a clipped surface | The previous plot names S2 rear after Move up. Retry clears the ray. A fresh pick finds S1. See docs/linked-views.md. #265. |
| U117 | M2 | Done | U115 | Focused paste diagnostic | Orca announced the gap error and No cells changed on submission and readback. Escape restored the radius. See docs/screen-reader.md. #266. |
| U118 | M2 | Done | U117,U50 | Spoken file results | Orca confirmed three saves, a successful Open, both corrected cells and a failed Open. See docs/screen-reader.md. #268. |
| U119 | M2 | Done | U69 | Private Linux source check | Rejected three changed files, reproduced the earlier executable and repeated both package trials. See docs/debian-pilot.md. #270. |
| U120 | M2 | Done | U118 | Repeated save readback | Orca read the restored radius and save confirmation twice. All 25 messages passed with two controlled delays. See docs/screen-reader.md. #271. |
| U121 | M2 | Done | U118 | Identify the open project | Show project path distinguished two same-named files after a failed Save As. Orca read both requested paths. See docs/path-entry.md. #272. |
| U122 | M2 | Done | U121,U98,U93 | Mac project path | Probe checks the active Unicode path after a collision and return to row 200. See prototypes/workbench/macos/README.md. #274. |
| U123 | M2 | Done | U104,U110 | Unconfirmed save | Repeated folder sync errors kept Undo and recovery dirty. A verified retry needed no new backup. See docs/storage.md. #276. |
| U124 | M2 | Done | U84,U94 | Identify the glass in one chart | Orca read S2 N-F2 after unpinning. The reopened single chart retained the glass and F selection. See docs/screen-reader.md. #280. |
| U146 | M2 | Done | U07,U60,U145 | Installed Wayland launch | Checked the RMS circle and scale bar, saved and reopened the same singlet through upgrade and rollback, and verified purge. See docs/debian-pilot.md. #382. |
| U05 | M2 | Done | U03,U04,U32,U33,U60,U69,U91,U99,U146 | Desktop alpha from source | Physical Mac and automated Linux passed keyboard editing, Undo, comparison and reopening at 39.263 and 13.108 µm with 2,048 hits. See docs/installed-singlet.md. #5, #413. |
| I01 | M3 | Done | D02 | Glass and environment | Two pinned CC0 glasses pass F, d and C checks against 80-digit values, interval and digest tests. See docs/glass.md. #8. |
| I02 | M3 | Done | D03,D04 | Field and pupil model | Finite and infinite fields hit internal stops. Fermat references verify chief, rim, skew, pupil and vignetting checks. See docs/field-validation.md. #10. |
| I06 | M3 | Done | D05 | Weighted energy thresholds | Unequal weights and exact cumulative boundaries have regression tests in the imaging solver. #16. |
| I07 | M3 | Done | I02 | Immersed distortion | The ideal image height includes object and image indices. An immersed system checks the correction. #17. |
| I03 | M3 | Done | I01,I02,D05,I06,I07 | Polychromatic comparison | Both saved designs match an independent calculation over 12,816 records. See Comparison.html and docs/achromat.md for color, fields, fans and convergence. #13. |
| I08 | M3 | Done | I03,U15 | Interruptible spectral analysis | 4,183 bundles matched scalar bits. All 947 injected stops retried successfully. See docs/imaging.md. #73. |
| I09 | M3 | Done | I03,U12 | Spectral worker | 12,816 records matched direct analysis. Equal revisions, cancellation, stale jobs, retry and shutdown verified. See docs/worker.md. #76. |
| I10 | M3 | Done | I08,I09,U18 | Native spectral study | Inspect 1.1 fields, weighted spots, lines and diagnostics. Return to an unchanged editable lens. See docs/imaging-study.md. #78. |
| I11 | M3 | Done | I10,I12 | Paired spectral spots | Shared axes, linked selectors, signed color shifts, sampling mismatch and cancellation verified. See docs/imaging-study.md. #87. |
| I12 | M3 | Done | I03,D10,D11 | Comparison inputs | Exact ratio and mixed-unit checks verified independently on 66,620 vector pairs and 418,454 dimension pairs. See docs/imaging.md. #88. |
| I13 | M3 | Done | I03,I12 | Reproducible study export | Full role bundles, area metrics and a portable record reproduced 672 files across 96 moved studies. See docs/study-export.md. #93. |
| I14 | M3 | Done | I11,I12,I13,U50 | Export from the workbench | Background export, desktop cancellation, retry and preservation of the editable lens passed. See docs/imaging-study.md. #94. |
| I15 | M3 | Done | I11,I12,I13,I14 | Reopen an exported study | Restored moved pairs and singles from embedded prescriptions, with cancellation, corrupted file and re-export checks. See docs/imaging-study.md. #98. |
| I17 | M3 | Done | I01,I03,I13 | Single glass substitution | Verified two fixed-detector substitutions against independent rays. Reject an incorrect digest or a line outside the new glass range. See docs/glass.md. #165. |
| I18 | M3 | Done | I11,I14,I15,I17 | Native glass comparison | Compared one changed surface at fixed focus. Verified F, d, C, cancellation, unsupported glass, export, reopen and the original edited lens on Linux. #166. |
| I19 | M3 | Done | U80,U99,I14 | Offline study rollback | Both Debian builds reproduced two gap settings against 2,070 independent rays per export. Five original study files survived removal. See docs/installed-singlet.md. #278. |
| I20 | M3 | Done | I16,I19,U82 | Verify exported pair | The desktop replay checks 12,816 rays and 32 metric rows against v1. See docs/trace-evidence.md. #282. |
| I21 | M3 | Done | I19,I20 | Installed comparison rollback | Two installed Debian builds restored +6° F from a standalone record. All eight study files survived removal. See docs/debian-pilot.md. #284. |
| I22 | M3 | Done | I20 | Projected focus and distortion | Recomputed directional and radial focus and distinguished chief from centroid distortion. See docs/trace-evidence.md. #285. |
| I23 | M3 | Done | I13,I14 | Confirm the exported folder | Detected directory writeback errors before reporting success. Retried in place on X11. See docs/study-export.md. #287. |
| I24 | M3 | Done | I03,I22 | One detector for all fields | Matched independent projections at 28 settings, including a clipped pupil. See docs/common-focus.md for the on-axis cost. #349. |
| I25 | M3 | Done | I24 | Vignetted focus refinement | Both 32 and 64 rings missed the axial loss. Two boundary integrals matched and nine CPU grids measured the bias. See docs/common-focus.md. #351. |
| I26 | M3 | Done | I24 | Four detector choices | Verified eight CPU traces against a second calculation. Compare fields, colors and signed fans on a shared scale offline. See docs/comparison.md. #353. |
| I27 | M3 | Done | I26,U84 | Fan for the edited lens | Verified signed departures, missing probes and a shared scale in the native single and paired studies. See docs/imaging-study.md. #356. |
| I28 | M3 | Done | I25,I27 | Sampled pupil warning | A 4.925 mm rear aperture exposed six clipped fan probes despite full sampled transmission. Verified line, field, role, unresolved and refinement controls. See docs/imaging-study.md. #361. |
| I30 | M3 | Done | I24 | Plane-parallel focus | Removed a false 21.6 billion metre minimum. Kept real clipped-color and weak-power minima. See docs/common-focus.md. #368. |
| I29 | M3 | Done | I24,I28,I30 | Focus a saved design | Verified RMS and paraxial previews, independent off-axis projections and new files in three length units. See docs/prescriptions.md. #367. |
| I31 | M3 | Done | I27,I29 | Ray fan detector | Verified two same-name prescriptions by detector z after focus, export and reopen, including compact dark mode. See docs/imaging-study.md. #370. |
| I32 | M3 | Done | I29,I31 | Try different fields | Traced signed angles and weights on a copy. Checked independent centroids, RMS and reference height, export and reopen in docs/imaging-study.md. #373. |
| I33 | M3 | Done | I32 | Spectral weights and reference | Verified independent chief and centroid distortion, a fixed C plot with F reference, and restored weights in docs/imaging-study.md. #374. |
| I34 | M3 | Done | I32 | Smallest ray weight | Shared the compensated sums and checked both sides of the normal boundary for field and spectral weights in docs/prescriptions.md. #375. |
| I35 | M3 | Done | I29,I30,I34 | Share detector choices | Read two gaps from one snapshot, retraced each copy and verified independent failure modes. See docs/common-focus.md. #378. |
| I36 | M3 | Done | I31,I32,I33,I35 | Try one detector across a study | Verified both gaps, a retained C fan with F reference and both roles after reopening. See docs/imaging-study.md. #379. |
| I37 | M3 | Done | I27,I31,I36 | Chief angle in image space | Independent angles, two-plane shifts, a paraxially telecentric control and reopened C fans passed. See docs/imaging.md. #385. |
| I39 | M3 | Done | I02 | Finite object conjugates | Verified real and virtual images against independent vergences and shrinking rays. See docs/first-order.md. #391. |
| I40 | M3 | Done | I02,I39,D05 | Finite point illumination | Verified visibility, solid angle and best RMS focus against independent rim calculations. See docs/point-source.md. #393. |
| I42 | M3 | Done | D07 | Unresolved aperture hits | Checked both curvature signs, aperture and segment limits. See docs/batch.md. #396. |
| I41 | M3 | Done | I39,I40,I42,D05 | Preview a finite object | Verified both signs, saved and best planes, three units, dark and virtual outcomes. See docs/point-source.md. #394. |
| I43 | M3 | Done | I42 | Unresolved area samples | Verified retained rays, withheld focus, field weights, stale plots and recovery in docs/batch.md and docs/focus-curve.md. #397. |
| I44 | M3 | Done | I43,D07 | Critical refraction | Verified both signed limits, rotation, CPU retries and saved diagnostics near total reflection. See docs/batch.md. #398. |
| I04 | M3 | Done | I03,U05,I08,I09,I10,I11,I12,I13,I14,I15,I18,I19,I21,I23,I24,I26,I27,I28,I29,I31,I32,I33,I34,I35,I36,I37,I39,I40,I41,I43,I44,U82,U84,D10,D11,D12 | Imaging workspace | Compared both designs on X11, checked F, d and C, focus, export and restored Spot and Ray fan views. See docs/imaging-study.md. #416. |
| I16 | M3 | Done | I03 | Independent ray records | Archived 13,006 ray records, 45,062 physical hits, signed residuals, missing values and first failures. See docs/trace-evidence.md. #99. |
| I38 | M3 | Done | I16,I20,I22,I36,I37 | Replay refocused study | Both exports reproduced 6,408 rays and 16 metric rows at two planes. Signed fans and distortion checked in docs/trace-evidence.md. #387. |
| I05 | M3 | Done | I04,I16,I20,I22,I38 | Independent validation | Independent review accepted the Python tracer. Replayed 13,006 records, 45,062 surface hits and both detector trials. See docs/trace-evidence.md. #416. |
| W04 | M4 | Done | D03,D04 | Independent asphere reference | Checked the three ray fixtures, two incident roots and 305 ideal rays with independent methods. See docs/conics.md. #105. |
| W05 | M4 | Done | D03,D04 | Wavefront conventions | Verified signed rim phase, tilt and defocus, piston removal and convergence against continuous integrals. See docs/wavefront-reference.md. #119. |
| W06 | M4 | Done | W05 | Circular pupil diffraction | Verified the first dark radius, energy and incoherent MTF with independent quadrature and five sampling refinements. See docs/diffraction-reference.md. #129. |
| W07 | M4 | Done | W05,W06 | Signed diffraction check | Independent pupil integrals verified signed shifts, complex transfer and contrast for seven cases. See docs/tilt-reference.md. #145. |
| W08 | M4 | Done | W04,D12 | Local asphere geometry | Checked 5,448 signed sag, normal, domain and range cases including 546 bitwise controls. Point evaluation only. See docs/conics.md. #156. |
| W09 | M4 | Done | W08 | Opposing sag terms | In 36 cases at three length scales the largest sag error fell from 36 ulps to one. All 5,448 earlier results and diagnostics matched. #191. |
| W10 | M4 | Done | W09 | Stationary sag checks | All 4,320 profiles retained each sign and zero on Linux and macOS. Peak transverse error fell from five ulps to two. See docs/conics.md. #211. |
| W11 | M4 | Done | W04,W08,W10 | Asphere clearance | Linux and macOS resolved 1,060 of 1,190 exact pairs at 256 splits. No crossing or touch was admitted. See docs/conics.md. #221. |
| W12 | M4 | Done | W04,W08 | Pure conic intersections | Linux and macOS agreed with an exact radical calculation on 17,289 segments, including the contact type and both parameter bounds. #228. |
| W13 | M4 | Done | W12 | Polynomial segment contact | Linux and macOS matched all 741 resolved contacts or misses. Seven intervals remain explicitly unresolved. See docs/conics.md. #232. |
| W14 | M4 | Done | W12 | Pure conic aperture | Linux and macOS matched the independent radical calculation on all 3,623 cases. See docs/conics.md. #235. |
| W15 | M4 | Done | W13,W14 | Polynomial aperture | Both hosts matched 245 boundary cases and 741 resolved W13 segments. Seven intervals stayed unresolved. See docs/conics.md. #238. |
| W16 | M4 | Done | W04,W14,W15 | Refraction controls | Both bracket ends passed detector and optical path checks on Linux and Mac. All 61 clear heights focused at 25 mm. See docs/conics.md. #245. |
| W01 | M4 | Done | I05,W04,W08,W09,W11,W12,W13,W14,W15,W16 | Aspheric surfaces | CPU batches trace conics and A4/A6 with sphere parity, signed normals, clearance and bounded failure diagnostics. Independent CSV replay passed. See docs/conics.md. #419. |
| W17 | M4 | Done | W05,D03,D04 | CPU optical path | Verified 12,878 detector paths and 128 missing arrivals with the v1 cases. See docs/optics.md. #289. |
| W18 | M4 | Done | W05,W17 | Signed phase on a plane | Verified 729 samples with a separate decimal tracer. Includes launch tilt, reference shift and a detector in glass. See docs/wavefront-reference.md. #291. |
| W19 | M4 | Done | W05,W18 | Launch disk modes | Verified piston, signed tilts, defocus and residual RMS over uniform launch area with independent integration at 20 grids. See docs/wavefront-reference.md. #296. |
| W20 | M4 | Done | I02,W18,W19 | Phase at the exit pupil | Compared 1,458 virtual pupil samples against a 70-digit trace. An immersed real pupil and resolution controls passed. See docs/wavefront-reference.md. #305. |
| W21 | M4 | Done | W20 | Certify pupil ordering | Exact slopes checked 3,691 focus positions. All 1,036 on or upstream of the pupil failed safely. See docs/wavefront-reference.md. #309. |
| W22 | M4 | Done | W18,W20,W21 | Finite source phase | A 70-digit calculation checked positions and signed phase from a common object at 1,012 samples. See docs/wavefront-reference.md. #312. |
| W27 | M4 | Done | W20,W25 | Off-axis pupil illumination | Area and power centers differed by 1.042 µm at slope 0.05. Independent rim and disk integrals verified three fields. See docs/field-illumination.md. #331. |
| W28 | M4 | Done | W27 | Vignetted pupil power | At slope +0.05 the clipped power center changes sign. Independent rim and chord checks cover both signs, refinement, clear and dark limits. See docs/field-illumination.md. #334. |
| W29 | M4 | Done | W28 | Folded pupil reference | Two clear rays at x = 2 mm have opposite signed area factors. The W25 profile rejected the fold at three sampling densities. See docs/field-illumination.md. #338. |
| W30 | M4 | Done | W29,I03 | Dispersive pupils | F, d and C pupil traces agree with independent calculations. Freezing the d-line geometry reverses both F rim phases. See docs/dispersive-pupil.md. #340. |
| W31 | M4 | Done | W30,W26 | Dispersive contrast | At 100 cycles/mm the crown reverses red contrast. Sampled pupil power, PSF density and signed transfer agree with independent integrals. See docs/dispersive-pupil.md. #342. |
| W02 | M4 | Done | I05,W05,W17,W18,W19,W20,W21,W22,W25,W27,W28,W29 | Optical path and phase | Traced pupil and detector reference sphere. Signed exit-area modes passed independent inverse-ray quadrature within 2 × 10⁻⁸ waves. See docs/image-quality.md. #419. |
| W23 | M4 | Done | W06,W07 | Sampled diffraction | Checked a monochromatic PSF and complex OTF against direct sums, signed tilts, disk refinement and crop loss. See docs/sampled-diffraction.md. #314. |
| W24 | M4 | Done | W23 | Incoherent spectral diffraction | Weighted PSF and complex OTF matched direct sums. Opposite shifts cancelled at 250 cycles/mm. See docs/sampled-diffraction.md. #322. |
| W25 | M4 | Done | W20,W23 | Singlet pupil flux | Three traced singlet gaps agreed with radial and overlap integrals within 0.0001 in signed transfer. See docs/singlet-contrast.md. #324. |
| W26 | M4 | Done | W24,W25 | Broadband singlet contrast | At 100 cycles/mm the midpoint reversed contrast and the full band preserved its sign. Separate quadratures checked both errors. See docs/singlet-contrast.md. #327. |
| W32 | M4 | Done | W31 | Spectral cutoffs | Measured all six limits. Only F contributes at 187.5 cycles/mm. Coarse sampling reversed both high-frequency crown F signs. See docs/dispersive-pupil.md. #365. |
| W33 | M4 | Done | I35,W31,W32 | Contrast after geometric focus | Independent pupils and direct sums confirmed a reversal at 100 cycles/mm in the achromat. See docs/dispersive-pupil.md. #381. |
| W03 | M4 | Done | W02,W06,W07,W23,W24,W25,W26,W30,W31,W32,W33 | Diffraction analysis | Quality.html compares PSF, signed OTF and MTF by line and weight. Airy, cutoff, energy, sampling, alias and keyboard checks passed. See docs/image-quality.md. #419. |
| O01 | M5 | Done | W01,W03 | Design variables | Bounded radius and gap variables, ordered pickups, detector solves and weighted operands reject invalid scales, conflicts, cycles and infeasible proposals. See docs/design-tools.md. #421. |
| O02 | M5 | Done | O01 | Local optimization | Damped least squares recovered the 48.625408 mm singlet focus. Derivative, cancellation, bounds and immutable source checks passed. See docs/design-tools.md. #421. |
| O03 | M5 | Done | O02 | Tolerancing | Compared linear and sampled radius, thickness and index errors. Independent replay verified 256 trials, bounded refocus and yield intervals. Invalid draws stay in the denominator. See docs/design-tools.md. #421. |
| R01 | M6 | Done | I05 | Native ray batches | The CLI preserves units, order and failed slots. Compared 12,952 launches with independent references on Linux and macOS. The Python client is optional. #423. |
| R02 | M6 | Done | O03 | Stable project format | Both legacy examples migrate to a new directory with exact backups and unchanged rays. Tested corrupt and incompatible inputs. See docs/project-versions.md. #423. |
| R03 | M6 | Done | R02 | Source distribution | Locked Rust builds passed the singlet tutorial, export, reopen and rollback checks on cloud Linux and macOS CI. See docs/release-report.md. #423. |
| P01 | M7 | Done | R03 | Spectral designer | Built the seven-row triplet from blank. Refocused 20.051 to 2.615 µm and reproduced the signed spots after reopen. See docs/studio.md. #426. |
| P02 | M8 | Done | R03 | Spatial prescription | Checked an aspheric singlet, 90° mirror fold, axis changes and skew rays. See docs/studio-geometry.md. #426. |
| P03 | M9 | Done | R03 | Field diffraction | Independent off-axis diffraction agreed within 0.00080 MTF on the 2° mirror. Verified neutral planes and warning controls. See docs/field-quality.md. #426. |
| P04 | M10 | Done | R03 | Optimization and tolerance | Applied the 2.418 µm fit, replayed 32 trials with 4 fixed and 11 compensated passes and preserved the original. See docs/studio-controls.md. #426. |
| P05 | M11 | Done | R03 | Exchange and production | Verified the 3D fold, edge thicknesses and restricted ZMX round trips. Checked 52 signed rays against Optiland. See docs/zmx.md. #426. |
| P06 | M12 | Done | R03 | Coatings and physical optics | Verified dielectric stacks, polarized skew and mirror paths, direct Fourier propagation and a Gaussian beam. See docs/films.md. #426. |
| G01 | GPU | Done | I03 | CPU workload baseline | All 960 warm trials matched the scalar output. Latency, throughput, memory, raw measurements and caveats in docs/benchmarks.md. #6. |
| G04 | GPU | Done | G01 | GPU branch uncertainty | Two software Vulkan implementations passed guarded boundary and fallback cases. Scope limited to the research probe. #26. |
| G05 | GPU | Done | G01,G04 | Hosted Metal parity | Apple Paravirtual device matched all 2,236,928 ray statuses with 12 CPU retries. Routing disabled. See prototypes/gpu/README.md. #108. |
| G06 | GPU | Done | G05 | CPU retry evidence | Two software Vulkan runs deferred the same 12 launches. Independent S10 intersections confirmed six transmissions and six clips. See prototypes/gpu/README.md. #195. |
| G07 | GPU | Done | G06 | Fixed launch replay | One native x input differed across Linux and macOS. All 36 fixed S10 hit coordinates matched bitwise. See prototypes/gpu/README.md. #219. |
| G02 | GPU | Blocked | G01,G04 | Device experiment | Software sweep passed in PR #31. Repeat on physical Vulkan and Metal hosts. No qualifying adapters available here. See prototypes/gpu. #6. |
| G03 | GPU | Open | G02 | Routing decision | Publish parity and end-to-end timings. Enable only qualified workloads, showing precision and CPU retry reasons. |
| U17 | Lab | Parked | U06,U145 | Binary redistribution review | Audited stock and prepared builds. Before binary distribution confirm Apple SDK terms, channel and final payload. Keep the release guard. See docs/distribution-review.md. #33. |
| U23 | Lab | Parked | U06,U127,U136,U141 | Screen reader workflow | Deferred by the owner. Orca playback and Mac native focus passed. Independent navigation and intelligibility with VoiceOver and Orca still need listeners. #40. |
| L01 | Lab | Parked | I05 | Folded and compound systems | P02 covers tilted and decentered frames and folds. Prisms and multi-configuration zoom remain parked. |
| L02 | Lab | Parked | L01 | Non-sequential transport | Prototype a separate scene solver for sources, detectors, scattering, ghosts and stray light with energy accounting. |
| L03 | Lab | Parked | W03 | Physical optics | P06 covers homogeneous propagation and polarized ray transmission. Coupled vector diffraction and wider media remain parked. |
| L04 | Lab | Parked | U05 | Wider exchange and platforms | P05 covers a sequential ZMX subset and 3D viewing. Wider file compatibility, CAD exchange and Windows remain parked. |

## Design Studio · M7–M12

**P01–P06 passed.** [Build a triplet](docs/studio.md), change focus,
compare contrast and test a fit. The [verification record](https://github.com/david-hoffman/meridian-optics/issues/426)
covers the numerical reviews, native checks and integration results.
Distribution remains source-only. No additional milestone is active.

## Source distribution accepted · 30 December 2026

**M6 passed. All three source tasks are done.** The [native workbench and CLI](README.md#build-from-source)
run without Python. The [verification record](https://github.com/david-hoffman/meridian-optics/issues/423)
covers cloud Linux, macOS CI, the tutorial, export and rollback. The
[binary redistribution review](docs/distribution-review.md) stays parked
with signing, notarization and installer qualification deferred.

## Design tools accepted · 29 December 2026

**M5 passed. All three tasks are done.** In [Design.html](Design.html)
compare the original, refocused and optimized achromat, undo the
selection and inspect the fixed and compensated trials. Reproduce the
[measurements](docs/design-tools.md) from the saved prescriptions and
plans. [#421](https://github.com/david-hoffman/meridian-optics/issues/421)
records verification.

## Image quality accepted · 29 December 2026

**M4 passed. All 33 tasks are done.** The [offline comparison](Quality.html)
shows why the common geometric focus can reverse on-axis contrast.
See the [numerical checks](docs/image-quality.md) and
[platform results](https://github.com/david-hoffman/meridian-optics/issues/419).

## Imaging beta accepted · 29 December 2026

**M3 passed. All 44 imaging tasks are done.** The [paired study](docs/imaging-study.md#compare-the-two-examples)
restores both designs, the selected diagram, field, wavelength and detector
positions. The [independent replay](docs/trace-evidence.md) covers every
line and field, including data outside the selected plot.
[Verification record](https://github.com/david-hoffman/meridian-optics/issues/416).

## Desktop alpha accepted · 29 December 2026

**M2 passed.** Of 149 M2 rows, 148 are done.
[U109](https://github.com/david-hoffman/meridian-optics/issues/250) is
parked as a non-blocking known issue. Preserve [the first failed capture](docs/mac-readback.md#keep-the-first-failure)
and distinguish it from [a later reader failure](docs/mac-readback.md#when-the-recovery-reader-fails).

The [owner's correction](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-8170350387)
confirms U01–U05 on the physical M4. The owner accepted the
[Linux keyboard and file checks on Xvfb/X11](docs/installed-singlet.md#u05--repeat-from-a-locked-linux-source-build)
and [native Wayland trials](docs/debian-pilot.md#u146--focus-and-reopen-on-native-wayland).
See the [acceptance record](DEVELOPMENT_STATE.md#m2--evidence-and-remaining-work)
for recovery, file compatibility, platform limits and deferrals.
