"""Exercise the built Pages UI with Chromium. Pass a public site URL to test a deployment."""
import os
import re
import shutil
import sys
from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
from urllib.parse import urljoin

from playwright.sync_api import expect, sync_playwright


@contextmanager
def site():
    if len(sys.argv) > 1:
        yield sys.argv[1].rstrip("/") + "/"
        return
    directory = Path(__file__).resolve().parents[1] / "_site"
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=directory)) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}/"
        finally:
            server.shutdown()
            thread.join()


with site() as base, sync_playwright() as playwright:
    binary = os.environ.get("RAVEL_CHROME") or shutil.which("google-chrome") or shutil.which("chromium")
    browser = playwright.chromium.launch(executable_path=binary)
    context = browser.new_context(viewport={"width": 2560, "height": 1440})
    page = context.new_page()
    page.goto(urljoin(base, "index.html?example=maze#playground"))
    run = page.get_by_role("button", name="Run", exact=True)
    status = page.locator("#run-status")
    output = page.locator("#result")
    expect(run).to_be_enabled()
    expect(output).to_have_text("Click Run to see the answers.")
    expect(page.locator("#ink .tok-function").first).to_be_visible()
    for number in (1, 2):
        run.click()
        expect(status).to_have_text(re.compile(rf"Run {number} complete · \d+ ms"))
        expect(output).to_have_text("Part 1: 3006\nPart 2: 13")
    context.set_offline(True)
    editor = page.locator("#program")
    editor.fill("part 1 = 42")
    expect(status).to_have_text("Edited · run again")
    editor.press("Control+Enter")
    expect(status).to_contain_text("Run 3 complete")
    expect(output).to_have_text("Part 1: 42")
    editor.fill("part 1 = unknown")
    run.click()
    expect(status).to_contain_text("Run 4 failed")
    expect(output).to_contain_text("compile/type")
    context.set_offline(False)
    page.set_viewport_size({"width": 390, "height": 844})
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    # A new visitor can run the visible starter with one click, even on a cold load.
    held = []
    page.route("**/ravelc.wasm", lambda route: held.append(route))
    with page.expect_request("**/ravelc.wasm"):
        page.goto(base, wait_until="domcontentloaded")
    hero_run = page.get_by_role("button", name="Run the example")
    expect(hero_run).to_be_enabled()
    assert hero_run.bounding_box()["y"] + hero_run.bounding_box()["height"] <= 844
    assert "pulse(?)" in editor.input_value()
    hero_run.click()
    assert len(held) == 1
    held[0].continue_()
    page.unroute("**/ravelc.wasm")
    expect(status).to_contain_text("Run 1 complete")
    expect(output).to_have_text("Part 1: 3\nPart 2: 10")
    expect(page.locator("#starter-hint")).to_be_visible()
    editor.fill(editor.input_value().replace("pulse(?)", "pulse(5)"))
    run.click()
    expect(output).to_have_text("Part 1: 3\nPart 2: 15")
    expect(page.locator("#starter-hint")).to_be_hidden()
    expect(page.get_by_role("link", name="Evolution", exact=True)).to_have_attribute(
        "href", "https://github.com/yabalaban/ravel-lang/tree/main/evolution")
    # A tall viewport has spare space below the short home example.
    page.set_viewport_size({"width": 2560, "height": 1600})
    page.goto(base)
    expect(run).to_be_enabled()
    footer = page.locator("footer").bounding_box()
    assert abs(footer["y"] + footer["height"] - 1600) <= 1
    page.get_by_role("navigation", name="Documentation").get_by_role("link", name="Tour", exact=True).click()
    expect(page.get_by_role("heading", name="A tour of Ravel")).to_be_visible()

    # Follow the same lesson links a reader uses and edit the programs they open.
    lessons = [
        ("tour-readings", "Part 1: 98\nPart 2: 1", "90", "9", "Part 1: 17\nPart 2: 1"),
        ("tour-recognition", "Part 1: 3\nPart 2: 10", "pulse(?)", "pulse(5)", "Part 1: 3\nPart 2: 15"),
        ("tour-dispatch", "Part 1: 7", "    _ => 0;\n", "", "[run/match]"),
        ("tour-relays", "Part 1: Some(9)\nPart 2: None", '"island";', '"ridge" -> "island";', "Part 2: Some(9)"),
    ]
    for key, answer, old, new, changed in lessons:
        page.locator(f'article a[href="index.html?example={key}#playground"]').click()
        expect(page.locator("#example")).to_have_value(key)
        run.click()
        expect(output).to_have_text(answer)
        source = editor.input_value()
        assert old in source
        editor.fill(source.replace(old, new))
        run.click()
        expect(output).to_contain_text(changed)
        page.go_back()
    page.locator('article a[href="index.html?example=beacon-tape#playground"]').click()
    page.get_by_role("button", name="tape.txt", exact=True).click()
    editor.fill(editor.input_value().replace("quiet()", "listen()", 1))
    run.click()
    expect(output).to_have_text("Part 1: 98\nPart 2: 98")
    page.get_by_role("navigation", name="Documentation").get_by_role("link", name="Features", exact=True).click()
    expect(page.get_by_role("heading", name="Language features")).to_be_visible()
    for key in ("beacon-tape", "paper-folds", "signal-marker", "tide-crossing"):
        expect(page.locator(f'article a[href="index.html?example={key}#playground"]').first).to_be_attached()
    page.set_viewport_size({"width": 320, "height": 740})
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    # Documentation colors are present even when page scripts are disabled.
    docs = browser.new_context(java_script_enabled=False, viewport={"width": 1920, "height": 1080}).new_page()
    for path, selector in [("guide.html", ".tok-builtin"), ("examples.html", ".tok-directive"), ("tour.html", ".tok-builtin"), ("features.html", ".tok-function"), ("spec.html", "pre.ebnf .tok-function")]:
        docs.goto(urljoin(base, path))
        expect(docs.locator(selector).first).to_be_attached()
        assert docs.locator("footer").bounding_box()["y"] > 1080
    browser.close()
print("Playground runs, tour experiments, feature links, static highlighting and responsive layout passed.")
