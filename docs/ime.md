# U22 · Candidate selection and cancellation on Linux X11

The native grid passed both input checks on Debian 13 x86-64 with Fcitx 5.1.12, its XIM frontend, classic candidate UI, Pinyin 5.1.8 and libime 1.1.10. The separate glyph check failed with the default egui font set. The candidate panel rendered Chinese correctly but the grid showed two hollow boxes for the committed characters. The private clipboard returned the original Unicode text exactly.

The test used a 1200 × 800 private Xvfb display, a new D-Bus session, disposable HOME and XDG directories, 1× scaling and CPU OpenGL. The grid had 1,000 × 680 logical pixels. Only explicitly listed Fcitx add-ons were enabled. No cloud input, shared clipboard, host keyboard, user settings or desktop screenshots were involved. The engine logged a missing desktop portal and empty first-use Pinyin history. The native XIM server registered and candidate selection worked independently of the portal. The initial binary SHA-256 was `4835a373ba778756a237678ed24b84ae97c0c635547d5fea7f304c0705609367`.

| Step in row 200, Note | Observation |
| --- | --- |
| Enter `ok` using the US layout, activate Pinyin and type `nihao` | Fcitx displayed a 347 × 64 candidate window near the editor. The first candidate was 你好. |
| Press Escape while composing | The Fcitx window disappeared. The grid kept the active draft. Switching to the US layout, appending `x` and pressing Enter yielded `okx` on copy. No composition text leaked into the committed value. |
| Reopen the cell and enter `guangxue` with Pinyin | A 344 × 64 popup presented seven candidates. The first was 光学. |
| Press 1, switch back to keyboard-us and press Enter | The popup closed, then copying the committed cell returned 光学. Both Han characters were missing on screen. |

