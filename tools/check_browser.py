"""F08–F09. Exercise the generated HTML in an isolated, offline Chromium profile."""

from base64 import b64decode
from collections.abc import Callable
import json
from pathlib import Path
import re
import shutil
import sys
from tempfile import TemporaryDirectory
from urllib.parse import quote

import board
import long_prescription as lens

try:
    from playwright.sync_api import Browser, Page, Route, expect, sync_playwright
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
    for status in ("Ready", "Parked", "Done"):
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
    expect(page).to_have_url(re.compile(r"#focus$"))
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

    # Reopening the bookmarked section runs startup routing without a click.
    page.goto(page.url.partition("#")[0] + "#focus")
    page.reload()
    expect(page.locator("#lab")).to_be_visible()
    expect(page.locator("#roadmap")).to_be_hidden()
    expect(page.locator("#lablink")).to_have_attribute("aria-current", "page")
    expect(page.locator("#rms")).to_have_text("39.26 µm")


def check_desktop(page: Page) -> None:
    with TemporaryDirectory(prefix="Row 200 ") as folder:
        compare_files(page, Path(folder))
        check_desktop_steps(page, Path(folder))


def check_desktop_steps(page: Page, folder: Path) -> None:
    visit = page.get_by_role("region", name="On each Linux and Mac desktop")
    expect(visit.get_by_text("Build the workbench from source")).to_be_visible()
    for summary in visit.locator("summary").all():
        summary.press("Enter")
    rows = visit.get_by_label("Copy both rows with their tabs")
    expect(rows).to_be_visible()
    expect(rows).to_have_value("50\t5\t1.5\t10\n-50\t49.152542372881356\tAir\t10")
    expect(visit.get_by_text("Reopen the saved lens")).to_be_visible()
    expect(
        visit.get_by_text("keyboard focus and selection in both themes")
    ).to_be_visible()
    expect(visit.get_by_text("File → Save recovery copy")).to_be_visible()
    expect(visit.get_by_text("File → Open project…")).to_be_visible()
    with page.expect_download() as pending:
        visit.get_by_role("link", name="Download dense.json").press("Enter")
    download = pending.value
    require(download.suggested_filename == "dense.json", "Wrong dense filename")
    target = folder / "dense.json"
    download.save_as(target)
    expected = json.loads((ROOT / "examples/singlet.json").read_bytes())
    expected["analysis"] = dict(sampling="equal_area", rings=1024, azimuths=1024)
    require(json.loads(target.read_bytes()) == expected, "Wrong dense singlet")
    report = visit.get_by_label("One report per desktop")
    expect(report).to_be_visible()
    expect(report).to_have_js_property("readOnly", True)
    expect(report).to_have_value(re.compile("source revision, build and launch"))
    expect(page.locator("#summary")).to_have_text("Both files matched byte for byte.")


