"""U109. Instrument a private copy of the locked GL reader for the window probe."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

PAINTER_SHA256 = "19489efa6515cdbbb44b9212a2ab9d01b0c633c772007cf7adb245e021e42bd1"
PACKAGE = """[[package]]
name = "egui_glow"
version = "0.33.3"
"""
ORIGIN = """source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "6420863ea1d90e750f75075231a260030ad8a9f30a7cef82cdc966492dc4c4eb"
"""

BEFORE = """
        static READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let read = READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let framebuffer = unsafe { self.gl.get_parameter_i32(glow::READ_FRAMEBUFFER_BINDING) };
        let buffer = unsafe { self.gl.get_parameter_i32(glow::READ_BUFFER) };
        let before = unsafe { self.gl.get_error() };
"""
AFTER = """
        let after = unsafe { self.gl.get_error() };
        let result = if pixels.iter().all(|&b| b == 0xA5) {
            "unchanged-A5"
        } else if pixels.iter().all(|&b| b == 0) {
            "all-zero"
        } else {
            "other"
        };
        println!("U109 GL read={read} size={w}x{h} framebuffer={framebuffer} buffer={buffer:#x} before={before:#x} after={after:#x} result={result}");
        assert_eq!(before, glow::NO_ERROR, "GL error before opening read {read}");
        assert_eq!(after, glow::NO_ERROR, "GL error during read {read}");
"""


def instrument(painter, mode):
    """Keep the original read, except for the two explicit negative controls."""
    data = painter.read_bytes()
    if hashlib.sha256(data).hexdigest() != PAINTER_SHA256:
        raise ValueError("Review the changed egui_glow reader before instrumentation")
    code = data.decode("utf-8")
    start = code.index("let mut pixels =", code.index("pub fn read_screen_rgba("))
    call = code.index("        unsafe {", start)
    end = code.index("        let mut flipped", call)
    init = code[start:call].replace("0_u8", "0xA5_u8")
    read = code[call:end]
    if mode in ("skip-ninth", "zero-ninth"):
        fault = "pixels.fill(0);" if mode == "zero-ninth" else ""
        read = "if read == 9 { " + fault + " } else {\n" + read + "}"
    elif mode != "inspect":
        raise ValueError("Unknown readback mode")
    painter.write_text(
        code[:start] + init + BEFORE + read + AFTER + code[end:], encoding="utf-8"
    )


def prepare(project, mode):
    """Change only the temporary probe workspace created by smoke.build."""
    host = subprocess.check_output(
        ["rustc", "--print", "host-tuple"], text=True
    ).strip()
    metadata = subprocess.check_output(
        [
            "cargo",
            "metadata",
            "--locked",
            "--offline",
            "--format-version=1",
            "--filter-platform",
            host,
        ],
        cwd=project,
        text=True,
    )
    (source,) = (
        Path(p["manifest_path"]).parent
        for p in json.loads(metadata)["packages"]
        if p["name"] == "egui_glow" and p["version"] == "0.33.3"
    )
    private = project.parents[1] / "egui_glow"
    shutil.copytree(source, private)
    instrument(private / "src/painter.rs", mode)
    manifest = project / "Cargo.toml"
    lock = project / "Cargo.lock"
    toml = manifest.read_text(encoding="utf-8")
    packages = lock.read_text(encoding="utf-8")
    section = "[patch.crates-io]\n"
    if toml.count(section) != 1 or packages.count(PACKAGE + ORIGIN) != 1:
        raise ValueError("Review the probe manifest and egui_glow lock entry")
    manifest.write_text(
        toml.replace(section, section + 'egui_glow = { path = "../../egui_glow" }\n'),
        encoding="utf-8",
    )
    # A path package has no registry origin. Cargo still enforces --locked.
    lock.write_text(packages.replace(PACKAGE + ORIGIN, PACKAGE), encoding="utf-8")
