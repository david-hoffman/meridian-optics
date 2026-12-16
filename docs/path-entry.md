# Confirm a project path

Use **File → Open by path** or **Save as by path**. The shortcuts
are Ctrl + Alt + O and Ctrl + Alt + S. On macOS use Command and Option.
A folder and filename such as `Lenses/Étalon.json` are relative to the
working directory. Use a full path if you are unsure which directory
the launcher uses. No shell expands a tilde or variable.

1. Enter a name. If an input method offers candidates, confirm one or
   dismiss it. A candidate remains separate from the confirmed text.
2. Check the complete name. Press Enter in the field or Tab to the action
   and press Space. Cancel or Escape dismisses the dialog. An input method
   may consume the first Escape to cancel composition.
3. A rejected paste leaves your previous text in place. Edit the field
   to clear the warning. Undo stays within this instance of the dialog.

![A selected Unicode name in Save As after a Pinyin commit](screenshots/path-entry.png)

The image shows the filename before adding `.json`. Rendering Chinese
characters needs an installed [system font](ime.md). The typed field
accepts at most 4,096 UTF-8 bytes. Blank names, control characters,
line and paragraph separators and bidirectional formatting controls
are rejected. Ordinary spaces and Unicode letters are preserved. An
operating system can reject a shorter name. The native chooser is
separate. The existing [file safeguards](storage.md) still apply after
either route selects a path.

## U50 verification

An Open dialog could restore the contents of a cancelled Save As through
Undo, and the reverse could create a new file. Preedit could enter an
unconfirmed name. A single-line text box could also replace a pasted
newline with a space. The shared [path editor](../prototypes/workbench/src/path_entry.rs)
now owns a fresh text history and checks input before the single-line
widget processes it. Edits, paste and candidate changes block submission
for the frame, including repeated layout passes. A simultaneous Cancel
wins over Enter. Folder replacements use a Unicode character offset
for the insertion point and start a fresh history.

From [the workbench](../prototypes/workbench/README.md), after the debug
build, run the first three commands. The last command adds the
[Pinyin test dependencies](beam.md).

```sh
cargo test --locked --offline -- dialogs::tests path_entry::tests
python3 smoke-x11.py --paths-only
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --paths-only
AT_SPI_PYTHON=/usr/bin/python3 python3 smoke-x11.py --paths-only --ime
```

The Linux walkthrough alternates Open and Save As, waits for an undo
checkpoint, tries to recover a discarded name and rejects multiline
paste. It checks that modified Space cannot submit and plain Space
saves the corrected project. With XIM it also cancels one Pinyin
candidate, commits 光学 and verifies the file `Étalon光学.json` against
the original example. These runs exercise the X11 input path. Physical
macOS input methods, VoiceOver and affirmative system sheet selection
still require separate tests.
