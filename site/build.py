"""Build a static documentation site and the source bundles used by its playground."""
from hashlib import sha256
from html import escape, unescape
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "_site"
SITE = ROOT / "site"
OUT.mkdir(exist_ok=True)

def write_asset(name, text):
    data = text.encode("utf-8")
    (OUT / name).write_bytes(data)
    return f"./{name}?v={sha256(data).hexdigest()[:12]}"


css_url = write_asset("style.css", (SITE / "style.css").read_text())
highlight_url = write_asset("highlight.mjs", (SITE / "highlight.mjs").read_text())
demo_source = (ROOT / "web/demo.mjs").read_text().replace("'./highlight.mjs'", f"'{highlight_url}'")
demo_url = write_asset("demo.mjs", demo_source)

EXAMPLES = {
    "depths": ("Depth readings", "Count rises between adjacent readings, then compare three-reading windows."),
    "beacon-tape": ("Beacon tape", "Scan a noisy transmission for pulses and switches, then total the readings heard while the receiver was listening."),
    "paper-folds": ("Paper folds", "Recognize dots and crease instructions, reflect the coordinates and count the marks that survive each fold."),
    "signal-marker": ("Signal marker", "Find the first window of four distinct characters, then tune the receiver to seven."),
    "tide-crossing": ("Tidal causeway", "Find a crossing before the tide rises by searching over position and time together."),
    "assembly": ("Assembly interpreter", "Parse instructions in a second module and execute them against a register map."),
    "maze": ("Shortest paths", "Search a maze with turn costs and count the tiles on at least one best route."),
    "transfers": ("Fewest transfers", "Trace an unweighted route between stations with breadth-first search."),
    "integers": ("Exact arithmetic", "Compute beyond the range of a signed 64-bit integer."),
}
TOUR_LESSONS = {
    "readings": "Values and answers",
    "recognition": "Recognize a reading",
    "dispatch": "Use the grammar as a pattern",
    "relays": "Follow a pulse through a network",
}
NAV = {"tour": "Tour", "guide": "Guide", "features": "Features", "examples": "Examples", "spec": "Specification"}


def markdown(text):
    return subprocess.run(
        ["pandoc", "--from=gfm", "--to=html5", "--wrap=none"],
        input=text, text=True, capture_output=True, check=True,
    ).stdout


def code(text, language=""):
    return f'<pre class="{escape(language)}"><code>{escape(text)}</code></pre>'


def link_example(name, label="Run example"):
    return f'<a class="open-example" href="index.html?example={name}#playground">{escape(label)} <span aria-hidden="true">→</span></a>'


def cards():
    blocks = []
    for key in ["beacon-tape", "signal-marker", "maze"]:
        title, info = EXAMPLES[key]
        blocks.append(f'<a class="example-card" href="examples.html#{key}"><h3>{title} <span aria-hidden="true">→</span></h3><p>{info}</p></a>')
    return "".join(blocks)


def toc(body):
    items = []
    for slug, label in re.findall(r'<h2 id="([^"]+)">(.+?)</h2>', body):
        items.append(f'<li><a href="#{slug}">{label}</a></li>')
    return '<aside class="contents"><h2>On this page</h2><ul>' + ''.join(items) + '</ul></aside>'


def highlight_examples(body):
    # Both Pandoc fences and the fixture renderer emit this pre/code structure.
    blocks = re.compile(r'(<pre class="(rl|ebnf)"><code>)(.*?)(</code></pre>)', re.DOTALL)
    snippets = [(m[2], unescape(m[3])) for m in blocks.finditer(body)]
    if not snippets:
        return body
    rendered = subprocess.run(
        ["node", SITE / "render-code.mjs"], input=json.dumps(snippets),
        text=True, capture_output=True, check=True,
    )
    colors = iter(json.loads(rendered.stdout))
    return blocks.sub(lambda m: m[1] + next(colors) + m[4], body)


def page(slug, title, body):
    links = "".join(
        f'<a href="{key}.html"' + (' aria-current="page"' if key == slug else '') + f'>{label}</a>'
        for key, label in NAV.items()
    )
    if slug != "index":
        body = f'<div class="doc-layout">{toc(body)}<article>{body}</article></div>'
    else:
        body += f'<script type="module" src="{demo_url}"></script>'
    doc = f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="theme-color" content="#f5f2e9"><title>{escape(title)} · Ravel</title>
