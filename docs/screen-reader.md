# U23 Linux screen-reader probe

The owner parked U23 outside M2. Keep keyboard navigation and automated
accessibility checks. When listening tests resume, use VoiceOver on macOS
and Orca on Linux. Navigate to the rear radius by ear, identify the row,
column, sign and units, then repeat the [row 200 error and correction](../Desktop-check.html).
Record which values, errors and plot results were understandable in
[#40](https://github.com/david-hoffman/meridian-optics/issues/40).

The [current speech test](#u47--orca-speech-through-a-private-virtual-output)
verifies Orca’s error messages, recovery, repeat edits and interruptions
on a private virtual output. Listening tests and VoiceOver are still open.
The initial silent probe below exposed an intermittent startup stall.
See the [queued-writer investigation](accessibility-lock.md) for the
reproduced deadlock, fix and repeat tests. The AT-SPI cache warning
occurred with and without the stall.

## U141 · Read the spot scale while zooming

1. In the native singlet, pin the current trace and lock the scale.
   Press **Ctrl+Shift+F** to focus. Use Command on Mac.
2. Tab to **Zoom in on spot**. The accessible description gives the
   mode, the limiting axis and its half-range. In the 1,280 × 820
   walkthrough the button starts at “Locked y ±80.0 µm”.
3. Press **Enter** four times. Inspect the detector spot image using
   the accessibility tree. The range is now “Locked y ±20.0 µm”.
   The image name includes the plot revision, hit count and count
   outside the window for each layer. Here the current plot shows
   46 outside and the pin shows 944. The sensor received 2,048 rays
   in each case. Resizing can change which axis limits the view and
   how many points are outside it.
4. Tab to **Zoom out of spot**. Press **Space** four times to restore
   both views. **Fit both** also resets zoom and preserves the lock.

[Keyboard focus on the + button](screenshots/keyboard-spot.png)

The X11 test moves to the first button with AT-SPI, then uses real X11
keyboard events. It checks focused names and descriptions, the image
name, absence of the old scale, and the two chart crops against wheel
and Fit. A previous plot retains its own revision and a no-hit layer
reports zero. Dense plots describe sampling separately from counts.
These are accessibility tree observations. Listening with Orca and
VoiceOver remains open.

## U127 · Hear which action could discard your edits

With the singlet open, press **Ctrl+Shift+F** to move the detector to
minimum RMS. Press **Ctrl+N**. The warning identifies the pending action
and **Keep editing** has focus. Enter keeps the unsaved gap. To start a
new prescription instead, Tab to **Discard and continue** and press
Enter. Escape preserves your work even from the second button.

Both buttons describe the consequence of New, Open, Reset, Restore or
Quit. The description contains no file path, draft text or design name.
Each opening gives the buttons fresh identities. A delayed accessibility
click on an earlier prompt cannot select Discard on a later one.
Focus moves to Keep editing once. Tab and Shift+Tab can then move freely.

### Check focus and speech

Use the [isolated Debian setup](#repeat-on-an-isolated-linux-machine).
From `prototypes/workbench`, run the tests in sequence. Use the
directory printed by the speech script for the last command.

```bash
cargo build --release --locked
cargo test --release --locked discard_tests
AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --rapid-only \
    --binary target/release/meridian-workbench
bash smoke-orca.sh discard target/release/meridian-workbench
python3 -B check-orca.py discard "$evidence"
```

* The X11 check keeps an invalid front radius of 0 through Tab and
  Escape, then through a second prompt and Enter. Cancelling the draft
  returns 50 mm. Confirming Open but cancelling the path field retains
  the unsaved detector gap of 48.62540776710226 mm. Confirming New
  opens the blank plane with a 5 mm gap.
* The original build left both buttons unfocused. Giving Keep editing
  focus fixed navigation. When focus started on the window, Orca
  silently adopted the button while handling the shortcut. A persistent
  status node now announces the pending action in that case. With focus
  already in a field, the button description supplies the warning.
  Sending both announcements repeated the warning in the radius editor.
* The speech check starts with window focus. It requests New, moves
  between both buttons, cancels, requests Open and then requests New
  again. Require the correct warning after each command and each button
  change. The [checker](../prototypes/workbench/check-orca.py) pairs
  Orca requests with dispatcher messages and completed playback before
  the next keystroke. It rejects extra copies of the warning.

On Debian 13 with software rendering, all eight playback targets ran
to completion. The five warnings had 151–186 active 20 ms blocks each.
The radius-entry trial also identified the invalid 0 and announced Keep
editing with the New warning once. No physical audio device was used.
Check intelligibility with a listener and repeat with VoiceOver.

## U118 · Hear whether the project was saved or opened

After you correct a paste, use **Save as by path** (Ctrl+Alt+S). Type
a new filename and press Enter. Listen for “Project saved” when the
write completes. Ctrl+S should confirm each subsequent save. Use
**Open by path** (Ctrl+Alt+O) with the same filename. “Project opened”
confirms the file loaded. Tab to the front radius, press Down to read
the rear radius and press Right for its gap.

A missing file gives “Open failed”. Saving a new copy over an existing
file gives “Save As failed”. The result announcement contains no path
or design text. As before, the path field, document and detailed errors
can expose local data to a screen reader. Use synthetic projects for tests.

### Repeat the file test

Follow the [isolated Linux setup](#repeat-on-an-isolated-linux-machine)
including `xclip`. From `prototypes/workbench`, run the first command
and set `files_dir` to the directory it prints before running the second.

```sh
bash smoke-orca.sh files target/release/meridian-workbench
env -u TZ python3 -B check-orca.py files "$files_dir"
```

The probe corrects the [rejected paste](#u117--hear-whether-a-paste-changed-the-lens)
and checks the entire JSON project against the example with the two
edits applied. It requires all three save confirmations, the successful
Open and both rear cells with units. A second Open targets a missing
file. Each of the 21 required messages must finish before the next
key, along with any [extra radius readback](#u120--repeat-a-save-after-focus-returns).
In two Linux release trials the save messages produced 41–43 active 20 ms
blocks each. “Project opened” gave 40 and 42. “Open failed” gave 39
and 40. This measures activity at the private virtual output.
Removing one save message or the failure, repeating the old diagnostic
or reversing the radius sign in a test copy all failed the check.

The original build returned focus to the cell after Save As. Both
a successful Open and a failed Open just announced “frame”. A first
experiment announced the first save, but Orca treated the recreated
status object as defunct on subsequent writes. Keeping one status
object across views and clearing its label during requests restored
the announcements. A separate collision check covered Save As failure.
The Mac AccessKit adapter uses the value of the live region. VoiceOver
and listener comprehension still require independent checks.

### U120 · Repeat a save after focus returns

When the workbench returns focus to the edited cell after Ctrl+S,
Orca may read “Surface 2 · rear · Radius mm.” and “-51. Press Enter
to edit.” before “Project saved”. Six seconds between saves cut off
the first confirmation in a [private Debian build](debian-pilot.md#u119--check-the-application-source-before-comparing-packages).
The test now waits 12 seconds after each Ctrl+S. The app adds no delay.

Use the same `files` commands above. The checker accepts the complete
pair before either or both repeated saves, giving 21, 23 or 25 messages.
It checks the requests, playback and audio in the window for each key.
The truncated recording still failed. So did copies with half a pair,
a duplicate success or an unexpected failure inserted into the requests
or playback log.

For a controlled repeat on Linux, use a scratch copy of `smoke-orca.sh`.
Replace the line that starts `"$APP"` in that copy with the following
command. This requires `strace` with syscall delay support. Keep the
private display, audio setup, key sequence and checker unchanged.

```sh
strace -D -f -qq -e trace=flock -P "$PWD/Corrected.json" \
  -e inject=flock:delay_enter=250ms -o "$PWD/locks" "$APP" >app.log 2>&1 &
```

Check for exactly two delayed lock requests in `locks`. The repeated
saves compare the bytes and skip writing an unchanged file, so delaying
disk flushes alone does not exercise this case.

With both lock requests delayed, all 25 messages finished on the
private build from `e3041bf`. Each repeated confirmation produced 42
active 20 ms blocks. The saved file matched the original 21-message
trial byte for byte. Longer pauses throughout the script let the
recorder drift by more than 100 ms. The checker rejected those trials.
Shortening idle gaps elsewhere brought the spread to 84 ms across
178 seconds without changing the 100 ms limit.

In a [separate conflict trial](https://github.com/david-hoffman/meridian-optics/issues/268#issuecomment-7893777635),
another process changed the original on disk. Ctrl+S produced “Save
failed” and preserved that version. Save As created a new copy. After
editing and saving the gap, its backup still held the prior gap. The
reopened copy matched the corrected project from the file test byte
for byte. This check used file contents to identify the destination.

## U121 · Identify the destination after a failed Save As

To hear the [current project path](path-entry.md#u121--which-project-will-save-update),
press Ctrl+Alt+P. Focus moves to **Close**. Its description gives the
full path. Press Escape to return to the grid. Restrict captures to
synthetic projects. The path and folder names appear in speech logs.

Follow the [isolated Linux setup](#repeat-on-an-isolated-linux-machine)
with `xclip`. From `prototypes/workbench` run the first command and
set `location_dir` to the directory it prints. Check the recording
in place. The expected absolute names include that directory.

```sh
bash smoke-orca.sh location target/release/meridian-workbench
env -u TZ python3 -B check-orca.py location "$location_dir"
```

The test saves `Alpha/Lens.json`, requests its path and saves a second
copy as `Beta/Lens.json`. An attempted Save As over the first file
must give “Save As failed”. The next path request must identify Beta.
The clipboard marker must survive both requests. Escape should return
to the rear radius each time. Right then reads the gap.

In the first implementation, a fresh AT-SPI query showed the right
folder each time. Orca spoke only the first path. It still held the
old Close button with the Alpha description and ignored a focus event
for a defunct object. Giving the contents of each new dialog their own
identity keeps that event separate from the previous dialog.

On the Linux release build with Orca 48.1, all 23 targets finished.
The two paths produced 274 and 273 active 20 ms blocks respectively.
The original gap value took 6.41 seconds to read after the cell label.
The test allows 16 seconds after Right. The checker rejected a shorter
capture that ended during the value and two captures with out-of-order
dispatcher times. Copies with the wrong folder, a missing failure or
different file bytes also failed. Listening and VoiceOver remain open.

## U117 · Hear whether a paste changed the lens

Start at the rear radius and paste two tab-separated entries, `-8.125 mm`
and `42.8e+ µm`. The second entry has an unfinished exponent. Press
Enter. Focus stays in the radius field where the paste began. Its
description identifies the bad gap and the outcome of the whole edit.

> row 2, Gap — expected a finite length in m, mm or µm. No cells changed.

Use Orca's **Where Am I** command (keypad Enter on the desktop layout)
to repeat both entries and the error. Escape returns to the original
−50 mm radius. A separate [recovery test](recovery.md#u115--correct-a-rejected-paste-in-a-recovered-copy)
checks the focused description after reopening. Replacing both entries
clears the old diagnostic before Enter. The test then applies the pair
and saves a separate copy.

Follow the [isolated Debian setup](#repeat-on-an-isolated-linux-machine)
and include `xclip` for the private X11 clipboard. Run the capture first.
Set `paste_dir` to the directory it prints before running the check.

```sh
bash smoke-orca.sh paste target/release/meridian-workbench
env -u TZ python3 -B check-orca.py paste "$paste_dir"
```

The old build supplied just the gap diagnostic. With the revised
description, Orca 48.1 requested the complete message automatically
and repeated it on demand. The checker requires the basic Where Am I
handler, both messages and the return to −50 mm, with completed
playback before the next key. Speech Dispatcher substitutes Greek μ
for the micro sign in the units. This measures activity at a private
virtual output. Listener comprehension and VoiceOver remain open.

### Correct several errors without leaving the field

In the rear radius, try `0` and press Enter. Use Ctrl+A to replace it
with each pair below, pressing Enter after each paste. Separate the
values with a tab. Stay in the same field throughout.

| Radius | Gap | What Orca sent to Speech Dispatcher |
| --- | --- | --- |
| `0` | untouched | “row 2, Radius — use Plane for a flat surface” |
| `-8.125 mm` | `42.8e+ µm` | The gap error above, including “No cells changed.” |
| `-7 mm` | `123x` | The same complete error again |
| `-51 mm` | `48 mm` | “−51. Press Enter to edit.” |

In this separate Orca trial, Ctrl+Z brought back the −50 mm announcement.
The automated X11 replay below checks the focused field through AT-SPI.
Each replacement clears the old message before submission. The corrected
pair gives 78.481 µm RMS and one Undo restores the original pair and
39.263 µm RMS. Run from `prototypes/workbench` after a release build.

```sh
AT_SPI_PYTHON=/usr/bin/python3 python3 -B smoke-x11.py --rapid-only \
  --binary target/release/meridian-workbench
```

## U84 · Imaging study chart names

On Linux the two original image names distinguished role, scale and
sampling. Each isolated line had 512 hits, so changing F to d or C
left both names unchanged. A glass trial retained the same project
title on both sides. The new [chart names](imaging-study.md#read-the-chart-with-assistive-technology)
identify the selected data without changing the plot or moving focus.

Install the [Linux X11 dependencies](../prototypes/workbench/README.md)
including the Atspi 2.0 typelib. From `prototypes/workbench`, set
`AT_SPI_PYTHON` to the interpreter with PyGObject. Without this variable
the replay skips the accessibility assertions.

```sh
cargo build --release --locked
export AT_SPI_PYTHON=/usr/bin/python3
for mode in lens-study glass study; do
    python3 smoke-x11.py --binary target/release/meridian-workbench --"$mode"-only
done
```

The checks query the live accessibility tree after editing a singlet,
switching field and wavelength, changing glass, exporting and reopening.
The Rust tests also cover a blocked field, unresolved samples, a
subsampled chart and a long title containing control characters.
These checks establish what the application exposes. They do not test
automatic speech, pronunciation, VoiceOver or independent navigation
by a screen-reader user.

## U124 · Identify the glass after unpinning

Open the Crown study with Ctrl+Shift+I. Use Ctrl+Shift+G and Enter
to try N-F2 after surface 2. Press Ctrl+Shift+R to unpin. Listen to
the single chart with **All** selected, then press Ctrl+Down for **F**.
Both selections should name **Trial · S2 N-F2** before the original title.
At field 2, 0°, the RMS radius is 714.137 µm for 1,536 hits and
782.604 µm for 512 F-line hits. The detector is at z = 103.39 mm.
The combined radius weights F, d and C by 1, 2 and 1 about the common
centroid. See the [glass trial](imaging-study.md#try-another-glass).

Repeat the [isolated setup](#repeat-on-an-isolated-linux-machine)
from `prototypes/workbench`. Use the directory printed by the first
command for `trial_dir`.

```sh
bash smoke-orca.sh trial target/release/meridian-workbench
env -u TZ python3 -B check-orca.py trial "$trial_dir"
```

With **F** selected, press Tab for **Back to editor**, then Insert
plus keypad 7 and five presses of keypad 9. The [paired route](#u94--hear-both-f-line-charts-with-orca)
uses the same desktop keymap. In the original U94 recording, flat
review started on the study title. With the persistent file status
introduced by U118, flat review starts on “status bar” and reaches
the title on the next line. The earlier stops 9 and 11 now reach
the two headings and a radius. The test still requires the full
chart names and completed playback.

On Debian 13 at 1× the old chart omitted the glass from Orca’s request.
The test rejected that capture. The updated request included the trial
surface, glass, title, field, wavelength, radius, scale and sample count.
Two private virtual output captures each recorded 22.10 s of playback,
with 956 and 952 active 20 ms blocks. The paired run completed both
requests with 908 and 921 active blocks. Check independent listening
and VoiceOver separately.

The U84 `--glass-only` replay also exports the single design with F
selected, switches to All and reopens it. The export includes every
wavelength. AT-SPI should again identify S2 N-F2
and F without the live trial prefix. Opening the original pair should
restore both charts and All. On the test display, the unpinned All
image matched the previous build byte for byte.

## U94 · Hear both F-line charts with Orca

Use the [isolated Debian setup](#repeat-on-an-isolated-linux-machine)
below. Run each capture separately and leave the evidence local.
From `prototypes/workbench` with the release executable built,
run the Bash command first. Set `chart_dir` to the evidence
directory it prints before running the Python check.

```sh
bash smoke-orca.sh charts target/release/meridian-workbench
env -u TZ python3 -B check-orca.py charts "$chart_dir"
```

As with the editor routes, a private package root can be the last
argument to the Bash command.

The trial opens the Crown study with Ctrl+Shift+I, opens **Glass**
with Ctrl+Shift+G, confirms the comparison with Enter and selects F
with Ctrl+Down. Tab focuses **Back to editor**. With Orca’s desktop
layout and Num Lock off, Insert plus keypad 7 moves flat review to
the top. Keypad 9 advances a line. On the 1× test display, stops
10 and 12 are the two images in the current build. The test allows
27 seconds for each chart name. Other layouts can change the stop numbers.

| Chart in field 2 at 0° | RMS radius at 486.1327 nm | Playback | Active 20 ms blocks |
| --- | ---: | ---: | ---: |
| Reference · S2 N-BK7 | 37.431 µm | 20.88 s | 906 |
| Current · S2 N-F2 | 782.604 µm | 21.21 s | 916 |

The two requests also identified the ±1250 µm axes and 512 marks
from 512 detector hits. Match Orca’s full request, the dispatcher's
message, start and completion before the next key, and at least 500
active blocks per chart. This ten-second minimum applies only to
the long names at this speech rate. Speech Dispatcher recorded the
Greek letter μ in μm where Orca requested the micro sign µ. The
checker accepts that substitution only in the dispatcher’s chart
units. Some captures had dispatcher timestamps that moved backwards
near a second boundary. For example, a Tab request at 33.002377 s
followed a completion at 33.709150 s within the same minute.
Discard such captures and repeat without modifying the logs.

This demonstrates keyboard navigation through Orca flat review and
activity on a private virtual output. It does not establish a human
listener’s understanding of the glass, decimal values or units.
Automatic announcements and VoiceOver still need separate tests.

## Initial silent probe

- Debian 13 x86-64, Orca 48.1, AT-SPI 2.56.2 and Speech Dispatcher 0.12.0. The native debug workbench ran at 1280 × 820, 1× scale, with Mesa software rendering. The repeated runs used a build with the through-focus plot. Its SHA-256 was `1087b0d633d094ebb231ae33a80d9cb3689687bd132d6f3fb6e84d1547fad377`.
- Each run used a separate Xvfb server, session D-Bus, accessibility bus, disposable HOME and XDG directories, memory-only GSettings and private Speech Dispatcher Unix socket. Orca and its missing dependencies came from locally unpacked Debian packages. Their SHA-256 hashes were checked against the signed Debian archive index. No system packages were installed. Subsequent runs excluded the first run's defunct Orca PID from the existing-instance test. No running screen reader was replaced.
- The active window was focused with xdotool. Scripted X11 pointer and keyboard events were the only controls. The regular Orca executable ran with speech enabled, sound and braille disabled, and a per-run preferences directory. The only enabled speech output was a local text-only module. It received the dispatcher's SPEAK and KEY messages, logged the SSML, and immediately acknowledged them. No physical audio was generated.

## Observations

| Workflow | Observed output |
| --- | --- |
| Click first radius, then Right and Down | “Surface 1 · front · Stop · Radius mm.” and “50. Press Enter to edit.”, then gap 5 and rear gap 49.152542372881356. |
| Enter, 0, Enter, Escape | “Row 1 · Radius entry 50 selected.”, “row 1, Radius — use Plane for a flat surface”, then the radius cell and 50 again. |
| Change first clear semi-diameter to 4 and undo | The cell label identified the clear semi-diameter in mm. The value progressed from 10 to 4 and back to 10 after Ctrl+Z. |
| Keyboard-only startup, successful route | Tab moved through the toolbars and into the table. On a successful run nine presses reached the first radius. Right and Down reached the rear gap. Ctrl+Shift+F reported 48.62540776710226 there. Home and End repeated the front and rear gaps. |

Both runs that started with a click completed, one before and one after the through-focus plot was added. A keyboard-only trial stopped progressing on Save after File and Open had been spoken. Orca recorded a 10.4 s active-window query and subsequent AT-SPI errors reporting “The process appears to be hung.” The frame still showed focus on Save after repeated Tab. Two fresh runs on the same build completed the keyboard-only route, giving two successful traversals in three attempts. The initial `GetItems` warning named `/org/a11y/atspi/cache` in both outcomes.

## Limits of the initial probe

The logs verify the text Orca sent through Speech Dispatcher. Pronunciation, interruption at a natural speech rate, audible quality and independent use by a screen-reader user remain untested. The probe did not establish complete chart, file-dialog or platform coverage. Ctrl+Shift+F announced the changed gap when that cell had focus. When focus remained on the aperture, the new value was heard only after navigating back to the rear gap. The clear semi-diameter editor did not repeat its label on entry in either pointer-started run. The [fixed Linux build](accessibility-lock.md) passed the repeated startup sequence. The following checks address both missing announcements.

## Repeated edits and focus commands

After the [U30 fix](accessibility-lock.md), reusing a removed editor's
accessibility ID still caused Orca to ignore the next aperture editor as
defunct. Each edit now receives a fresh node that persists through
validation, text undo and IME entry. The previous text buffer is released.
A persistent status node can announce a changed focus setting without
moving focus to the last gap. If the gap cell already has focus, the cell
itself supplies the announcement. The value comes directly from the
prescription in the file's length unit. Round-tripping through metres
had changed a 51 mm label to 51.00000000000001 mm.

Three new Linux X11 runs used Orca 48.1, Speech Dispatcher 0.12.0 and the
same private silent output described above. The integration build's
SHA-256 was `ac46fd4795902779df417f2d6b959660fe93e089c2e514721f5a77c5db4e0d14`.

* Opening the same aperture twice announced “Clear semi-diameter entry
  10 selected” both times. With that cell selected, Best RMS, undo and
  Best RMS again produced two “Detector gap 48.62540776710226 mm”
  announcements before moving away.
* The keyboard-only route read the radius error and recovery. At the rear
  gap, Best RMS gave a single cell value. The separate status stayed silent.
* Pointer entry and keyboard edits read the aperture label and new value.
  Best RMS was announced while the aperture still had focus.

All three runs logged the cache warning once. An independent AccessKit test
compared 21 gap commits in m, mm and µm with stored decimal values. All
matched. Audio quality, VoiceOver and independent user testing remain open.

On macOS the pinned [adapter](https://docs.rs/crate/accesskit_macos/0.22.2/source/src/event.rs)
requires a value for a live announcement. The workbench now supplies this
value as well as the label on that platform. Leaving the focused gap cell
does not re-enable an old announcement. Check [native tree
results](../prototypes/workbench/macos/README.md) separately from speech.

The hosted [Mac result](https://github.com/david-hoffman/meridian-optics/actions/runs/49734103941/job/153206909910)
at `e644e0d` verified eight native cells and focus on the selected gap,
its editor and the restored cell. The separate bundled probe repeated
the same checks successfully. Neither probe started VoiceOver.

## U47 · Orca speech through a private virtual output

The Linux workbench produced **recorded speech** during two keyboard
workflows. Orca sent the expected text to Speech Dispatcher. Its eSpeak NG
module generated audio on a private PulseAudio null sink. We recorded that
sink's monitor at 22,050 Hz, mono, signed 16-bit PCM. No microphone, speakers
or existing desktop participated. These tests measure the playback path.
They cannot rate pronunciation, intelligibility or independent use. VoiceOver,
physical devices and the rest of U23 remain open.

The native release executable had SHA-256
`b9090f198b179b1d28c8baf7de52954731bfcfd25836456472b00965e07688c9`.
Both routes ran three times on that build and once more on `cee7b8c`
(SHA-256 `4fb4241604e532d70a3e2aa925c4b1b29f6ec425852400295c22305e679eba7e`).
All eight sessions reached Radius with ten Tab presses. Each logged
one AT-SPI cache warning and no hung-process warning.
The table gives the first pair of results.

| Interaction | Dispatcher event | Duration | Active blocks |
| --- | --- | ---: | ---: |
| Enter 0 as radius, commit and get “use Plane for a flat surface” | End | 3.42 s | 139 |
| Escape restores 50 and the edit prompt | End | 2.19 s | 69 |
| Rear gap 49.152542372881356 and edit prompt | End | 7.55 s | 318 |
| Best RMS at rear gap, 48.62540776710226 and edit prompt | End | 6.77 s | 288 |
| Open the same clear semi-diameter editor twice | End both times | 3.13 and 3.04 s | 131 and 130 |
| Best RMS from that column, then Ctrl+Z during “Detector gap 48.62540776710226 mm” | Stopped | 1.26 s | 51 |
| Best RMS again without moving focus | End | 7.20 s | 314 |

In the final pair the radius error played for 3.34 s (133 active blocks).
Escape restored the value 50 and its edit prompt. Undo interrupted the
detector announcement after 1.29 s (54 blocks). Repeating Best RMS
without moving focus let it finish in 6.55 s (294 blocks).

Durations span dispatcher playback events. Align the monitor
to wall time using the median offset across raw byte counts at keystrokes.
One active block means 20 ms with RMS above −45 dBFS. The largest offset
spread was 32 ms. The figures show activity during each message.
Buffering can move samples across adjacent boundaries. The test does not
identify words from audio. A stop event does not prove instant silence.

### Repeat on an isolated Linux machine

Use an unprivileged user in a disposable **Debian 13 amd64** container
with no sound devices, sessions or host sockets mounted. Include Mesa
software OpenGL, AT-SPI, Bash, Python 3, gdbus, dbus-run-session, xauth,
Xvfb, xdotool, procps and FFmpeg. The tested packages were Orca
48.1-1+deb13u2, AT-SPI 2.56.2-1+deb13u2, Speech Dispatcher 0.12.0-5
including `speech-dispatcher-espeak-ng` and `speech-dispatcher-audio-plugins`,
`libespeak-ng1` and `espeak-ng-data` 1.52.0+dfsg-5, PulseAudio and
`pulseaudio-utils` 17.0+dfsg1-2+b1 and FFmpeg 7:7.1.5-0+deb13u1.

From `prototypes/workbench`, run the two captures **in sequence**.
For packages unpacked privately, append their common extraction root
to each Bash command. The root must contain `usr` and `etc`.

```bash
cargo build --release --locked
bash smoke-orca.sh keyboard target/release/meridian-workbench
bash smoke-orca.sh focus target/release/meridian-workbench
```

The probe starts with an empty environment, private home and XDG paths,
Xvfb at 1×, fresh D-Bus and AT-SPI sessions and a private speech socket.
It rejects a visible user bus or audio devices, disables Pulse autospawn
and verifies only the null sink, its monitor and the private Unix protocol
before recording. Each run prints its private evidence directory.
Compare `orca.log`, `speech.txt` and `monitor.wav`. Keep these files local.

The test used Debian packages unpacked from
[the Debian archive](https://deb.debian.org/debian/) after checking the
signed index and package SHA-256 hashes. These are private test tools.
Retain the package copyright files under `usr/share/doc`, including the
eSpeak NG GPL-3+ and Speech Dispatcher GPL-2+ notices and their individual
exceptions. No binaries, voices, logs or recordings ship with Meridian.

To verify captures without playback, use the evidence directories printed
above as the two paths. Run in the same container with its default time zone.

```bash
env -u TZ python3 -B check-orca.py keyboard "$keyboard_dir"
env -u TZ python3 -B check-orca.py focus "$focus_dir"
```

For editor runs the checker expects this build’s exact keystrokes, including ten
initial Tab presses. It matches Orca’s SSML requests to dispatcher messages
in order and verifies which key triggered each target. It requires the
first detector-gap announcement to stop during undo and the next to
finish. Each target needs at least 30 active blocks. The checker rejects
out-of-order timestamps, unaligned or out-of-range sample counts and
timestamp spread above 100 ms. These thresholds apply to this fixture
and speech rate only.
