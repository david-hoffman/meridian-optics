#!/bin/bash
# Optional U47 probe for a disposable Debian 13 amd64 container. See docs/screen-reader.md.
set -eu
case ${1:-} in keyboard|focus|charts|trial|paste|files|location|discard|cleanup) ;; *) echo "usage: $0 keyboard|focus|charts|trial|paste|files|location|discard|cleanup executable [package-root]" >&2; exit 2;; esac
app=$(realpath -e "${2:?missing workbench binary}")
root=$(realpath -e "${3:-/}")
exec env -i PATH=/usr/bin:/bin LANG=C.UTF-8 APP="$app" ROOT="$root" MODE="$1" bash <<'SETUP'
set -eu -o pipefail
umask 077
for dev in /dev/{snd,dsp*,audio*} /run/user/"$UID"/{bus,pulse/native,pipewire-*}; do
    if test -e "$dev"; then echo "Use a container without audio or user services" >&2; exit 1; fi
done
test "$UID" -ne 0
d=$(mktemp -d /tmp/meridian-speech.XXXXXXXX)
cd "$d"
echo "Evidence in $d"
mkdir home tmp run cache data config state log bin conf conf/modules
export HOME="$d/home" TMPDIR="$d/tmp" XDG_RUNTIME_DIR="$d/run" XDG_CONFIG_HOME="$d/config"
export XDG_DATA_HOME="$d/data" XDG_STATE_HOME="$d/state" XDG_CACHE_HOME="$d/cache"
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$d/absent" GSETTINGS_BACKEND=memory
export XDG_SESSION_TYPE=x11 WINIT_X11_SCALE_FACTOR=1 LIBGL_ALWAYS_SOFTWARE=1
p=${ROOT%/}/usr
lib=$p/lib/x86_64-linux-gnu
export PULSE_MODULES="$p/lib/pulse-17.0+dfsg1/modules"
export LD_LIBRARY_PATH="$PULSE_MODULES:$lib:$lib/pulseaudio"
export PATH="$d/bin:$p/bin:$PATH" PYTHONPATH="$p/lib/python3/dist-packages" PYTHONDONTWRITEBYTECODE=1
export GI_TYPELIB_PATH="$lib/girepository-1.0" XDG_DATA_DIRS="$p/share:/usr/share"
export SPEECHD_PLUGIN_DIR="$lib/speech-dispatcher" ESPEAK_DATA_PATH="$lib" LOUIS_TABLEPATH="$p/share/liblouis/tables"
# Container PID 1 may retain a defunct Orca. Ignore zombies only. Never replace another reader.
printf '%s\n' '#!/bin/sh' 'exec /usr/bin/pgrep --runstates D,R,S,T,t,I "$@"' >bin/pgrep
chmod 700 bin/pgrep
if pgrep -u "$UID" -x orca; then
    echo "Orca already running" >&2
    exit 1
elif test "$?" -ne 1; then
    echo "Unable to check for an existing Orca process" >&2
    exit 1
fi
export GST_AUDIO_SINK=fakesink SDL_AUDIODRIVER=dummy ALSA_CONFIG_PATH="$d/asound.conf"
echo 'pcm.!default { type null }' >asound.conf
export PULSE_SERVER="unix:$d/run/native" PULSE_SINK=meridian PULSE_SOURCE=meridian.monitor
export PULSE_COOKIE="$d/run/cookie" PULSE_CLIENTCONFIG="$d/client.conf"
head -c 256 /dev/urandom > "$PULSE_COOKIE"
echo 'autospawn = no' >client.conf
export SPEECHD_ADDRESS="unix_socket:$d/run/speech.sock" SPEECHD_CMD=/usr/bin/false
ln -s "$p/lib/speech-dispatcher-modules/sd_espeak-ng" bin/
cp "$ROOT/etc/speech-dispatcher/modules/espeak-ng.conf" conf/modules/
cat >conf/speechd.conf <<CONF
CommunicationMethod "unix_socket"
SocketPath "$d/run/speech.sock"
LogDir "$d/log"
LogLevel 5
AudioOutputMethod "pulse"
AddModule "espeak-ng" "sd_espeak-ng" "espeak-ng.conf"
DefaultModule espeak-ng
CONF
exec xvfb-run -a -s '-screen 0 1560x980x24 -nolisten tcp' dbus-run-session -- bash <<'SESSION'
set -eu -o pipefail
test -n "$DISPLAY" && test -f "$XAUTHORITY" && test -n "$DBUS_SESSION_BUS_ADDRESS" || exit 1
cleanup() {
    for pid in "${app:-}" "${reader:-}" "${server:-}" "${rec:-}" "$pulse"; do
        if test -n "$pid"; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi
    done
}
pulseaudio -n -p "$PULSE_MODULES" --daemonize=no --high-priority=no --realtime=no --exit-idle-time=-1 \
    --disable-shm=yes --disallow-module-loading --fail --log-level=info --log-target=stderr \
    -L 'module-null-sink sink_name=meridian format=s16le channels=1 rate=22050' \
    -L "module-native-protocol-unix socket=$PWD/run/native auth-cookie=$PULSE_COOKIE" >pulse.log 2>&1 &
