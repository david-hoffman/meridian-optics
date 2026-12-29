# U109 · A transparent image after a renderer callback

The Mac window probe reopened a comparison of the crown singlet
and cemented achromat at +6°. The F line still showed RMS radii of
89.363 and 56.981 µm. The ninth screenshot, **paired-study**, was
entirely transparent. The eight preceding captures passed.

## The failing frame

The [first failure log](https://github.com/david-hoffman/meridian-optics/issues/250#issuecomment-7903003099)
comes from the [Mac job on eb4bfd0](https://github.com/david-hoffman/meridian-optics/actions/runs/50736337859/job/156561334280)
on Darwin 26.7.3 arm64. The private Foundation debug probe stopped
at the original header assertion. The stock probe had passed in
the same job. Both used 1,024 × 642 physical pixels at 1×.

| Step 100 | Request frame / pass | Callback | Response | Elapsed | Header pixels |
| --- | --- | --- | --- | ---: | ---: |
| Stock | 140 / 152 | 141 / 153 | 142 / 154 | 167.640 ms | 32,286 |
| Private | 139 / 151 | 140 / 152 | 141 / 153 | 160.700 ms | 0 |

The [intervening callback](../prototypes/workbench/macos/README.md#u109--which-paint-preceded-the-readback)
ran at the expected size. The response token matched. The check
requires more than 5,120 pixels of the header color among the first
41,088. Every pixel in the failed image was RGBA (0, 0, 0, 0).
The [next PR's Mac job](https://github.com/david-hoffman/meridian-optics/actions/runs/50736475806/job/156561755403)
passed both paired captures with unchanged Mac code. One followed
the exact frame and pass numbers of the failure.
The [repeat on eb4bfd0](https://github.com/david-hoffman/meridian-optics/actions/runs/50736337859/job/156566111457)
passed all 29 captures. Both paired headers counted 32,286 pixels.

The callback proves that the renderer reached that point in the frame.
It cannot establish the framebuffer contents. In egui_glow 0.33.3,
[`read_screen_rgba`](https://docs.rs/crate/egui_glow/0.33.3/source/src/painter.rs)
starts with zeroed bytes. A read that leaves them unchanged and a read
that writes transparent black produce the same image.

## Distinguish those outcomes on Linux

Use a disposable source copy and the [Linux control](../prototypes/workbench/macos/README.md#u109--which-paint-preceded-the-readback)
at 1,024 × 642. Keep the original screenshot command, callback and
assertions. On Debian 13 with Rust 1.90.0, Xvfb and software OpenGL,
the stock control passed all 12 captures.

1. In the disposable workbench manifest, add `egui_glow` to
   `[patch.crates-io]` using an absolute path to a private copy of
   the same 0.33.3 source. The smoke script copies the manifest into
   another directory. Run `cargo update --offline -p egui_glow`
   and check that only this package changes source. Leave the
   registry cache and production lockfile alone.
2. In `read_screen_rgba`, initialize the destination bytes to 0xA5.
   Count reads from one. Immediately after the read and before
   reversing the rows, check whether all bytes still equal 0xA5 or
   all equal zero. Run the complete control.
3. In separate processes, change only the ninth read. First skip
   it. Then simulate a zero result by filling the destination with
   zeros in place of the read. In both cases require the callback
   and failure at the paired header check.

| Ninth read | All 0xA5 | All zero | Header pixels | Result |
| --- | --- | --- | ---: | --- |
| Normal | No | No | 32,285 | Passed |
| Skipped | Yes | No | 0 | Failed |
| Simulated zero result | No | Yes | 0 | Failed |

The normal run matched 11 of the 12 stock PNGs byte for byte,
including the paired study. In the remaining **lens-study** image,
1,042 pixels differed in columns 1,010 and 1,011 counting from zero.
Both lens-study headers counted 31,016 pixels. Both injected faults
stopped on the first bad image without a retry.

## Reproduce the private readback

From `prototypes/workbench`, run the two commands in order on macOS.

```sh
python3 -B macos/smoke.py
python3 -B macos/smoke.py --readback inspect
```

On an isolated Linux display add `--linux-control` to each command.
The [temporary reader](../prototypes/workbench/macos/readback.py)
checks the locked 0.33.3 source digest, copies the crate and changes
the dependency only in the disposable probe. The normal control
still uses registry sources. Both builds use Cargo offline and locked.
The diagnostic writes separate frames and `probe.txt` under
`target/macos-readback-smoke` or `target/linux-readback`. On failure
inspect the job log. The original header test still stops at the
first bad frame. Inspect the [failure evidence](#keep-the-first-failure)
alongside the job log.

Each `U109 GL read=` line records the read number, dimensions, read framebuffer
and buffer, one GL error flag immediately before and after the read
and the resulting byte classification. The pre-read flag can include
earlier renderer or target-query errors. A nonzero flag fails the
diagnostic. An uninterrupted run requires 12 ordered reads.

The Debian 13 control at 1,024 × 642 reported framebuffer 0,
`GL_BACK` (0x405) and both flags zero. The paired header counted
32,285 pixels and the image matched stock. Eleven of twelve PNGs
matched. In **lens-study**, 1,060 pixels differed in columns 1,010
and 1,011. For negative controls replace `inspect` with `skip-ninth`
or `zero-ninth`. Both commands must fail at the paired header on
the ninth read. The first returned `unchanged-A5`, the second
`all-zero`. Neither issued another capture.

## First Mac control

The [Mac job on f7d57eb](https://github.com/david-hoffman/meridian-optics/actions/runs/50745928429/job/156591585893)
passed the 12 stock frames, 12 instrumented frames, five bundled
frames and 12 private Foundation frames on Darwin 26.7.3 arm64.
All three paired studies had 32,286 header pixels. The instrumented
one followed frames 139 to 141 and passes 151 to 153, matching the
earlier failure. Read nine used framebuffer 0 and GL_BACK at 1,024 × 642.
The flags were clear and the bytes were classified as `other`.
This job provides a passing control for the same frame sequence.

## Keep the first failure

The old runner printed the failure and then deleted the temporary
workspace. Its successful PNG export never ran. In particular a
failure on **paired-study** lost all eight preceding images. The
private Foundation probe also uses a disposable build directory.

If an automated window probe fails, times out or closes before its
completion marker, look in the Mac workflow artifact for a directory
ending in `-failed-smoke`. Its prefix identifies
the build (`macos-stock`, `macos-readback`, `macos-bundle` or
`private-foundation`). Use the job log for the assertion and compare
`readback.txt` with the preceding PNGs. The `macos-readback` and
`private-foundation` debug probes report GL targets, errors and byte
classifications. The stock and bundled controls use the original reader.

The collector runs after the child exits. It selects readback
diagnostics by format and checks the known frame names in order.
The renderer writes each RGB file only after its image checks pass.
The collector additionally checks dimensions, header count, regular
file type, link count and exact length. It stops at the first missing
or invalid frame. No project, unfiltered log, failed pixel buffer,
other window or executable is copied. The manual picker run is excluded.
A pre-existing directory is left unchanged.

For a private Linux control use a new destination per case. Each of
the next two commands **must fail**. Run them in an isolated X11 session
from the workbench directory.

```sh
python3 -B macos/smoke.py --linux-control --readback skip-ninth --failure-output target/skipped
python3 -B macos/smoke.py --linux-control --readback zero-ninth --failure-output target/zero
```

On Debian 13 at 1,280 × 820 both cases stopped at the ninth header,
with 0 of 65,600 pixels and a threshold of 6,400. Both preserved
the first eight frames through **study**. The two ninth reads were
`unchanged-A5` and `all-zero`, both on framebuffer 0, GL_BACK with
clear error flags. Each of the eight images matched the corresponding
PNG from a successful instrumented run. The paired header on that
run counted 49,699 pixels. In a second pair of independent processes,
seven images matched exactly. The eighth, **lens-study**, differed at
1,375 pixels in columns 1,266 and 1,267. Both header counts were
48,457. Earlier 1,024-wide captures also differed in two columns
near the right edge. These injected faults test evidence retention.
The Mac failure still needs its own diagnosis.

## Inspect the private Foundation build

The transparent ninth image came from the private Foundation probe.
Running the instrumented reader on the stock dependency graph alone
could leave that failure unclassified. The existing Foundation debug
run now uses `--readback inspect` too. The temporary reader applies
only to the debug copy. The release, release notices and verified
Foundation inputs stay unchanged. Look in the final Mac switch step
for the second series of twelve GL reads.

Run `python3 -B macos/private_foundation.py --linux-control` from
`prototypes/workbench` on an isolated Linux display to check the
driver and its disposable manifest. This does not run Apple code.
On Debian 13 at 1,024 × 768 the earlier driver passed twelve images
without printing a GL classification. The revised driver passed all
twelve. The paired study matched byte for byte with 37,923 of 49,152
header pixels. Read nine used framebuffer 0 and GL_BACK with both
error flags clear and result `other`. Only **lens-study** differed,
at 1,310 pixels in columns 1,010 and 1,011.

In two disposable Linux controls, replace `inspect` in the debug
invocation with `skip-ninth` or `zero-ninth`, each with a fresh
`--failure-output` directory. Both stopped at zero header pixels
on the ninth capture. The skipped read retained the fill. The zero
read returned transparent black. Each saved eight earlier images.
Only **lens-study** differed from the normal instrumented run, in
the same two columns.

## A paint error can escape both read checks

The debug painter in [egui_glow 0.33.3](https://docs.rs/crate/egui_glow/0.33.3/source/src/lib.rs)
already calls `glGetError` after drawing. That call clears the returned
error. Its log can be silent in a probe without a logger. Both flags
around a subsequent read can therefore be clear. The temporary diagnostic
now reports a nonzero result at that existing call and stops. It makes
no extra GL query. The site names the check that observed the error.
The offending command may have occurred earlier.

On a private X11 display, from `prototypes/workbench`, run

```sh
python3 -B macos/smoke.py --linux-control --readback paint-error-ninth --failure-output target/paint-error
```

This control passes an invalid enum to `glEnable` before the painting
check after eight reads. With only the new error report and stop omitted,
the same injection on Linux passed all 12 frames. Both flags at read 9
were clear. At 1,024 × 642 the paired header counted 31,907 of 41,088 pixels.
With the check enabled, require **eight** preceding PNGs, no ninth read
and `U109 GL consumed next=9 site=painting error=0x500` in `readback.txt`.
An unrelated process failure does not satisfy this control.

In a separate unmodified-paint run, all twelve reads passed with the
same paired header count. Skipping and zeroing read 9 still produced
`unchanged-A5` and `all-zero`, respectively. Both stopped at zero header
pixels and retained the eight preceding captures.

## When all frames pass but the process times out

In [the original job on 2320974](https://github.com/david-hoffman/meridian-optics/actions/runs/51258676666/job/158335252965)
on Darwin 26.7.3 arm64, all 12 PNGs in the failed readback directory
matched the stock images byte for byte. The ninth read used framebuffer
0 and GL_BACK at 1,024 × 642. Both flags were clear and the paired
header counted 31,908 pixels. The job printed \`Workbench probe complete\`
and reported a subprocess timeout. See [the archive comparison](https://github.com/david-hoffman/meridian-optics/issues/250#issuecomment-7981355401).

That marker means the last walkthrough step passed. The close request
comes on a later update. For a future failure, look in \`readback.txt\`
for the last \`U109 shutdown=\` marker. The probe records \`close-requested\`
once after sending Close, \`on-exit\` after the workbench exit callback
and \`returned\` when the native event loop returns successfully. None
of these markers replaces a successful process exit. The timeout and
all image checks still apply.

## When the recovery reader fails

In the [M4 handoff](https://github.com/david-hoffman/meridian-optics/issues/5#issuecomment-8167214313)
all 12 reads passed. The writer published the rejected row 200 edit
before interruption. A separate reader timed out at `Missing recovered
lens`. The original log cannot identify which condition was missing.
This leaves both the timeout and the earlier transparent frame open.

For a failed reader, preserve the first `-failed-smoke` directory.
`readback.txt` and the validated PNGs belong to the earlier window.
`recovery.txt` records a launch failure, a timeout, an unsuccessful
exit, missing completion markers or a failed file check, followed by
any available fixed diagnostic fields. A cross-build check has no
graphics run of its own. Look for
`macos-stock-writer-failed-smoke` or `macos-private-writer-failed-smoke`
according to which probe wrote the journal.

1. Compare `target` with `button`, the painted **Open a copy** label
   center in logical points. Check `action` on press and release.
   A stable position alone does not establish a click.
2. Compare the top modal layer (`modal`) with the picker state
   (`visible`, `loading`, `error`). On release the picker can already
   be loading while the modal is still painted. Use frame, pass and
   `discard` to identify a layout that did not reach the screen.
3. On the same pass the reader checks the recovered document,
   a current trace, the **RMS 3.769 µm** label and the **rear** row.
   The five-second deadline and the 45-second process timeout are
   independent. A ready frame still has to pass draft, copy, source
   and journal verification.

### Linux controls for the reader

On Debian 13 under Xvfb at 1,024 × 642, the normal instrumented run
reported `action=clicked` at release, then all four checks passed.
Two disposable builds reproduced the five-second assertion after
12 good reads. Run `--linux-control --readback inspect` in separate
copies of the source with fresh failure directories for these tests.

| One change to the test probe | Action at release | Picker at timeout | Recovered | Current | RMS | Rear |
| --- | --- | --- | --- | --- | --- | --- |
| Insert `Some(CopyPointer(false)) => return,` before the pointer arm in `raw_input_hook` | enabled | visible | no | yes | no | no |
| In `RestoreCheck::read` search for a nonexistent RMS label | clicked | closed | yes | yes | no | yes |

In the first case the trace was current for the document already open.
In the second case the label lookup was deliberately wrong. Each
failure kept 12 PNGs and both reports. The original runner lost
all 12 frames on a missed release. By comparison, skipping read nine
still stopped before recovery and kept eight PNGs and `readback.txt`.

## Next Mac check

U109 is a **non-blocking known issue** for the desktop alpha. The owner
accepted M2 with the diagnostics in place. If the failure recurs, retain
the first artifact before any rerun and investigate using the steps below.

Keep [#250](https://github.com/david-hoffman/meridian-optics/issues/250)
open. Compare the private Mac diagnostic with the stock control.
First look for `GL consumed` before the pending read. If the read ran,
record the first failed buffer
classification, read target and OpenGL errors. An unchanged fill
would suggest a read that wrote nothing. A zero result would still
leave drawing, target selection and the read operation to distinguish.
The Linux injections leave the original Mac cause unresolved.
