"""Check the U17 notice commands and U42 Wayland inputs offline."""

from contextlib import redirect_stderr, redirect_stdout
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import notices


MISC_XML = "protocols/server-decoration.xml"
PLASMA_PROTOCOLS = "plasma-wayland-protocols/src/protocols"
PLASMA_XML = f"{PLASMA_PROTOCOLS}/server-decoration.xml"
BLUR_XML = f"{PLASMA_PROTOCOLS}/blur.xml"
REQUIRED = {
    notices.MISC: [MISC_XML],
    notices.PLASMA: [PLASMA_XML, BLUR_XML, notices.LGPL],
}


class NoticeCommands(unittest.TestCase):
    def test_review_holds_release_only(self):
        body = b"reviewed fixture\n"
        review = ("Review Apple SDK terms.", "Confirm dispatch attribution.")
        with tempfile.TemporaryDirectory() as folder:
            output = Path(folder) / "THIRD-PARTY-NOTICES.txt"
            for flag, status in [("--check", 0), ("--release-check", 1)]:
                with (self.subTest(flag=flag),
                      patch.object(notices, "notices", return_value=(body, 2, 1)),
                      patch.object(notices, "NOTICES_SHA256", sha256(body).hexdigest()),
                      patch.object(notices, "REVIEW", review),
                      patch.object(notices, "OUTPUT", output),
                      patch.object(sys, "argv", ["notices.py", flag]),
                      redirect_stdout(StringIO()),
                      redirect_stderr(StringIO()) as errors):
                    self.assertEqual(notices.main(), status)
                    self.assertIn("Redistribution review pending", errors.getvalue())
                    for item in review:
                        self.assertIn(item, errors.getvalue())
                    self.assertFalse(output.exists())

    def test_unpinned_body_cannot_replace_prior_notices(self):
        with tempfile.TemporaryDirectory() as folder:
            output = Path(folder) / "THIRD-PARTY-NOTICES.txt"
            output.write_bytes(b"prior notices")
            with (patch.object(notices, "notices", return_value=(b"changed body", 2, 1)),
                  patch.object(notices, "NOTICES_SHA256", "0" * 64),
                  patch.object(notices, "OUTPUT", output),
                  patch.object(sys, "argv", ["notices.py"]),
                  self.assertRaisesRegex(ValueError, "Review changed workbench notices")):
                notices.main()
            self.assertEqual(output.read_bytes(), b"prior notices")


class WaylandNotices(unittest.TestCase):
    def test_sources_and_shared_license(self):
        packages, _ = notices.graph()
        checksums = notices.locked_sources()
        texts = {}
        for key, names in REQUIRED.items():
            package, digest = packages[key], checksums[key]
            texts[key] = notices.collect(package, digest)[0]
            files = dict(notices.archive(package, digest))
            for name in names:
                # Change a single verified member in memory. A trailing newline
                # preserves the copyright, so only a blob check can detect it.
                missing = files.copy()
                original = missing.pop(Path(name))
                changed = {**missing, Path(name): original + b"\n"}
                duplicate = [*files.items(), (Path(name), original + b"\n")]
                cases = [(missing.items(), "Missing Wayland"),
                         (changed.items(), "Review changed Wayland"),
                         (duplicate, "Duplicate Wayland")]
                for members, error in cases:
                    with self.subTest(file=name, error=error):
                        with (patch.object(notices, "archive", return_value=members),
                              self.assertRaisesRegex(ValueError, error)):
                            notices.collect(package, digest)

        misc, plasma = texts[notices.MISC], texts[notices.PLASMA]
        self.assertEqual(misc[MISC_XML], plasma[PLASMA_XML])
        self.assertIn("2015 Martin Gräßlin", misc[MISC_XML])
        self.assertIn("2015 Marco Martin", plasma[BLUR_XML])
        license_text = plasma[notices.LGPL]
        self.assertIn("GNU LESSER GENERAL PUBLIC LICENSE", license_text)
        notices.supplements(notices.MISC, misc, {"lgpl": license_text})
        self.assertIn(license_text, misc.values())

    def test_target_and_feature_drift(self):
        # Metadata can include multiple versions. Only the active tree counts.
        versions = list(REQUIRED) + [(name, "9.9.9") for name, _ in REQUIRED]
        packages = [dict(name=name, version=version, source=notices.REGISTRY, license="MIT")
                    for name, version in versions]
        metadata = json.dumps({"packages": packages})

        def graph(linux, macos=""):
            def cargo(command, *args):
                if command == "metadata":
                    return metadata
                return linux if notices.TARGETS["Linux"] in args else macos

            with patch.object(notices, "cargo", cargo):
                return notices.graph()

        misc, plasma = [f"{name} v{version}\tclient,wayland-client\n" for name, version in REQUIRED]
        self.assertEqual(set(graph(misc + plasma)[0]), set(REQUIRED))
        for name, _ in REQUIRED:
            with self.subTest(extra=name), self.assertRaisesRegex(ValueError, "protocol version"):
                graph(misc + plasma + f"{name} v9.9.9\tclient,wayland-client\n")
        for row, other in [(misc, plasma), (plasma, misc)]:
            with self.subTest(missing=row), self.assertRaisesRegex(ValueError, "target selection"):
                graph(other)
            with self.subTest(macOS=row), self.assertRaisesRegex(ValueError, "target selection"):
                graph(row + other, row)
            for features in ["client", "client,wayland-client,server"]:
                with self.subTest(row=row, features=features):
                    with self.assertRaisesRegex(ValueError, "features"):
                        graph(other + row.replace("client,wayland-client", features))


if __name__ == "__main__":
    unittest.main()