<link rel="icon" href="data:,"><link rel="stylesheet" href="{css_url}"></head><body>
<a class="skip" href="#main">Skip to content</a>
<header><div class="container mast"><a class="brand" href="index.html" aria-label="Ravel home"><i aria-hidden="true"></i>ravel</a>
<nav aria-label="Documentation">{links}</nav><a class="github" href="https://github.com/yabalaban/ravel-lang">GitHub <span aria-hidden="true">→</span></a></div></header>
<main id="main" class="container">{highlight_examples(body)}</main>
<footer><div class="container"><a class="foot-brand" href="index.html">Ravel</a><a href="embedding.html">Embedding Ravel</a><a href="release.html">Release notes</a><a href="https://github.com/yabalaban/ravel-lang/tree/main/evolution">Evolution</a><a href="spec.html">Specification v0.1.0</a></div></footer>
</body></html>"""
    (OUT / f"{slug}.html").write_text(doc)


def collect_bundle():
    examples = {}
    for key, (title, description) in EXAMPLES.items():
        base = ROOT / "examples" / key
        sources, resources = {}, {}
        for file in sorted(base.rglob("*")):
            if file.is_file() and file.name != "expected.txt":
                group = sources if file.suffix == ".rl" else resources
                group[file.relative_to(base).as_posix()] = file.read_bytes().decode()
        examples[key] = dict(title=title, description=description, sources=sources, resources=resources)
    for name, title in TOUR_LESSONS.items():
        source = (SITE / "tour" / f"{name}.rl").read_text()
        examples[f"tour-{name}"] = dict(title=f"Tour · {title}", sources={"main.rl": source}, resources={})
    library = {p.relative_to(ROOT).as_posix(): p.read_text() for p in sorted((ROOT / "std").rglob("*.rl"))}
    (OUT / "bundle.json").write_text(json.dumps(dict(examples=examples, library=library), ensure_ascii=False))
    return examples


def examples_page(examples):
    sections = ["<h1>Worked examples</h1><p>Each program includes its source, sample input and expected answers. Open an example in the playground to change any file.</p>"]
    for key, (title, desc) in EXAMPLES.items():
        entry = examples[key]
        sections.extend([f'<h2 id="{key}">{title}</h2>', f'<p>{desc}</p>', link_example(key)])
        for filename in ["main.rl", *(n for n in entry["sources"] if n != "main.rl")]:
            sections.extend([f'<h3>{escape(filename)}</h3>', code(entry["sources"][filename], "rl")])
        for filename, content in entry["resources"].items():
            sections.extend([f'<h3>{escape(filename)}</h3>', code(content)])
        answers = (ROOT / "examples" / key / "expected.txt").read_text().splitlines()
        sections.extend(["<h3>Expected answers</h3>", code("\n".join(f"Part {i}: {a}" for i, a in enumerate(answers, 1)))])
    return "".join(sections)


def tour_page(examples):
    # Share the exact source between each lesson and its editable playground.
    def program(match):
        key = match[1]
        project = examples[key]
        source = project["sources"]["main.rl"].rstrip("\n")
        action = link_example(key, "Open in playground")
        return f"```rl\n{source}\n```\n\n{action}"

    text = (SITE / "tour.md").read_text()
    return markdown(re.sub(r"^\{\{program:([a-z-]+)\}\}$", program, text, flags=re.MULTILINE))


examples = collect_bundle()
page("tour", "A tour of Ravel", tour_page(examples))
page("features", "Language features", markdown((SITE / "features.md").read_text()))
starter_key = "tour-recognition"
starter = examples[starter_key]
home = (SITE / "home.html").read_text().replace("{{examples}}", cards())
home = home.replace("{{starter-key}}", starter_key).replace("{{starter-title}}", escape(starter["title"]))
page("index", "A language for programming puzzles", home.replace("{{starter-source}}", escape(starter["sources"]["main.rl"])))
page("guide", "Getting started", markdown((SITE / "guide.md").read_text()))
page("examples", "Worked examples", examples_page(examples))
page("spec", "Language specification", markdown((ROOT / "SPEC.md").read_text()))
embedding = (ROOT / "docs/embedding.md").read_text()
embedding = embedding.replace("../web/compiler.mjs", "compiler.mjs").replace("../SPEC.md", "spec.html")
page("embedding", "Embedding Ravel", markdown(embedding))
release = (ROOT / "docs/releases/v0.1.0.md").read_text()
release = re.sub(r"\.\./\.\./examples/([\w-]+)/", r"examples.html#\1", release)
release = release.replace("../../site/guide.md", "guide.html").replace("../embedding.md","embedding.html")
release = release.replace("../../ROADMAP.md", "https://github.com/yabalaban/ravel-lang/blob/main/ROADMAP.md")
page("release", "Release notes", markdown(release))
