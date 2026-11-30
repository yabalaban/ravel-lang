"""Exercise the built IDE and AoC workspace through Chromium, including the Wasm debugger."""
import os
import re
import shutil
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

from playwright.sync_api import expect, sync_playwright


def check_ide(page, base):
    page.goto(base + "ide.html")
    editor = page.locator(".editor-input")
    output = page.locator("#ide-output")
    run = page.locator("#ide-run")
    status = page.locator("#ide-status")
    expect(run).to_be_enabled()

    # Create a source module through the file form and load input into a named resource.
    files = page.locator("#ide-editor")
    files.get_by_role("button", name="New file", exact=True).click()
    files.get_by_role("textbox", name="File path").fill("math.rl")
    files.get_by_role("button", name="Add file", exact=True).click()
    helper = "export fn twice(value: Int) -> Int {\n    let doubled = value * 2\n    return doubled\n}"
    editor.fill(helper)
    expect(files.locator(".editor-highlight .tok-keyword").first).to_be_attached()
    breakpoint = files.locator('.editor-line[data-line="2"]')
    breakpoint.click()
    expect(breakpoint).to_have_attribute("aria-pressed", "true")
    files.get_by_role("button", name="input.txt", exact=True).click()
    with page.expect_file_chooser() as chooser:
        files.get_by_role("button", name="Load input…", exact=True).click()
    chooser.value.set_files({"name": "readings.txt", "mimeType": "text/plain", "buffer": b"42"})
    expect(editor).to_have_value("42")
    files.get_by_role("button", name="main.rl", exact=True).click()

    editor.fill("gramm")
    editor.press("End")
    editor.press("Control+Space")
    expect(files.get_by_role("option", name="grammar", exact=True)).to_be_visible()
    editor.press("Tab")
    expect(editor).to_have_value("grammar")

    main = ('import { twice } from "./math.rl"\n'
            'let raw = #resource("input.txt").parse { int }\npart 1 = twice(raw)')
    editor.fill(main)
    run.click()
    expect(output).to_have_text("Part 1: 84")

    # Refresh creates a new editor/worker. Browser storage must retain all three files and the breakpoint.
    page.reload()
    files.get_by_role("button", name="main.rl", exact=True).click()
    expect(editor).to_have_value(main)
    files.get_by_role("button", name="math.rl", exact=True).click()
    expect(editor).to_have_value(helper)
    expect(breakpoint).to_have_attribute("aria-pressed", "true")
    files.get_by_role("button", name="main.rl", exact=True).click()

    page.locator("#ide-debug").click()
    expect(status).to_have_text("Paused")
    page.locator("#ide-continue").click()
    location = page.locator("#ide-location")
    expect(location).to_have_text(re.compile(r"math\.rl:2:\d+"))
    expect(editor).to_have_value(helper)
    expect(breakpoint).to_have_attribute("data-current", "true")
    scope = page.locator("#ide-locals")
    expect(scope.locator(".binding-name", has_text="value")).to_be_visible()
    expect(scope.locator(".binding-value", has_text="42")).to_be_visible()

    page.locator("#ide-step").click()
    expect(location).to_have_text(re.compile(r"math\.rl:3:\d+"))
    expect(scope.locator(".binding-name", has_text="doubled")).to_be_visible()
    expect(scope.locator(".binding-value", has_text="84")).to_be_visible()
    page.locator("#ide-continue").click()
    expect(status).to_have_text("Complete")
    expect(output).to_have_text("Part 1: 84")

    files.get_by_role("button", name="input.txt", exact=True).click()
    editor.fill("1.2oops")
    run.click()
    expect(status).to_have_text("Failed")
    expect(output).to_contain_text("input.txt")
    expect(output).to_contain_text("1.2oops")
    expect(location).to_have_text("input.txt:1:2")
    expect(editor).to_have_value("1.2oops")
    assert editor.evaluate("node => node.selectionStart") == 1

    files.get_by_role("button", name="main.rl", exact=True).click()
    editor.fill("part 1 = unknown_binding")
    page.locator("#ide-debug").click()
    expect(status).to_have_text("Failed")
    expect(output).to_contain_text("unknown_binding")
    expect(output).to_contain_text("main.rl")
    editor.fill("var n = 0\nwhile true { n += 1 }\npart 1 = n")
    run.click()
    page.locator("#ide-stop").click()
    expect(status).to_have_text("Stopped")
    editor.fill("part 1 = 7")
    run.click()
    expect(output).to_have_text("Part 1: 7")


def check_aoc(page, base):
    # Render a cross-origin document without making CI depend on AoC's availability or content.
    page.route("https://adventofcode.com/**", lambda route: route.fulfill(
        content_type="text/html", body="<h1>Public puzzle fixture</h1>"))
    page.goto(base + "aoc.html?year=2024&day=1")
    frame = page.locator("#aoc-frame")
    editor = page.locator(".editor-input")

    def puzzle(day):
        url = f"https://adventofcode.com/2024/day/{day}"
        expect(frame).to_have_attribute("src", url)
        expect(page.locator("#aoc-open")).to_have_attribute("href", url)
        expect(page.frame_locator("#aoc-frame").get_by_role("heading", name="Public puzzle fixture")).to_be_visible()

    def select_day(day):
        page.locator("#aoc-day").fill(str(day))
        page.locator("#aoc-load").click()
        puzzle(day)

    puzzle(1)
    left, right = frame.bounding_box(), editor.bounding_box()
    assert left["x"] + left["width"] <= right["x"]
    editor.fill("part 1 = 111")
    select_day(2)
    expect(editor).not_to_have_value("part 1 = 111")
    editor.fill("part 1 = 222")
    page.reload()
    puzzle(2)
    expect(editor).to_have_value("part 1 = 222")
    # Leaving a paused day releases its session and restores the other day's program.
    page.locator("#ide-debug").click()
    expect(page.locator("#ide-status")).to_have_text("Paused")
    select_day(1)
    expect(editor).to_have_value("part 1 = 111")
    expect(page.locator("#ide-step")).to_be_disabled()
    expect(page.locator("#ide-location")).to_be_empty()
    page.locator("#ide-run").click()
    expect(page.locator("#ide-output")).to_have_text("Part 1: 111")

    page.set_viewport_size({"width": 390, "height": 844})
    expect(editor).to_be_visible()
    expect(frame).to_be_hidden()
    page.locator("#aoc-switch").click()
    expect(frame).to_be_visible()
    expect(editor).to_be_hidden()
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.locator("#aoc-switch").click()
    expect(editor).to_be_visible()
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.goto(base + "ide.html")
    expect(editor).to_have_value("part 1 = 7")


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


if __name__ == "__main__":
    directory = Path(__file__).resolve().parents[1] / "_site"
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHandler, directory=directory)) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            with sync_playwright() as playwright:
                binary = os.environ.get("RAVEL_CHROME") or shutil.which("google-chrome") or shutil.which("chromium")
                browser = playwright.chromium.launch(executable_path=binary)
                page = browser.new_page(viewport={"width": 1440, "height": 900})
                errors = []
                page.on("pageerror", lambda error: errors.append(str(error)))
                base = f"http://127.0.0.1:{server.server_port}/"
                check_ide(page, base)
                check_aoc(page, base)
                assert not errors, errors
                browser.close()
        finally:
            server.shutdown()
            thread.join()
    print("IDE editing, persisted breakpoints, debugger steps and AoC workspaces passed.")