pulse=$!
trap cleanup EXIT
for i in {1..100}; do test -S run/native && break; sleep .05; done
test -S run/native
for list in modules sinks sources; do pactl -s "$PULSE_SERVER" list short "$list" >"$list"; done
test "$(cut -f2 modules)" = "$(printf 'module-null-sink\nmodule-native-protocol-unix')"
test "$(cut -f2 sinks)" = meridian
test "$(cut -f2 sources)" = meridian.monitor
parec -s "$PULSE_SERVER" -d meridian.monitor --rate=22050 --format=s16le --channels=1 \
    --latency-msec=20 --process-time-msec=10 --raw >monitor.raw &
rec=$!
for i in {1..100}; do test -s monitor.raw && break; sleep .05; done
test -s monitor.raw
speech-dispatcher --run-single -l 5 -L "$PWD/log" -C "$PWD/conf" -m "$PWD/bin" -t 0 \
    -S "$PWD/run/speech.sock" -P "$PWD/run/pid" >server.log 2>&1 &
server=$!
for i in {1..160}; do test -S run/speech.sock && break; sleep .05; done
test -S run/speech.sock
timeout 8 spd-say -O | grep -F espeak-ng
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>'
orca --debug-file "$PWD/orca.log" --user-prefs "$PWD/settings" --disable braille,sound --enable speech >reader.log 2>&1 &
reader=$!
sleep 3
launch=()
if test "$MODE" = cleanup; then
    # Only this child and only its private recovery directory. Keep tracing
    # through the successful retry, leaving the project directory untouched.
    journal="$XDG_DATA_HOME/meridian-optics/recovery-v1"
    mkdir -m 700 -p "$journal"
    launch=(strace -D -f -yy -qq -P "$journal" -e trace=fsync
            -e inject=fsync:error=EIO:when=2..3 -o "$PWD/sync.trace")
fi
"${launch[@]}" "$APP" >app.log 2>&1 &
app=$!
win=$(timeout 15 xdotool search --sync --onlyvisible --pid "$app" | head -1)
timeout -k 2 10 xdotool windowfocus --sync "$win"
xdotool mousemove 1500 905
sleep 2
mark() {
    for pid in "$reader" "$app" "$pulse" "$server" "$rec"; do kill -0 "$pid"; done
    test "$(xdotool getwindowfocus)" = "$win"
    echo "$(date +%s.%N) $(wc -c <monitor.raw) $*" >>events
}
key() {
    mark key "$2"
    xdotool key --delay 90 "$2"
    sleep "$1"
}
path_choice() {
    key 5 "$1"
    printf '%s' "$2" | xclip -selection clipboard -in
    key 5 ctrl+v
    key 10 Return
}
if test "$MODE" = files || test "$MODE" = location; then
    # Avoid an Orca event race while the window is gaining focus. The tenth
    # Tab reaches the front radius on this fixture. Its log line may
    # still be buffered here. Check the utterance in the completed capture.
    for i in {1..10}; do key .9 Tab; done
    sleep 6
elif test "$MODE" != charts && test "$MODE" != trial && test "$MODE" != discard && test "$MODE" != cleanup; then
    for i in {1..24}; do
        key .75 Tab
        if grep -q 'SPEECH: .*Radius mm' orca.log; then break; fi
    done
    grep -q 'SPEECH: .*Radius mm' orca.log
fi
if test "$MODE" = keyboard; then
    sleep 7
    key 4 Return
    key 2 0
    key 7 Return
    key 6 Escape
    key .65 Right
    key 10 Down
    key 10 ctrl+shift+f
elif test "$MODE" = cleanup; then
    path_choice ctrl+alt+s "$PWD/Focus.json"
    test -s Focus.json
    # Let the full gap finish before Save and both cleanup retries.
    key 10 ctrl+shift+f
    key 12 ctrl+s
