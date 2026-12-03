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
from urllib.parse import parse_qs, unquote, urldefrag, urljoin, urlsplit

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


def check_docs(docs, base):
    nav = {"tour": "Tour", "features": "Features", "examples": "Examples", "library": "Library", "spec": "Specification", "ide": "IDE"}
    page_ids, links = {}, []
    bundle = docs.request.get(urljoin(base, "bundle.json")).json()
    examples = bundle["examples"]
    modules = {"library-" + path[4:-3].replace("/", "-"): source for path, source in bundle["library"].items()}
    for slug in ("index", *nav, "embedding", "release", *modules):
        url = urljoin(base, f"{slug}.html")
        docs.goto(url)
        menu = docs.get_by_role("navigation", name="Main")
        expect(menu.get_by_role("link")).to_have_text(list(nav.values()))
        assert menu.get_by_role("link").evaluate_all("nodes => nodes.map(n => n.getAttribute('href'))") == [f"{key}.html" for key in nav]
        expect(docs.locator("h1")).to_have_count(1)
        if slug in nav:
            expect(menu.locator('[aria-current="page"]')).to_have_text(nav[slug])
        if slug in modules:
            expect(menu.locator('[aria-current="location"]')).to_have_text("Library")
            assert docs.locator(".module-source pre code").text_content() == modules[slug]
            assert docs.evaluate("document.documentElement.scrollWidth <= innerWidth"), slug
        elif slug not in ("index", "ide"):
            title = docs.locator("h1")
            expect(docs).to_have_title(f"{title.inner_text()} · Ravel")
            assert title.bounding_box()["y"] < docs.locator(".contents").bounding_box()["y"]
            assert docs.evaluate("document.documentElement.scrollWidth <= innerWidth"), slug
        ids = docs.locator("[id]").evaluate_all("nodes => nodes.map(n => n.id)")
        assert len(ids) == len(set(ids)), f"Duplicate ID on {slug}"
        page_ids[url] = set(ids)
        for href in docs.locator("a[href]").evaluate_all("nodes => nodes.map(n => n.href)"):
            if href.startswith(base):
                links.append((url, href))
    for source, href in links:
        path, fragment = urldefrag(href)
        parts = urlsplit(path)
        target = parts._replace(query="").geturl()
        if target.endswith("/"):
            target += "index.html"
        if target.endswith(".html"):
            assert target in page_ids, (source, href)
            assert not fragment or unquote(fragment) in page_ids[target], (source, href)
            for key in parse_qs(parts.query).get("example", []):
                assert key in examples, (source, href)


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
    page.get_by_role("navigation", name="Main").get_by_role("link", name="Tour", exact=True).click()
    expect(page.get_by_role("heading", name="Tour", level=1)).to_be_visible()

    # Follow the same lesson links a reader uses and edit the programs they open.
    lessons = [
        ("tour-recognition", "Part 1: 3\nPart 2: 10", "pulse(?)", "pulse(5)", "Part 2: 15"),
        ("tour-syntax", "Part 1: true", "7 from", "12 from", "Part 1: false"),
        ("tour-grid", "Part 1: (2, 1)\nPart 2: .", "..E", ".#E", "Part 2: #"),
        ("tour-output", "Part 1: 750\nPart 2: Walk 750 m\nPart 3: Distance(750)", "750", "900", "Part 2: Walk 900 m"),
        ("tour-relays", "Part 1: 2", '"oak" -> "elm";', '"oak" -> "ash";', "Part 1: 1"),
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
        if key == "tour-output":
            page.get_by_role("button", name="distance.rl", exact=True).click()
            editor.fill(editor.input_value().replace('"m"', '"meters"'))
            run.click()
            expect(output).to_have_text("Part 1: 900\nPart 2: Walk 900 meters\nPart 3: Distance(900)")
        page.go_back()
    nav = page.get_by_role("navigation", name="Main")
    nav.get_by_role("link", name="Features", exact=True).click()
    for heading in ("Base types and storage", "Extending syntax", "Native execution, WebAssembly, and debugging"):
        expect(page.get_by_role("heading", name=heading, exact=True)).to_be_attached()
    expect(page.get_by_role("link", name="Wasm emitter", exact=True)).to_be_attached()
    programs = page.locator("article pre.rl code").all_text_contents()
    answers = [
        ["12"], ["(3, 9)"], ["4", "3", "3", "3"], ["(5, 8)"], ["(3, 18)"],
        ["[3, 1]"], ["[4, 0, 0]"], ["2"], ["{id: 7}", "Admit #7", "Ticket(7)"], ["42"],
    ]
    assert len(programs) == len(answers), "Update the expected results for the runnable Features examples"
    page.goto(base)
    for program, answer in zip(programs, answers):
        editor.fill(program)
        run.click()
        expect(output).to_have_text("\n".join(f"Part {i}: {value}" for i, value in enumerate(answer, 1)))
    nav.get_by_role("link", name="Examples", exact=True).click()
    page.set_viewport_size({"width": 320, "height": 740})
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    for key, answer in [("metered-billing", "Part 1: 214\nPart 2: 120"),
                        ("packet-stream", "Part 1: 14\nPart 2: 37")]:
        page.locator(f'article a[href="index.html?example={key}#playground"]').click()
        run.click()
        expect(output).to_have_text(answer)
        page.go_back()
    # Keep the expanded navigation inside tablet viewports as well as phone widths.
    page.set_viewport_size({"width": 704, "height": 900})
    github_link = page.locator("header .github").bounding_box()
    assert github_link["x"] + github_link["width"] <= 704
    # Documentation colors are present even when page scripts are disabled.
    docs = browser.new_context(java_script_enabled=False, viewport={"width": 1920, "height": 1080}).new_page()
    for path, selector in [("examples.html", ".tok-directive"), ("tour.html", ".tok-builtin"), ("features.html", ".tok-function"), ("features.html", ".tok-interpolation"), ("spec.html", "pre.ebnf .tok-function")]:
        docs.goto(urljoin(base, path))
        expect(docs.locator(selector).first).to_be_attached()
        footer = docs.locator("footer").bounding_box()
        assert footer["y"] + footer["height"] >= 1079
    docs.set_viewport_size({"width": 320, "height": 740})
    check_docs(docs, base)
    browser.close()
print("Playground runs, tour experiments, compiler examples, documentation links, highlighting and responsive layout passed.")
