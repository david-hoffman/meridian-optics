#!/bin/sh
# Launch only in an isolated X11 server. Do not touch the desktop clipboard.
set -eu
cd "$(dirname "$0")"
unset WAYLAND_DISPLAY AT_SPI_BUS_ADDRESS
export GSETTINGS_BACKEND=memory XDG_CACHE_HOME="$PWD/target/cache"
export LIBGL_ALWAYS_SOFTWARE=1
export WINIT_X11_SCALE_FACTOR=${SCALE:-1}
case "$WINIT_X11_SCALE_FACTOR" in
    1|2) ;;
    *) echo "Use SCALE=1 or SCALE=2" >&2; exit 2 ;;
esac
export SHOTS="$PWD/target/x11-${WINIT_X11_SCALE_FACTOR}x"
mkdir -p "$SHOTS"

exec xvfb-run -a -s '-screen 0 2200x1600x24' dbus-run-session -- sh -eu <<'PROBE'
if [ -n "${AT_SPI_PYTHON:-}" ]; then
    gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
        --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>'
fi
target/debug/meridian-grid &
app=$!
trap 'kill "$app" 2>/dev/null || true' EXIT
window=$(timeout 20 xdotool search --sync --onlyvisible --pid "$app" --name "Meridian Optics" | head -1)
test -n "$window"
xdotool windowfocus --sync "$window"
xdotool mousemove 2100 1500
sleep 0.5
capture() {
    sleep 0.25
    import -window "$window" "$SHOTS/$1.png"
}
expect_value() {
    printf 'pending' | xclip -selection clipboard
    xdotool key ctrl+c
    for _ in $(seq 1 20); do
        actual=$(timeout 1 xclip -o -selection clipboard || true)
        if [ "$actual" = "$1" ]; then return; fi
        sleep 0.1
    done
    echo "Expected '$1', copied '$actual'" >&2
    exit 1
}
capture prescription
expect_value 50
xdotool key End Right
sleep 0.25
expect_value 12.5
printf '4.125' | xclip -selection clipboard
xdotool key ctrl+v
sleep 0.15
xdotool key Return
sleep 0.15
expect_value 4.125
capture last-row
if [ -n "${AT_SPI_PYTHON:-}" ]; then
    "$AT_SPI_PYTHON" check_atspi.py
fi
xdotool key Home Left
sleep 0.25
xdotool key Return 8 Return
capture invalid
xdotool key Escape
expect_value 50
scale=$WINIT_X11_SCALE_FACTOR
xdotool windowsize --sync "$window" $((640 * scale)) $((480 * scale))
sleep 0.3
xdotool mousemove --window "$window" $((124 * scale)) $((190 * scale)) click --repeat 2 --delay 100 1
sleep 0.15
xdotool key 6 1 Return
sleep 0.15
expect_value 61
xdotool key Right
expect_value 3
xdotool key Right Right Right
xdotool key Return
sleep 0.15
setxkbmap us -variant intl
xdotool key dead_acute e t a l o n Return
sleep 0.15
expect_value étalon
xdotool mousemove 2100 1500
capture narrow
echo "Linux X11 grid smoke checks passed"
PROBE
