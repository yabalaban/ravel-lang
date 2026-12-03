"""Exercise the browser IDE, resizable panes, and Wasm debugger in Chromium."""
import os
import re
import shutil
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

from playwright.sync_api import expect, sync_playwright


def check_completion(page, editor):
    editor.fill('import { bfs } from "std/graph/b')
    editor.press("End")
    editor.press("Control+Space")
    page.get_by_role("option", name="std/graph/bfs.rl", exact=True).click()
    expect(editor).to_have_value('import { bfs } from "std/graph/bfs.rl"')
    options = page.get_by_role("listbox", name="Completions")
    editor.fill("let xs = [1, 2]\npart 1 = xs")
    editor.press("End")
    editor.press_sequentially(".wi")
    windows = options.get_by_role("option", name="windows", exact=True)
    expect(windows).to_have_text(re.compile(r"windows\(k\)"))
    editor.press("Tab")
    expect(editor).to_have_value("let xs = [1, 2]\npart 1 = xs.windows()")
    editor.press_sequentially("2")
    expect(editor).to_have_value("let xs = [1, 2]\npart 1 = xs.windows(2)")

    editor.fill('let input = #resource("in")')
    editor.press("End")
    editor.press("ArrowLeft")
    editor.press("ArrowLeft")
    page.get_by_role("button", name="Suggest", exact=True).click()
    options.get_by_role("option", name="input.txt", exact=True).click()
    expect(editor).to_have_value('let input = #resource("input.txt")')

    editor.fill("// ignore words in comments")
    editor.press("End")
    editor.press("Control+Space")
    expect(options).to_be_hidden()

    editor.fill('import { tw } from "./math.rl"')
    editor.press("Home")
    for _ in "import { tw":
        editor.press("ArrowRight")
    editor.press("Control+Space")
    options.get_by_role("option", name="twice", exact=True).click()
    expect(editor).to_have_value('import { twice } from "./math.rl"')

    editor.fill('let n = 3\npart 1 = "')
    editor.press("Control+End")
    editor.press_sequentially("\\")
    options.get_by_role("option", name=r"\(debug: value)", exact=True).click()
    editor.press_sequentially("n")
    editor.press("End")
    editor.press_sequentially('"')
    expect(editor).to_have_value('let n = 3\npart 1 = "\\(debug: n)"')
    expect(page.locator(".editor-highlight .tok-interpolation")).to_have_count(2)
    expect(page.locator(".editor-highlight .tok-keyword", has_text="debug")).to_be_attached()

    editor.fill("part 1 = matc")
    editor.press("End")
    editor.press("Control+Space")
    brace_form = options.get_by_role("option", name="match { … }", exact=True)
    expect(brace_form).to_be_visible()
    options.get_by_role("option", name="match value { … }", exact=True).click()
    editor.press_sequentially("42")
    expect(editor).to_have_value("part 1 = match 42 {  }")
    expect(page.locator(".editor-highlight .tok-builtin", has_text="match")).to_be_attached()

    editor.fill("let classify = matc")
    editor.press("End")
    editor.press("Control+Space")
    brace_form.click()
    editor.press_sequentially("value => value;")
    expect(editor).to_have_value("let classify = match { value => value; }")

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
    helper = "fn twice(_ value: Int) -> Int {\n    let doubled = value * 2\n    return doubled\n}"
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

    editor.fill("patt")
    editor.press("End")
    editor.press("Control+Space")
    expect(files.get_by_role("option", name="pattern", exact=True)).to_be_visible()
    editor.press("Tab")
    expect(editor).to_have_value("pattern {  }")
    editor.press_sequentially("n=int;")
    expect(editor).to_have_value("pattern { n=int; }")
    expect(files.locator(".editor-highlight .tok-builtin", has_text="int")).to_be_attached()

    check_completion(page, editor)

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


