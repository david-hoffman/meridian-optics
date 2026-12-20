"""Optional Linux assertion inside the isolated session created by smoke-x11.sh."""
import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402 - select the API version before import


def descendants(parent):
    for index in range(parent.get_child_count()):
        child = parent.get_child_at_index(index)
        yield child
        yield from descendants(child)


Atspi.init()
focused = [
    (node.get_name(), node.get_description())
    for node in descendants(Atspi.get_desktop(0))
    if node.get_state_set().contains(Atspi.StateType.FOCUSED)
    and node.get_role() == Atspi.Role.TABLE_CELL
]
if focused != [("Surface 200, Gap (mm)", "4.125. Press Enter to edit")]:
    raise SystemExit(f"Unexpected AT-SPI focus or content after row jump and paste: {focused}")
print("AT-SPI exposes the focused cell, units and updated value")
