"""Small contract tests for the offline roadmap progress SVG."""

import unittest
import xml.etree.ElementTree as ET

import progress


ROADMAP = "\n".join(
    f"| M{i} · {name} | {state} | Demo | Conditions |"
    for i, (name, state) in enumerate(
        [
            ("Feasibility", "Passed"),
            ("Prototype", "Passed"),
            ("Desktop alpha", "Pending"),
            ("Glass", "Pending"),
            ("Export", "Pending"),
            ("Packages", "Pending"),
            ("Release", "Pending"),
            *((f"Studio {i}", "Pending") for i in range(7, 13)),
        ]
    )
)


def tasks(extra=()):
    result = [{"track": f"M{i}", "state": "Done"} for i in range(13)]
    return (
        result
        + list(extra)
        + [{"track": "GPU", "state": "Done"}, {"track": "Lab", "state": "Open"}]
    )


class ProgressTests(unittest.TestCase):
    def test_pending_summary_and_xml_escape(self):
        svg = progress.render(
            ROADMAP.replace("Desktop alpha", "Desktop alpha & focus"),
            tasks([{"track": "M2", "state": "Open"}]),
        )
        ET.fromstring(svg)
        self.assertIn("2 of 13 milestones passed", svg)
        self.assertIn("M2 · Desktop alpha", svg)
        self.assertIn("1 of 2 tasks done", svg)
        self.assertIn("&amp;", svg)
        self.assertNotIn("GPU", svg)
        self.assertNotIn("Lab", svg)

    def test_current_is_first_pending_even_when_later_tasks_are_done(self):
        svg = progress.render(
            ROADMAP,
            tasks([{"track": "M1", "state": "Done"}, {"track": "M4", "state": "Done"}]),
        )
        self.assertIn("M2 · Desktop alpha", svg)

    def test_invalid_milestone_order_raises(self):
        for roadmap in (
            ROADMAP.replace("| M3 · Glass | Pending | Demo | Conditions |\n", ""),
            ROADMAP.replace(
                "| M3 · Glass | Pending | Demo | Conditions |",
                "| M3 · Glass | Passed | Demo | Conditions |",
            ),
        ):
            with self.subTest(roadmap=roadmap):
                with self.assertRaises(ValueError):
                    progress.render(roadmap, tasks())

    def test_next_gate_and_task_changes(self):
        promoted = ROADMAP.replace("Pending", "Passed", 1)
        svg = progress.render(promoted, tasks([{"track": "M3", "state": "Blocked"}]))
        self.assertIn("3 of 13 milestones passed", svg)
        self.assertIn("M3 · Glass", svg)
        self.assertIn("1 of 2 tasks done", svg)
        self.assertIn(
            "0 of 13 milestones passed",
            progress.render(ROADMAP.replace("Passed", "Pending"), tasks()),
        )

    def test_alt_text_preserves_surrounding_readme(self):
        bar = "[![Old](docs/progress.svg)](ROADMAP.md#milestones-and-exit-tests)"
        svg = progress.render(ROADMAP, tasks())
        before = f"Intro\n{bar}\nDetails"
        updated = progress.update_readme(before, svg)
        self.assertTrue(updated.startswith("Intro\n[![Meridian 1.0 · 2 of 13"))
        self.assertTrue(updated.endswith("exit-tests)\nDetails"))
        self.assertEqual(progress.update_readme(updated, svg), updated)
        for source in ["no image", before + "\n" + bar]:
            with self.assertRaises(ValueError):
                progress.update_readme(source, svg)

    def test_all_passed(self):
        roadmap = ROADMAP.replace("Pending", "Passed")
        svg = progress.render(roadmap, tasks())
        ET.fromstring(svg)
        self.assertIn("13 of 13 milestones passed", svg)


if __name__ == "__main__":
    unittest.main()