def check_resizing(page):
    source = page.locator('[data-pane="editor"]')
    output = page.locator('[data-pane="output"]')
    editor = source.locator(".editor-input")
    program = "let amount = 3\npart 1 = amount + 7"
    editor.fill(program)
    breakpoint = source.locator('.editor-line[data-line="2"]')
    if breakpoint.get_attribute("aria-pressed") != "true":
        breakpoint.click()
    page.locator("#ide-debug").click()
    expect(page.locator("#ide-status")).to_have_text("Paused")
    page.locator("#ide-continue").click()
    expect(page.locator("#ide-location")).to_have_text(re.compile(r"main\.rl:2:"))

    # Resize the editor by keyboard and pointer while execution is paused.
    vertical = page.locator('[role="separator"][aria-orientation="vertical"]').first
    expect(vertical).to_be_visible()
    original_width = source.bounding_box()["width"]
    vertical.press("ArrowRight")
    page.wait_for_function("w => document.querySelector('[data-pane=editor]').getBoundingClientRect().width > w + 1", arg=original_width)
    ridge = vertical.bounding_box()
    x, y = ridge["x"] + ridge["width"] / 2, ridge["y"] + ridge["height"] / 2
    page.mouse.move(x, y)
    page.mouse.down()
    page.mouse.move(x - 100, y, steps=8)
    page.mouse.up()
    page.wait_for_function("w => document.querySelector('[data-pane=editor]').getBoundingClientRect().width < w - 10", arg=original_width)
    resized_width = source.bounding_box()["width"]

    horizontal = page.locator('[role="separator"][aria-orientation="horizontal"]').first
    original_height = output.bounding_box()["height"]
    horizontal.press("ArrowUp")
    page.wait_for_function("h => document.querySelector('[data-pane=output]').getBoundingClientRect().height < h - 1", arg=original_height)
    resized_height = output.bounding_box()["height"]
    # Rotate through a phone-width viewport in the middle of this same session.
    page.set_viewport_size({"width": 390, "height": 844})
    check_stack(page, ["editor", "output", "locals"])
    expect(page.locator("#ide-status")).to_have_text("Paused")
    expect(breakpoint).to_have_attribute("aria-pressed", "true")
    page.locator("[data-pane=locals]").scroll_into_view_if_needed()
    expect(page.locator("[data-pane=locals]")).to_be_in_viewport()
    assert page.evaluate("scrollY > 0")
    page.set_viewport_size({"width": 1440, "height": 900})
    expect(vertical).to_be_visible()
    assert abs(source.bounding_box()["width"] - resized_width) < 2
    assert abs(output.bounding_box()["height"] - resized_height) < 2
    expect(editor).to_have_value(program)
    expect(breakpoint).to_have_attribute("aria-pressed", "true")
    expect(page.locator("#ide-status")).to_have_text("Paused")
    expect(page.locator("#ide-locals .binding-name", has_text="amount")).to_be_visible()
    page.locator("#ide-continue").click()
    expect(page.locator("#ide-output")).to_have_text("Part 1: 10")

    # Restoring the site retains both split ratios and the project independently.
    page.reload()
    expect(page.locator("#ide-run")).to_be_enabled()
    expect(editor).to_have_value(program)
    assert abs(source.bounding_box()["width"] - resized_width) < 2
    assert abs(output.bounding_box()["height"] - resized_height) < 2
    vertical.dblclick()
    assert abs(source.bounding_box()["width"] - original_width) < 2
    assert abs(output.bounding_box()["height"] - resized_height) < 2
    page.locator("#dock-reset").click()
    assert abs(output.bounding_box()["height"] - original_height) < 2


def check_stack(page, order):
    panes = page.locator("#dock-surface > [data-pane]:visible")
    expect(panes).to_have_count(len(order))
    assert panes.evaluate_all("els => els.map(el => el.dataset.pane)") == order
    boxes = [pane.bounding_box() for pane in panes.all()]
    x, width = boxes[0]["x"], boxes[0]["width"]
    for previous, current in zip(boxes, boxes[1:]):
        assert current["y"] >= previous["y"] + previous["height"]
        assert abs(current["x"] - x) <= 1 and abs(current["width"] - width) <= 1
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    expect(page.get_by_role("separator")).to_have_count(0)
    expect(page.locator("#dock-reset")).to_be_hidden()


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
                check_resizing(page)
                assert not errors, errors
                browser.close()
        finally:
            server.shutdown()
            thread.join()
    print("IDE completion, editing, debugger, and resizable panes passed.")
