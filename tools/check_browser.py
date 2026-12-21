"""F08. Exercise the generated HTML in an isolated, offline Chromium profile."""

from base64 import b64decode
from collections.abc import Callable
from pathlib import Path
import re
import shutil

import board
import long_prescription as lens

try:
    from playwright.sync_api import Browser, Page, Request, expect, sync_playwright
except ModuleNotFoundError as error:
    if error.name != "playwright":
        raise
    raise SystemExit(
        "Install Playwright in a developer environment. See docs/development.md."
    ) from None

ROOT = Path(__file__).resolve().parents[1]


def require(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def check_board(page: Page) -> None:
    tasks = board.read_tasks((ROOT / "TRACKER.md").read_text(encoding="utf-8"))
    for stage in board.STAGES:
        rows = [task for task in tasks if task["track"] == stage]
        done = sum(task["state"] == "Done" for task in rows)
        expect(page.locator(f'button[value="{stage}"] small')).to_have_text(
            f"{done}/{len(rows)}"
        )
    for status in ("Ready", "Done"):
        page.locator("#filter").select_option(status)
        expected = [
            t["id"]
            for t in tasks
            if (t["ready"] if status == "Ready" else t["state"] == status)
        ]
        expect(page.locator("article .code")).to_have_text(expected)
        expect(page.locator(f"article .tag.{status}")).to_have_count(len(expected))
        if not expected:
            expect(page.locator("#tasks")).to_contain_text("No matching tasks")
    page.get_by_role("searchbox").fill("u100")
    expect(page.locator("article .code")).to_have_text(["U100"])
    page.locator("#lablink").click()
    gap = page.locator("#gap")
    for preset, rms, start in [
        ("minimum", "13.11 µm", 48.625408),
        ("paraxial", "39.26 µm", 49.152542),
    ]:
        page.locator("#" + preset).click()
        expect(page.locator("#rms")).to_have_text(rms)
        expect(page.locator("#reading")).to_have_text(f"{start:.6f} mm")
        for key, delta in [("Right", 0.001), ("Down", 0), ("Left", -0.001), ("Up", 0)]:
            gap.press("Arrow" + key)
            value = start + delta
            require(
                abs(float(gap.input_value()) - value) < 1e-9, f"Wrong step after {key}"
            )
            expect(page.locator("#reading")).to_have_text(f"{value:.6f} mm")
    page.locator("#roadlink").click()
    expect(page.locator("article .code")).to_have_text(["U100"])


def check_desktop(page: Page) -> None:
    with page.expect_download() as pending:
        page.get_by_role("link", name="Download long.json").click()
    download = pending.value
    require(download.suggested_filename == "long.json", "Unexpected fixture name")
    original = download.path().read_bytes()
    require(original == lens.fixture(lens.INITIAL), "Downloaded prescription differs")
    # The canonical desktop output has a separately pinned byte fingerprint.
    html = (ROOT / "Desktop-check.html").read_text(encoding="utf-8")
    _, encoded = re.findall(r'atob\("([^"]+)"\)', html)
    saved = b64decode(encoded, validate=True)
    lens.verify_edited_bytes(saved)

    def select(field: str, data: bytes) -> None:
        page.locator("#" + field).set_input_files(
            {"name": "lens.json", "mimeType": "application/json", "buffer": data}
        )

    summary = page.locator("#summary")
    select("original", saved)
    expect(page.locator("#first")).to_contain_text("Files reversed")
    select("original", original)
    expect(summary).to_contain_text("One matched")
    changed = saved.replace(str(lens.EDITED).encode(), b"48.93712567890124", 1)
    require(
        changed != saved and len(changed) == len(saved), "Invalid one-digit control"
    )
    select("edited", changed)
    expect(page.locator("#second")).to_contain_text("Bytes differ")
    expect(summary).to_have_attribute("data-result", "fail")
    select("edited", saved)
    expect(summary).to_have_text("Both files matched byte for byte.")
    page.get_by_role("button", name="Clear selections").press("Enter")
    expect(summary).to_have_text("Two files to check.")
    for field in ("original", "edited"):
        expect(page.locator("#" + field)).to_have_value("")
    select("edited", saved)
    select("original", original)
    expect(summary).to_have_attribute("data-result", "pass")


def check_comparison(page: Page) -> None:
    def choose(name: str) -> None:
        page.get_by_role("radio", name=name, exact=True).check()

    rms = page.locator("article .rms")
    expect(page.get_by_role("heading", name="Singlet vs. achromat")).to_be_visible()
    # The corresponding three-line results are tabulated in docs/achromat.md.
    expect(rms).to_have_text(["20.86 µm", "1.03 µm"])
    page.get_by_text("Inspect the plotted samples", exact=True).click()
    expect(page.locator("#range")).to_have_text("1–16 of 1536")
    page.get_by_role("button", name="Next").click()
    expect(page.locator("#range")).to_have_text("17–32 of 1536")
    page.get_by_role("button", name="Previous").click()
    expect(page.locator("#range")).to_have_text("1–16 of 1536")
    choose("+6°")
    expect(rms).to_have_text(["61.42 µm", "58.09 µm"])
    metrics = page.locator("article .stats strong")
    expect(metrics).to_have_count(6)
    before = metrics.all_text_contents()
    page.get_by_label("Shared scale").select_option(label="±3 µm")
    expect(metrics).to_have_text(before)
    expect(page.locator(".count.outside")).to_have_count(2)
    expect(page.locator("#description")).to_contain_text("Both plots share ±3 µm")
    choose("F · 486 nm")
    expect(page.locator("#range")).to_have_text("1–16 of 512")
    choose("Ray fan")
    expect(page.locator("#range")).to_have_text("1–21 of 21")
    expect(page.locator("#values tbody th")).to_have_text(["F"] * 21)
    expect(page.get_by_role("button", name="Next")).to_be_disabled()
    expect(page.locator("#sample-note")).to_contain_text("Signed detector y departures")
    choose("Spot")
    choose("All")
    expect(rms).to_have_text(["61.42 µm", "58.09 µm"])


def run_page(
    browser: Browser,
    width: int,
    height: int,
    filename: str,
    check: Callable[[Page], None],
) -> None:
    print(f"{filename} at {width} × {height}", flush=True)
    page = browser.new_page(
        viewport={"width": width, "height": height},
        offline=True,
        service_workers="block",
    )
    errors = []

    def check_request(request: Request) -> None:
        if request.url.startswith(("http:", "https:")):
            errors.append(f"External {request.resource_type} request")

    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("request", check_request)
    page.on("websocket", lambda _: errors.append("WebSocket connection"))
    page.set_default_timeout(5000)
    try:
        page.set_content((ROOT / filename).read_text(encoding="utf-8"))
        check(page)
        require(
            page.evaluate("document.documentElement.scrollWidth") <= width,
            "Page overflows horizontally",
        )
        require(not errors, f"Browser errors in {filename}: {errors}")
    finally:
        page.close()


def main() -> None:
    pages = [
        ("Meridian.html", check_board),
        ("Desktop-check.html", check_desktop),
        ("Comparison.html", check_comparison),
    ]
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=shutil.which("chromium"))
        print(browser.version, flush=True)
        for width, height in [(1366, 950), (390, 844)]:
            for filename, check in pages:
                run_page(browser, width, height, filename, check)
        browser.close()
    print("Offline browser checks passed")


if __name__ == "__main__":
    main()