elif test "$MODE" = discard; then
    # Start from window focus. Allow each button and its description
    # to finish before the next key. Escape never discards the change.
    key 9 ctrl+shift+f
    key 9 ctrl+n
    key 9 Tab
    key 9 shift+Tab
    key 3 Escape
    key 9 ctrl+alt+o
    key 3 Escape
    key 9 ctrl+n
    key 3 Escape
elif test "$MODE" = paste; then
    # In this private display, reject a two-cell edit from the rear radius.
    # Compare automatic speech with Orca's Where Am I command on the entry.
    key 7 Down
    printf -- '-8.125 mm\t42.8e+ µm' | xclip -selection clipboard -in
    key 9 ctrl+v
    key 13 Return
    key 16 KP_Enter
    key 8 Escape
elif test "$MODE" = files; then
    # Repair both cells, save a new JSON copy, reopen it, read both cells,
    # then exercise a failed Open. Leave time for each Orca utterance.
    key 8 Down
    printf -- '-8.125 mm\t42.8e+ µm' | xclip -selection clipboard -in
    key 6 ctrl+v
    key 10 Return
    key 2 ctrl+a
    printf -- '-51 mm\t48 mm' | xclip -selection clipboard -in
    key 6 ctrl+v
    key 10 Return
    path_choice ctrl+alt+s Corrected.json
    for i in {1..100}; do test -s Corrected.json && break; sleep .1; done
    test -s Corrected.json
    # Keep the same status object alive between identical completions.
    # A focus readback plus the confirmation can take over six seconds.
    # Keep quiet gaps elsewhere short to limit recorder clock drift.
    key 12 ctrl+s
    key 12 ctrl+s
    path_choice ctrl+alt+o Corrected.json
    for i in {1..10}; do key .9 Tab; done
    sleep 6
    key 8 Down
    key 8 Right
    path_choice ctrl+alt+o Absent.json
elif test "$MODE" = location; then
    location() {
        printf 'local clipboard sentinel' | xclip -selection clipboard -in
        key 20 ctrl+alt+p
        test "$(xclip -selection clipboard -o)" = 'local clipboard sentinel'
        key 7 Escape
    }
    mkdir Alpha Beta
    key 8 Down
    path_choice ctrl+alt+s Alpha/Lens.json
    test -s Alpha/Lens.json
    location
    path_choice ctrl+alt+s Beta/Lens.json
    test -s Beta/Lens.json
    path_choice ctrl+alt+s Alpha/Lens.json
    location
    # Leave time to read all 15 decimal places of the original gap.
    key 16 Right
elif test "$MODE" = focus; then
    key .7 Right
    key .7 Right
    key 6 Right
    key 5 Return
    key 1 Escape
    key 5 Return
    key 6 Escape
    key 1.35 ctrl+shift+f
    key 4 ctrl+z
    key 12 ctrl+shift+f
else
    # Pin the Crown glass swap and isolate F. Start flat review at
    # the top of the study. Leave time for each full chart name.
    key 2 ctrl+shift+i
    key 1 ctrl+shift+g
    key 2 Return
    if test "$MODE" = trial; then key 1 ctrl+shift+r; fi
    key 1 ctrl+Down
    key 1 Tab
    key 1 Insert+KP_Home
    if test "$MODE" = trial; then
        for i in {1..4}; do key .5 KP_Page_Up; done
        key 29 KP_Page_Up
    else
        for i in {1..9}; do key .5 KP_Page_Up; done
        key 27 KP_Page_Up
        key .7 KP_Page_Up
        key 27 KP_Page_Up
    fi
fi
mark finish
if test "$MODE" = files || test "$MODE" = location; then
    grep -q 'SPEECH: .*Radius mm' orca.log
fi
kill "$rec"
wait "$rec" || true
unset rec
ffmpeg -nostdin -v error -f s16le -ar 22050 -ac 1 -i monitor.raw -c:a pcm_s16le monitor.wav
grep -F 'application.name = "speech-dispatcher-espeak-ng"' pulse.log
if grep -q 'The process appears to be hung' orca.log; then exit 1; fi
grep -E 'MSG before index marking|INDEX MARK: __spd_(begin|end|stopped)' log/speech-dispatcher.log \
    | sed -E 's/<[^>]+>//g' >speech.txt
echo "Capture complete. Compare orca.log, speech.txt and monitor.wav before reporting."
SESSION
SETUP
