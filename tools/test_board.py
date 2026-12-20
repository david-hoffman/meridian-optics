import unittest

from board import read_tasks


def row(key="F01", status="Open", deps="-"):
    return f"| {key} | M0 | {status} | {deps} | title | check |\n"


class TrackerTests(unittest.TestCase):
    def test_ready(self):
        tasks = read_tasks(row(status="Done") + row("F02", deps="F01") + row("F03", deps="F02"))
        self.assertEqual([t["id"] for t in tasks if t["ready"]], ["F02"])

    def test_ready_across_digit_boundary(self):
        tasks = read_tasks(row("U99", "Done") + row("U100", deps="U99")
                           + row("U999", deps="U99,U100"))
        self.assertEqual([(t["id"], t["ready"]) for t in tasks],
                         [("U99", False), ("U100", True), ("U999", False)])

    def test_canonical_ids(self):
        for key in ("U1", "U001", "U099", "U1000", "u100", "U1０0", "U+99"):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "Invalid or duplicate ID"):
                read_tasks(row(key))

    def test_three_digit_dependencies(self):
        for text, reason in (
            (row("U100") * 2, "Invalid or duplicate ID: U100"),
            (row("U100", deps="U101"), "U100 -> U101"),
            (row("U99", deps="U100") + row("U100", deps="U99"), "U99 -> U100 -> U99"),
            (row("U100") + row("U101", "Active", "U100"), "U101 requires unfinished work"),
        ):
            with self.subTest(text=text), self.assertRaisesRegex(ValueError, reason):
                read_tasks(text)

    def test_invalid_graphs(self):
        for text in ("", row() * 2, row(deps="A99"), row(deps="F02") + row("F02", deps="F01"),
                     row() + row("F02", "Done", "F01"), row(status="Typo")):
            with self.subTest(text=text), self.assertRaises(ValueError):
                read_tasks(text)
