#!/usr/bin/env python3
"""Exercise the native binary on a private headless Wayland display."""

from contextlib import ExitStack
import json
import os
from pathlib import Path
import socket
from struct import pack, unpack, unpack_from
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

TARGET = Path(__file__).resolve().parent / "target"
SHOTS = TARGET / "wayland"


def wait_for(probe, description):
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        result = probe()
        if result:
            return result
        time.sleep(0.1)
    raise RuntimeError(f"Timed out waiting for {description}. See logs under {SHOTS}")


def run(*command):
    return subprocess.check_output(command, timeout=5, text=True)


def stop(process):
    process.terminate()
    try:
        process.wait(timeout=3)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def pointer(connection):
    # A headless seat starts without pointer capability. Keep a virtual
    # pointer alive while the app subscribes to wl_pointer and during clicks.
    # Wayland core wire format and wlr-virtual-pointer-unstable-v1, version 1.
    def send(target, opcode, payload=b""):
        header = ((8 + len(payload)) << 16) | opcode
        connection.sendall(pack("II", target, header) + payload)

    send(1, 1, pack("I", 2))  # display.get_registry
    send(1, 0, pack("I", 3))  # display.sync
    interface = b"zwlr_virtual_pointer_manager_v1\0"
    while True:
        target, header = unpack("II", connection.recv(8, socket.MSG_WAITALL))
        size, opcode = header >> 16, header & 0xffff
        data = connection.recv(size - 8, socket.MSG_WAITALL)
        if target == 3:
            raise RuntimeError("Compositor lacks the wlr virtual pointer protocol")
        if target == 2 and opcode == 0 and data[8:-4].rstrip(b"\0") == interface[:-1]:
            name = unpack_from("I", data)[0]
            padded = interface.ljust((len(interface) + 3) & ~3, b"\0")
            send(2, 0, pack("II", name, len(interface)) + padded + pack("II", 1, 4))
            send(4, 0, pack("II", 0, 5))  # create_virtual_pointer
            break

    def event(opcode, *args):
        milliseconds = int(time.monotonic() * 1000) & 0xffffffff
        send(5, opcode, pack("I" * (len(args) + 1), milliseconds, *args))
        send(5, 4)  # frame

    def double_click(x, y, width, height):
        event(1, x, y, width, height)  # motion_absolute
        time.sleep(0.15)
        for _ in range(2):
            event(2, 0x110, 1)  # BTN_LEFT pressed
            time.sleep(0.05)
            event(2, 0x110, 0)
            time.sleep(0.09)

    return double_click