The X11 test checks these two inputs in the grid Note editor. See [U57 and U58](path-entry.md#u57-and-u58--pinyin-on-wayland) for the integrated Wayland path field. macOS candidate handling, physical keyboards, other input engines and text shaping remain separate tests.

## Reproduction

Build the standalone grid first. Use Debian packages Xvfb, xauth, xdotool, xclip, x11-utils, dbus-daemon, ImageMagick, software OpenGL, fcitx5, fcitx5-modules, fcitx5-pinyin and their data dependencies. A CJK-capable system font is needed for legible Fcitx suggestions. Keep the shell commands together so no simulated input can target an existing display. The measured run used binaries extracted under a disposable prefix from Debian's signed trixie package index. These commands assume the same tools are installed on a clean test machine.

```bash
set -eu
grid="$PWD/prototypes/grid/target/debug/meridian-grid"
test -x "$grid"
export grid
scratch=$(mktemp -d)
cd "$scratch"
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET DBUS_SESSION_BUS_ADDRESS DBUS_SYSTEM_BUS_ADDRESS AT_SPI_BUS_ADDRESS XAUTHORITY
export HOME="$PWD/home" TMPDIR="$PWD/temp" XDG_RUNTIME_DIR="$PWD/run"
export XDG_CONFIG_HOME="$PWD/config" XDG_DATA_HOME="$PWD/data"
export XDG_CACHE_HOME="$PWD/cache" XDG_STATE_HOME="$PWD/state"
mkdir -p home temp run config/fcitx5 data cache state
chmod 700 run
export LANG=C.UTF-8 LC_ALL=C.UTF-8 XMODIFIERS=@im=fcitx
export GSETTINGS_BACKEND=memory LIBGL_ALWAYS_SOFTWARE=1 WINIT_X11_SCALE_FACTOR=1 XDG_SESSION_TYPE=x11
cat > fixture-profile <<'PROFILE'
[Groups/0]
Name=Default
Default Layout=us
DefaultIM=pinyin

[Groups/0/Items/0]
Name=keyboard-us
Layout=

[Groups/0/Items/1]
Name=pinyin
Layout=

[GroupOrder]
0=Default
PROFILE
xvfb-run -a -s '-screen 0 1200x800x24 -nolisten tcp' dbus-run-session -- bash <<'PROBE'
set -eu
test "$HOME" = "$PWD/home" && test "$XDG_RUNTIME_DIR" = "$PWD/run"
test -n "$DISPLAY" && test -f "$XAUTHORITY" && test -n "$DBUS_SESSION_BUS_ADDRESS"
export XDG_DATA_HOME=$(mktemp -d "$PWD/user-data.XXXXXXXX")
cp fixture-profile config/fcitx5/profile
fcitx5 -D --ui classicui --disable all --enable keyboard,pinyin,xcb,xim,classicui,punctuation,dbus,dbusfrontend > fcitx.log 2>&1 &
ime=$!
trap 'fcitx5-remote -e || true; wait "$ime" || true' EXIT
gdbus wait --session org.fcitx.Fcitx5 --timeout 10
sleep .5
xprop -root XIM_SERVERS | grep '@server=fcitx'
"$grid" >app.log 2>&1 &
app=$!
trap 'kill "$app" 2>/dev/null || true; wait "$app" || true; fcitx5-remote -e || true; wait "$ime" || true' EXIT
w=$(timeout 10 xdotool search --sync --onlyvisible --pid "$app" --name 'Meridian Optics' | head -1)
test -n "$w"; xdotool windowfocus --sync "$w"; xdotool mousemove 1150 750
sleep .55
function keys() { test "$(xdotool getwindowfocus)" = "$w"; xdotool key --clearmodifiers --delay 120 "$@"; sleep .25; }
function grab() { sleep .25; import -window root "$1.png"; }
function expect_value() {
    printf pending | xclip -i -selection clipboard
    keys ctrl+c
    actual=$(timeout 1 xclip -o -selection clipboard)
    printf 'Copied %s\n' "$actual"
    test "$actual" = "$1"
}
function choose() {
    fcitx5-remote -s "$1"
    sleep .4
    test "$(fcitx5-remote -n)" = "$1"
}
function candidates() {
    local id
    id=$(timeout 5 xdotool search --sync --onlyvisible --name '^Fcitx5 Input Window$' | head -1)
    test -n "$id"
    xwininfo -id "$id" | grep -E 'Window id|Width:|Height:|Map State'
    grab "$1"
}
function hidden() {
    sleep .3
    if xdotool search --onlyvisible --name '^Fcitx5 Input Window$'; then echo "Unexpected popup"; exit 1; fi
}
keys End Right Right Right Right Return
choose keyboard-us
keys o k
choose pinyin
keys n i h a o
candidates cancel-list
keys Escape
hidden
grab cancelled
choose keyboard-us
keys x Return
expect_value okx

keys Return
choose pinyin
keys g u a n g x u e
candidates selected-list
keys 1
hidden
choose keyboard-us
keys Return
grab committed
expect_value '光学'
PROBE
printf 'Private test evidence in %s\n' "$scratch"
```

## U24 · Restoring the missing glyphs

Both prototypes now try a [local font](../prototypes/shared/system_fonts.rs)
after egui's built-in faces. The loader checks for the four characters in
the exercise. Debian and Ubuntu can use `fonts-noto-cjk`. The macOS
probe tries PingFang, STHeiti and Arial Unicode in system locations.
There is no downloaded or bundled font. If no known face passes, input
still works but the missing characters can appear as boxes. This is a
limited fallback for the tested characters. It does not establish general
script coverage, correct shaping or physical macOS composition.

The repeat on X11 used Noto Sans CJK, face 2, from a privately extracted
Debian package. Only the first search path was changed in the test build.
After cancellation the text remained `okx`. The candidate list and
clipboard check for 光学 passed and the row now showed both characters.
One intermediate attempt timed out waiting for the candidate window.
A pixel comparison of the two committed frames found 245 changed pixels
confined to the Note cell in row 200. The independent check also found
four distinct glyphs and unchanged number widths and row heights in
both families. To repeat the metrics test in either prototype with Noto
installed, run the following.

```sh
cargo test --locked -- local_face_covers_the_ime_sample --ignored
```

The loader skips unavailable, unsupported or oversized files. The 64 MiB
limit applies to each candidate file. Font parsing can temporarily keep
another copy of the data. The fallback relies on installed system files
and the ordinary unwind build for rejecting parser panics.

A separate debug harness for each locked desktop dependency graph
measured the installation call and first egui pass laying out 光学你好
at 14 pt in both font families. Each condition used 31 fresh processes
and a warm filesystem cache on Debian 13 x86-64.

| Component | Median install | Median first pass | Median combined | Combined with no matching file |
| --- | ---: | ---: | ---: | ---: |
| Grid | 20.00 ms | 9.74 ms | 30.19 ms | 1.40 ms |
| Workbench | 20.79 ms | 9.42 ms | 29.61 ms | 1.39 ms |

These measurements isolate font handling from creating a native window.
Both builds selected Noto face 2 and rendered four distinct atlas glyphs
per family versus one repeated replacement with all paths absent.

## U68 · Compose a prescription value

In the singlet, edit the front radius to **51** without applying it.
Select both digits. While Pinyin offers candidates, **Composing**
shows the provisional text separately. The selected value stays 51,
Apply is disabled and the grid and plots still use the original 50 mm.
An earlier build could overwrite the selection and the crash recovery
file before the input method confirmed a candidate.

![The selected radius draft stays at 51 while Pinyin offers 光学](screenshots/radius-wayland.png)

1. Enter `nihao` and cancel the suggestion with Escape. Copy the
   selection. It should still be `51`.
2. Enter `guangxue` and select **光学**. The candidate now replaces
   the selection as draft text. Confirming a candidate never applies
   a lens change in the same redraw.
3. Switch to ordinary keyboard entry and press Enter. The field reports
   that a finite length in m, mm or µm is required. Local Undo restores
   `51`. Escape in the field returns to 50 mm and clears recovery.

Use the [two-scale Wayland procedure](path-entry.md#reproduce-the-check).
The script checks the focused entry, selection, separate candidate label,
recovery text and original model. Each candidate stays open beyond two
recovery delays. It then saves a copy of the original project. The
Rust tests also use numeric candidates, cancel on focus change, read
a recovery record back from disk and check the exact applied value.

The native X11 test at 1280 × 820 and 510 × 570 passed with the external
XIM candidate window. That route did not expose the inline preedit
problem. Native Wayland did. These private sessions do not qualify
physical keyboards, other input engines or macOS.
