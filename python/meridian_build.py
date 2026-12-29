"""PEP 517 wheel hook for the single pure Python module. No network or compiler."""

from base64 import urlsafe_b64encode
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile, ZipInfo

HERE = Path(__file__).resolve().parent
VERSION = "0.1.0"
NAME = f"meridian_optics-{VERSION}"
INFO = f"{NAME}.dist-info"


def build_wheel(wheel_directory, config_settings=None, metadata_directory=None):
    """Build the same wheel from the same source, independent of path and mtime."""
    files = {
        "meridian_optics.py": (HERE / "meridian_optics.py").read_bytes(),
        f"{INFO}/LICENSE": (HERE.parent / "LICENSE").read_bytes(),
        f"{INFO}/METADATA": (
            "Metadata-Version: 2.1\n"
            "Name: meridian-optics\n"
            f"Version: {VERSION}\n"
            "Summary: Submit SI ray batches to the local Meridian Optics CLI\n"
            "Requires-Python: >=3.10\n"
            "License: MIT\n"
        ).encode(),
        f"{INFO}/WHEEL": (
            b"Wheel-Version: 1.0\nGenerator: meridian_build\n"
            b"Root-Is-Purelib: true\nTag: py3-none-any\n"
        ),
    }
    record = f"{INFO}/RECORD"
    rows = []
    for path, content in files.items():
        digest = urlsafe_b64encode(sha256(content).digest()).decode().rstrip("=")
        rows.append(f"{path},sha256={digest},{len(content)}\n")
    files[record] = ("".join(rows) + f"{record},,\n").encode()
    filename = f"{NAME}-py3-none-any.whl"
    with ZipFile(Path(wheel_directory) / filename, "w") as archive:
        for path, content in files.items():
            entry = ZipInfo(path)  # Fixed timestamp, no host paths or build metadata.
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, content)
    return filename