def session(runtime, stack):
    def launch(log, *command):
        stream = stack.enter_context((SHOTS / log).open("w"))
        process = subprocess.Popen(command, stdout=stream, stderr=stream)
        stack.callback(stop, process)
        return process

    for name in ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "SWAYSOCK", "AT_SPI_BUS_ADDRESS"):
        os.environ.pop(name, None)
    os.environ.update(
        XDG_RUNTIME_DIR=str(runtime),
        WLR_BACKENDS="headless", WLR_RENDERER="pixman", LIBGL_ALWAYS_SOFTWARE="1",
    )
    atspi = os.environ.get("AT_SPI_PYTHON")
    if atspi:
        run("gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path",
            "/org/a11y/bus", "--method", "org.freedesktop.DBus.Properties.Set",
            "org.a11y.Status", "IsEnabled", "<true>")
    config = runtime / "sway.conf"
    config.write_text("xwayland disable\nswaybg_command -\ndefault_border none\noutput * mode 1000x680\n")
    launch("sway.log", "sway", "-c", config)

    def find_socket(pattern):
        return wait_for(lambda: next((p for p in runtime.glob(pattern) if p.is_socket()), None), pattern)

    os.environ["SWAYSOCK"] = str(find_socket("sway-ipc.*.sock"))
    display = find_socket("wayland-*")
    os.environ["WAYLAND_DISPLAY"] = display.name
    # Keep a keyboard attached between wtype commands, including while
    # Smithay negotiates clipboard ownership for the seat.
    launch("keyboard.log", "wtype", "-s", "120000", "-k", "F5")
    connection = stack.enter_context(socket.socket(socket.AF_UNIX))
    connection.settimeout(3)
    connection.connect(str(display))
    click = pointer(connection)

    def devices_ready():
        devices = json.loads(run("swaymsg", "-rt", "get_inputs"))
        return {"keyboard", "pointer"} <= {device["type"] for device in devices}

    wait_for(devices_ready, "virtual keyboard and pointer")
    app = launch("grid.log", TARGET / "debug" / "meridian-grid")

    def focused(width, height):
        if app.poll() is not None:
            raise RuntimeError(f"Grid exited early. See {SHOTS / 'grid.log'}")
        nodes = [json.loads(run("swaymsg", "-rt", "get_tree"))]
        while nodes:
            node = nodes.pop()
            if node["focused"] and node.get("pid") == app.pid:
                return node["shell"] == "xdg_shell" and (
                    node["rect"]["width"], node["rect"]["height"]
                ) == (width, height)
            nodes.extend(node["nodes"])
        return False

    wait_for(lambda: focused(1000, 680), "native xdg_shell surface")
    print(f"Focused xdg_shell grid PID {app.pid} on private Wayland display")
    capture("initial", 1000, 680)
    expect_copy("50")
    keys("-k", "End", "-k", "Right")
    expect_copy("12.5")
    paste("4.125")
    capture("last-row", 1000, 680)
    if atspi:
        print(run(atspi, TARGET.parent / "check_atspi.py").strip())

    keys("-k", "Home", "-k", "Left", "-s", "150", "-k", "Return", "8", "-s", "100", "-k", "Return")
    capture("invalid", 1000, 680)
    keys("-k", "Escape")
    expect_copy("50")

    run("swaymsg", "output * mode 1280x960 scale 2")
    wait_for(lambda: focused(640, 480), "resized 2× grid")
    time.sleep(0.4)
    click(124, 190, 640, 480)
    keys("-d", "50", "61", "-s", "100", "-k", "Return")
    expect_copy("61")
    keys("-k", "Right")
    expect_copy("3")
    keys("-k", "Right", "-k", "Right", "-k", "Right")
    paste("Étalon ± 2 µm")
    capture("narrow-2x", 1280, 960)
    print("Wayland navigation, clipboard, rollback, scaling and pointer checks passed")


def keys(*sequence):
    run("wtype", "-s", "100", *sequence, "-s", "120")


def put_clipboard(value):
    subprocess.run(["wl-copy", value], check=True, timeout=3)
    wait_for(lambda: run("wl-paste", "-n") == value, "clipboard ownership")
    time.sleep(0.15)


def paste(value):
    put_clipboard(value)
    keys("-M", "ctrl", "-s", "80", "-k", "v", "-m", "ctrl", "-s", "200", "-k", "Return")
    expect_copy(value)


def expect_copy(expected):
    # A stale paste target must never count as a successful copy.
    put_clipboard("pending")
    keys("-M", "ctrl", "-s", "80", "-k", "c", "-s", "80", "-m", "ctrl")
    wait_for(lambda: run("wl-paste", "-n") == expected, f"clipboard value {expected!r}")


def capture(name, width, height):
    time.sleep(0.3)
    path = SHOTS / f"{name}.png"
    run("grim", path)
    with path.open("rb") as png:
        if unpack_from(">II", png.read(24), 16) != (width, height):
            raise RuntimeError(f"Unexpected output resolution for {path}")


if __name__ == "__main__":
    (SHOTS / "cache").mkdir(parents=True, exist_ok=True)
    os.environ.update(XDG_CACHE_HOME=str(SHOTS / "cache"), GSETTINGS_BACKEND="memory")
    if sys.argv[1:] != ["--private"]:
        os.execvp("dbus-run-session", ["dbus-run-session", "--", sys.executable, __file__, "--private"])
    with TemporaryDirectory(prefix="meridian-") as directory, ExitStack() as stack:
        session(Path(directory), stack)