def compare_files(page: Page, folder: Path) -> None:
    with page.expect_download() as pending:
        page.get_by_role("link", name="Download long.json").click()
    download = pending.value
    require(download.suggested_filename == "long.json", "Unexpected fixture name")
    original = folder / "long.json"
    download.save_as(original)
    require(
        original.read_bytes() == lens.fixture(lens.INITIAL),
        "Downloaded prescription differs",
    )
    # The canonical desktop output has a separately pinned byte fingerprint.
    html = (ROOT / "Desktop-check.html").read_text(encoding="utf-8")
    _, encoded = re.findall(r'atob\("([^"]+)"\)', html)
    saved = b64decode(encoded, validate=True)
    lens.verify_edited_bytes(saved)

    edited = folder / "edited µm.json"
    edited.write_bytes(saved)

    def select(field: str, path: Path) -> None:
        page.locator("#" + field).set_input_files(path)

    summary = page.locator("#summary")
    select("original", edited)
    expect(page.locator("#first")).to_contain_text("Files reversed")
    select("original", original)
    expect(summary).to_contain_text("One matched")
    changed = saved.replace(str(lens.EDITED).encode(), b"48.93712567890124", 1)
    require(
        changed != saved and len(changed) == len(saved), "Invalid one-digit control"
    )
    wrong = folder / "one digit.json"
    wrong.write_bytes(changed)
    select("edited", wrong)
    expect(page.locator("#second")).to_contain_text("Bytes differ")
    expect(summary).to_have_attribute("data-result", "fail")
    select("edited", edited)
    expect(summary).to_have_text("Both files matched byte for byte.")
    page.get_by_role("button", name="Clear selections").press("Enter")
    expect(summary).to_have_text("Two files to check.")
    for field in ("original", "edited"):
        expect(page.locator("#" + field)).to_have_value("")
    select("edited", edited)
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
    choose("All lines")
    expect(rms).to_have_text(["61.42 µm", "58.09 µm"])

    detector = page.get_by_label("Detector position", exact=True)
    expect(detector).to_have_value("saved")
    choose("0°")
    expect(rms).to_have_text(["20.86 µm", "1.03 µm"])
    detector.focus()
    # Headless Chromium on macOS leaves even a plain select unchanged
    # on ArrowDown. Type the unique first letter of “Paraxial d line”.
    detector.press("p" if sys.platform == "darwin" else "ArrowDown")
    expect(detector).to_have_value("paraxial_d")
    expect(rms).to_have_text(["25.12 µm", "1.38 µm"])
    detector.select_option(value="on_axis")
    expect(rms).to_have_text(["20.31 µm", "1.01 µm"])
    detector.select_option(value="weighted")
    expect(rms).to_have_text(["25.02 µm", "16.17 µm"])
    expect(page.locator("#overall tr").last.locator("td")).to_have_text(
        ["29.214", "22.545"]
    )
    expect(page.locator(".gap")).to_have_text(["97.844009 mm", "94.938860 mm"])
    expect(page.locator("#selection")).to_contain_text("RMS radius 16.17 µm")
    expect(page.locator("#criterion")).to_contain_text("four fields")
    expect(page.locator("#scale")).to_have_value("3")
    expect(page.locator(".count.outside")).to_have_count(2)
    choose("+6°")
    expect(rms).to_have_text(["45.30 µm", "43.55 µm"])
    choose("Ray fan")
    choose("F · 486 nm")
    expect(page.locator("article svg").last).to_have_accessible_name(
        re.compile(r"achromat.*four fields.*\+6°.*F line.*tangential fan")
    )
    first = page.locator("#values tbody tr").first.locator("td")
    expect(first).to_have_text(["−5.0", "176.61881", "38.69601"])
    detector.select_option(value="saved")
    expect(first).to_have_text(["−5.0", "205.07774", "61.54846"])
    expect(page.locator("#scale")).to_have_value("3")
    expect(page.locator(".gap")).to_have_text(["98.390000 mm", "95.390000 mm"])
    choose("Spot")
    choose("All lines")
    choose("0°")
    page.get_by_label("Shared scale").select_option(label="Fit both")
    expect(rms).to_have_text(["20.86 µm", "1.03 µm"])


def check_quality(page: Page) -> None:
    """Inspect actual saved and RMS reports, including the sign lost by MTF."""
    pair = json.loads(page.locator("#data").text_content())
    expect(page.locator("#name")).to_have_text("Cemented achromat · 100 mm")
    expect(page.locator("#warning")).to_be_hidden()
    expect(page.locator("#read")).to_have_text("100 cycles/mm")
    metrics = page.locator("#metrics")
    for value in [
        "27.672 µm",
        "22.545 µm",
        "30.26%",
        "1.29%",
        "+0.302618",
        "-0.012941",
    ]:
        expect(metrics).to_contain_text(value)
    expect(page.locator("#finding")).to_contain_text("Contrast reversal at Common RMS")
    expect(page.locator("#sampling")).to_contain_text("256 × 256 pupil padded to 512")
    expect(page.locator("#limits")).to_contain_text("0 / 6144")
    expect(page.locator("#modes")).to_contain_text("+0.264948")
    phase = page.locator("#phase")
    phase.select_option("2")
    expect(page.locator("#basis")).to_contain_text("656.2725 nm")
    signed = page.locator("#transfer path").last
    original = signed.get_attribute("d")
    page.locator("#mode").select_option("otf")
    require(signed.get_attribute("d") != original, "Signed transfer unchanged")
    log = page.locator("#log")
    log.press("Space")
    expect(page.locator("#psfNote")).to_contain_text("Linear density")
    spectrum = page.locator("#spectrum")
    for i in ("0", "1", "2"):
        spectrum.select_option(i)
        expect(phase).to_be_disabled()
        expect(phase).to_have_value(i)
        for q, row in zip(pair, page.locator(".plan").all(), strict=True):
            profile = q["lines"][int(i)]["profile"]
            expect(row).to_contain_text(f"{profile['mtf'][64] * 100:.2f}%")
    spectrum.select_option("-1")
    expect(phase).to_be_enabled()
    slider = page.locator("#frequency")
    slider.press("ArrowRight")
    expect(page.locator("#read")).to_have_text("101.5625 cycles/mm")
    page.locator("#transfer svg").click()
    require(slider.input_value() != "65", "Plot selection did not move")
    slider.press("Home")
    expect(page.locator("#read")).to_have_text("0 cycles/mm")
    expect(metrics.get_by_text("100.00%", exact=True)).to_have_count(2)
    page.locator("summary").press("Enter")
    expect(page.locator("#weights")).to_contain_text("587.5618 nm × 2")
    for i, q in enumerate(pair):
        with page.expect_download() as pending:
            page.locator("#exports button").nth(i).press("Enter")
        require(
            json.loads(pending.value.path().read_bytes()) == q["prescription"],
            "Downloaded detector differs from its trace",
        )


