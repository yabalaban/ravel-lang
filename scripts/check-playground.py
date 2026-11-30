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
    # A tall viewport has spare space below the short home example.
    page.set_viewport_size({"width": 2560, "height": 1600})
    page.goto(base)
    expect(run).to_be_enabled()
    footer = page.locator("footer").bounding_box()
    assert abs(footer["y"] + footer["height"] - 1600) <= 1
    # Documentation colors are present even when page scripts are disabled.
    docs = browser.new_context(java_script_enabled=False, viewport={"width": 1920, "height": 1080}).new_page()
    for path, selector in [("guide.html", ".tok-builtin"), ("examples.html", ".tok-directive"), ("spec.html", "pre.ebnf .tok-function")]:
        docs.goto(urljoin(base, path))
        expect(docs.locator(selector).first).to_be_attached()
        assert docs.locator("footer").bounding_box()["y"] > 1080
    browser.close()
print("Playground run feedback, edited source, static highlighting and responsive footer passed.")
