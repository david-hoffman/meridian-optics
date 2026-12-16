import unittest

from board import read_tasks


def row(key="F01", status="Open", deps="-"):
    return f"| {key} | M0 | {status} | {deps} | title | check |\n"


class TrackerTests(unittest.TestCase):
    def test_ready(self):
        tasks = read_tasks(row(status="Done") + row("F02", deps="F01") + row("F03", deps="F02"))
        self.assertEqual([t["id"] for t in tasks if t["ready"]], ["F02"])

    def test_invalid_graphs(self):
        for text in ("", row() * 2, row(deps="A99"), row(deps="F02") + row("F02", deps="F01"),
                     row() + row("F02", "Done", "F01"), row(status="Typo")):
            with self.subTest(text=text), self.assertRaises(ValueError):
                read_tasks(text)