def check_design(page: Page) -> None:
    """Compare the achromat, undo a selection and inspect paired trial 11."""
    data = json.loads(page.locator("#data").text_content())
    expect(page.locator("#name")).to_have_text("Cemented achromat · 100 mm")
    expect(page.locator("#retained")).to_be_hidden()
    for value in ["27.672 µm", "22.545 µm", "21.722 µm"]:
        expect(page.locator("#summary")).to_contain_text(value)
    expect(page.locator("#tradeoff")).to_contain_text("at 0°")
    expect(page.locator("#edges")).to_contain_text("rear radius, front gap")
    expect(page.locator("#transmission")).to_contain_text(
        "6144 original / 6144 candidate"
    )
    page.locator("summary").first.press("Enter")
    expect(page.locator("#variables tbody tr")).to_have_count(4)
    expect(page.locator("#pickups")).to_contain_text("cement gap")
    expect(page.locator("#operands")).to_contain_text("100")
    page.locator("summary").last.click()
    expect(page.locator("#steps tbody tr")).to_have_count(
        len(data["optimization"]["history"]) + 1
    )
    page.locator("summary").last.click()

    def download(button, expected):
        with page.expect_download() as pending:
            button.press("Enter")
        require(
            json.loads(pending.value.path().read_bytes()) == expected,
            "Study download disagrees with the calculation",
        )

    page.locator("#apply").click()
    expect(page.locator("#selection")).to_contain_text("Candidate selected")
    download(page.locator("#save"), data["candidate"])
    page.locator("#apply").press("Space")
    expect(page.locator("#selection")).to_contain_text("Original selected")
    download(page.locator("#save"), data["original"])
    for name, key in [
        ("plan", "plan"),
        ("tolerance", "tolerance_plan"),
        ("results", None),
    ]:
        download(
            page.get_by_role("button", name=name + ".json", exact=True),
            data[key] if key else data,
        )

    for value in ["171 passed", "255 passed", "60.8%", "99.9%"]:
        expect(page.locator("#yield")).to_contain_text(value)
    trial = page.locator("#trial")
    trial.press("Home")
    expect(page.locator("#reading")).to_contain_text("Outside limit")
    page.locator("#detector").select_option("compensated")
    expect(page.locator("#reading")).to_contain_text("Pass · 21.731919")
    for _ in range(10):
        trial.press("ArrowRight")
    expect(page.locator("#reading")).to_contain_text("Outside limit · 22.006428")
    expect(page.locator("#draw")).to_contain_text("Trial 11")
    expect(page.locator("#sensitivities tbody tr")).to_have_count(7)
    page.locator("#plot svg").click()
    require(trial.input_value() != "11", "Trial selection did not follow the plot")
    expect(page.locator("#draw")).to_contain_text("Trial " + trial.input_value() + " ·")
    require(
        page.locator("#sensitivities th").first.bounding_box()["width"] > 100,
        "Error parameter names collapsed on a narrow screen",
    )


def run_page(
    browser: Browser,
    width: int,
    height: int,
    filename: str,
    check: Callable[[Page], None],
) -> None:
    # Give the document a real base URL so missing relative assets show up
    # as requests. Fulfill only the tested HTML and never start a server.
    url = "https://meridian.invalid/" + quote("Lens #1 µm/" + filename)
    print(f"{filename} at {width} × {height}", flush=True)
    page = browser.new_page(
        viewport={"width": width, "height": height},
        offline=True,
        service_workers="block",
    )
    errors = []

    def standalone(route: Route) -> None:
        request = route.request
        if (
            request.url.partition("#")[0] == url
            and request.is_navigation_request()
            and request.frame == page.main_frame
            and request.method == "GET"
        ):
            route.fulfill(path=ROOT / filename, content_type="text/html")
            return
        errors.append(f"Unexpected {request.resource_type} request")
        route.abort()

    page.context.route("**/*", standalone)
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("websocket", lambda _: errors.append("WebSocket connection"))
    page.set_default_timeout(5000)
    try:
        page.goto(url)
        expect(page).to_have_url(url)
        require(page.evaluate("document.characterSet") == "UTF-8", "Expected UTF-8")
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
        ("Quality.html", check_quality),
        ("Design.html", check_design),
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
