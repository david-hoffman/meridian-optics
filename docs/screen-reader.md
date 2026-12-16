# U23 Linux screen-reader probe

Orca reached and read the prescription, including exact numbers, validation help, changes and undo. **Keyboard-only startup traversal was intermittent.** The AT-SPI cache warning appeared in every tested session. It did not prevent the successful runs, and these tests cannot establish that it caused the stall.

See the [queued-writer investigation](accessibility-lock.md) for the reproduced Linux deadlock, focused fix and repeat tests.

## What ran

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

## Limits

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
