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
IDE = ROOT / "ide"
OUT.mkdir(exist_ok=True)

def write_asset(name, text):
    data = text.encode("utf-8")
    (OUT / name).write_bytes(data)
    return f"./{name}?v={sha256(data).hexdigest()[:12]}"


css_url = write_asset("style.css", (SITE / "style.css").read_text())

def module_asset(path, dependencies):
    source = path.read_text()
    for name, asset_url in dependencies.items():
        specifier = name if name.startswith(".") else f"./{name}"
        source = source.replace(f"'{specifier}'", f"'{asset_url}'")
    return write_asset(path.name, source)


shared = {name: write_asset(name, (ROOT / "web" / name).read_text())
          for name in ("format.mjs", "toolchain.mjs")}
tokens_url = write_asset("tokens.mjs", (IDE / "tokens.mjs").read_text())
highlight_url = module_asset(SITE / "highlight.mjs", {"../ide/tokens.mjs": tokens_url})
completion_url = module_asset(IDE / "completion.mjs", {"tokens.mjs": tokens_url})
demo_url = module_asset(ROOT / "web/demo.mjs", {**shared, "highlight.mjs": highlight_url, "completion.mjs": completion_url})
editor_url = module_asset(IDE / "editor.mjs", {"highlight.mjs": highlight_url, "completion.mjs": completion_url})
layout_url = write_asset("layout.mjs", (IDE / "layout.mjs").read_text())
workspace_url = module_asset(IDE / "workspace.mjs", {**shared, "editor.mjs": editor_url, "layout.mjs": layout_url})
workspace_style = write_asset("workspace.css", (IDE / "workspace.css").read_text())

EXAMPLE_GROUPS = {
    "Values and collections": {
        "integers": ("Exact arithmetic", "Compute beyond the range of a signed 64-bit integer."),
        "depths": ("Depth readings", "Count rises between adjacent readings, then compare three-reading windows."),
        "signal-marker": ("Signal marker", "Find the first window of four distinct characters, then tune the receiver to seven."),
        "signal-ranking": ("Signal ranking", "Find the two most frequent signal IDs and the two smallest readings. Break frequency ties in first-seen order."),
        "dial-rotations": ("Dial rotations", "Fold left and right turns into a dial position and two counts. Track stops at zero and every click that reaches zero along the way."),
    },
    "Patterns and language extensions": {
        "beacon-tape": ("Beacon tape", "Scan a noisy transmission for pulses and switches, then total the readings heard while the receiver was listening."),
        "paper-folds": ("Paper folds", "Recognize dots and crease instructions, reflect the coordinates and count the marks that survive each fold."),
        "metered-billing": ("Metered billing", "Define a tariff syntax in its own module, then apply tiered prices to meter readings."),
        "packet-stream": ("Run-length packet stream", "Give a generic packet stream its own iterator. Inspect a prefix even when one packet represents a trillion values."),
        "assembly": ("Assembly interpreter", "Parse instructions in a second module and execute them against a register map."),
    },
    "Graphs and state spaces": {
        "transfers": ("Fewest transfers", "Trace an unweighted route between stations with breadth-first search."),
        "tide-crossing": ("Tidal causeway", "Find a crossing before the tide rises by searching over position and time together."),
        "maze": ("Shortest paths", "Search a maze with turn costs and count the tiles on at least one best route."),
    },
}
EXAMPLES = {key: info for group in EXAMPLE_GROUPS.values() for key, info in group.items()}
TOUR_LESSONS = {
    "recognition": "Patterns",
    "syntax": "Syntax",
    "grid": "Grids",
    "relays": "Graphs",
    "output": "Modules and output",
}
OLD_IDS = {
    "tour": {"tour": "a-tour-of-ravel"},
    "features": {"features": "language-features", "text-patterns": "grammars"},
    "release": {"release-notes-for-v010": "ravel-010"},
}
NAV = {"tour": "Tour", "features": "Features", "examples": "Examples", "library": "Library", "spec": "Specification", "ide": "IDE"}
published_pages = set()


def markdown(text):
    return subprocess.run(
        ["pandoc", "--from=gfm", "--to=html5", "--wrap=none"],
        input=text, text=True, capture_output=True, check=True,
    ).stdout


def code(text, language=""):
    return f'<pre class="{escape(language)}"><code>{escape(text)}</code></pre>'


def link_example(name):
    return f'<a class="open-example" href="index.html?example={name}#playground">Open in playground <span aria-hidden="true">→</span></a>'


def cards():
    blocks = []
    for key in ["beacon-tape", "metered-billing", "maze"]:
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


def page(slug, body):
    def page_link(key, label):
        current = ' aria-current="page"' if key == slug else (' aria-current="location"' if key == 'library' and slug.startswith('library-') else '')
        return f'<a href="{key}.html"{current}>{label}</a>'

    links = "".join(page_link(key, label) for key, label in NAV.items())
    heading = re.search(r"<h1[^>]*>(.*?)</h1>", body, re.DOTALL)[1]
    title = " ".join(unescape(re.sub(r"<[^>]+>", "", heading.replace("<br>", " "))).split())
    extra_style = ""
    if slug == "ide":
        extra_style = f'<link rel="stylesheet" href="{workspace_style}">'
        body += f'<script type="module" src="{workspace_url}"></script>'
    elif slug.startswith("library-"):
        body = f'<article class="module-source">{body}</article>'
    elif slug != "index":
        contents = toc(body)
        for current, previous in OLD_IDS.get(slug, {}).items():
            body = body.replace(f'id="{current}">', f'id="{current}"><span id="{previous}"></span>', 1)
        intro, heading, sections = body.partition("<h2 ")
        body = (f'<article class="doc-layout"><div class="doc-intro">{intro}</div>'
                f'{contents}<div class="doc-body">{heading}{sections}</div></article>')
    else:
        body += f'<script type="module" src="{demo_url}"></script>'

    doc = f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="theme-color" content="#f5f2e9"><title>{escape(title)} · Ravel</title>
<link rel="icon" href="data:,"><link rel="stylesheet" href="{css_url}">{extra_style}</head><body>
<a class="skip" href="#main">Skip to content</a>
<header><div class="container mast"><a class="brand" href="index.html" aria-label="Ravel home"><i aria-hidden="true"></i>ravel</a>
<nav aria-label="Main">{links}</nav><a class="github" href="https://github.com/yabalaban/ravel-lang">GitHub <span aria-hidden="true">→</span></a></div></header>
<main id="main" class="container">{highlight_examples(body)}</main>
<footer><div class="container"><a class="foot-brand" href="index.html">Ravel</a>{page_link("embedding", "Embedding Ravel")}{page_link("release", "Release notes")}<a href="https://github.com/yabalaban/ravel-lang/tree/main/evolution">Evolution</a>{page_link("spec", "Specification")}</div></footer>
</body></html>"""
    path = OUT / f"{slug}.html"
    path.write_text(doc)
    published_pages.add(path)


def project(base, title, description):
    sources, resources = {}, {}
    for file in sorted(base.rglob("*")):
        if file.is_file() and file.name != "expected.txt":
            group = sources if file.suffix == ".rl" else resources
            group[file.relative_to(base).as_posix()] = file.read_bytes().decode()
    return dict(title=title, description=description, sources=sources, resources=resources)


def collect_bundle():
    examples = {key: project(ROOT / "examples" / key, title, description)
                for key, (title, description) in EXAMPLES.items()}
    for name, title in TOUR_LESSONS.items():
        base = SITE / "tour" / name
        if base.is_dir():
            lesson = project(base, f"Tour · {title}", "Edit the distance in main.rl or change how distance.rl displays it.")
        else:
            lesson = dict(title=f"Tour · {title}", sources={"main.rl": base.with_suffix(".rl").read_text()}, resources={})
        examples[f"tour-{name}"] = lesson
    library = {p.relative_to(ROOT).as_posix(): p.read_text() for p in sorted((ROOT / "std").rglob("*.rl"))}
    (OUT / "stdlib.json").write_text(json.dumps(library, ensure_ascii=False))
    (OUT / "bundle.json").write_text(json.dumps(dict(examples=examples, library=library), ensure_ascii=False))
    return examples, library


def examples_page(examples):
    sections = ['<h1 id="examples">Examples</h1><p>Each program includes source, any input files, and expected answers. Open it in the playground to try a different input or change a line.</p>']
    sections.append('<ul class="example-index">')
    for heading, group in EXAMPLE_GROUPS.items():
        links = [f'<a href="#{key}">{escape(title)}</a>' for key, (title, _) in group.items()]
        sections.append(f'<li><strong>{escape(heading)}</strong> ' + ' · '.join(links) + '</li>')
    sections.append('</ul>')
    for heading, group in EXAMPLE_GROUPS.items():
        slug = heading.lower().replace(" ", "-")
        sections.append(f'<h2 id="{slug}">{heading}</h2>')
        for key, (title, desc) in group.items():
            entry = examples[key]
            sections.extend([f'<h3 id="{key}">{title}</h3>', f'<p>{desc}</p>', link_example(key)])
            for filename in ["main.rl", *(n for n in entry["sources"] if n != "main.rl")]:
                sections.extend([f'<h4>{escape(filename)}</h4>', code(entry["sources"][filename], "rl")])
            for filename, content in entry["resources"].items():
                sections.extend([f'<h4>{escape(filename)}</h4>', code(content)])
            answers = (ROOT / "examples" / key / "expected.txt").read_text().splitlines()
            sections.extend(["<h4>Expected answers</h4>", code("\n".join(f"Part {i}: {a}" for i, a in enumerate(answers, 1)))])
    return "".join(sections)


def lesson_page(filename, examples):
    # Share the exact source between each lesson and its editable playground.
    def program(match):
        key = match[1]
        sources = examples[key]["sources"]
        blocks = []
        for name in sorted(sources, key=lambda name: name == "main.rl"):
            if len(sources) > 1:
                blocks.append(f"**`{name}`**")
            blocks.append(f"```rl\n{sources[name].rstrip()}\n```")
        return "\n\n".join([*blocks, link_example(key)])

    text = (SITE / filename).read_text()
    return markdown(re.sub(r"^\{\{program:([a-z-]+)\}\}$", program, text, flags=re.MULTILINE))


def library_pages(library):
    paths = {path.removeprefix("std/"): "library-" + path[4:-3].replace("/", "-") for path in library}
    guide = (ROOT / "std/README.md").read_text()
    guide = re.sub(r"\]\(([^)]+\.rl)\)", lambda m: "](" + paths[m[1]] + ".html)", guide)
    page("library", markdown(guide))
    for relative, slug in paths.items():
        path = "std/" + relative
        body = ('<a href="library.html">← Standard library</a>'
                f'<h1>{escape(relative)}</h1>'
                f'<p><code>{escape(path)}</code> · <a href="https://github.com/yabalaban/ravel-lang/blob/main/{escape(path)}">View on GitHub</a></p>')
        page(slug, body + code(library[path], "rl"))


examples, library = collect_bundle()
library_pages(library)
page("tour", lesson_page("tour.md", examples))
page("features", markdown((SITE / "features.md").read_text()))
starter_key = "tour-recognition"
starter = examples[starter_key]
home = (SITE / "home.html").read_text().replace("{{examples}}", cards())
home = home.replace("{{starter-key}}", starter_key).replace("{{starter-title}}", escape(starter["title"]))
page("index", home.replace("{{starter-source}}", escape(starter["sources"]["main.rl"])))
page("examples", examples_page(examples))
spec = (ROOT / "SPEC.md").read_text().replace("](evolution/", "](https://github.com/yabalaban/ravel-lang/blob/main/evolution/")
page("spec", markdown(spec.replace("https://github.com/yabalaban/ravel-lang/blob/main/std/README.md", "library.html")))
embedding = (ROOT / "docs/embedding.md").read_text()
embedding = embedding.replace("../web/compiler.mjs", "compiler.mjs").replace("../SPEC.md", "spec.html")
page("embedding", markdown(embedding.replace("../std/README.md", "library.html")))
release = (ROOT / "docs/releases/v0.1.0.md").read_text()
release = re.sub(r"\.\./\.\./examples/([\w-]+)/", r"examples.html#\1", release)
release = release.replace("../embedding.md","embedding.html")
release = release.replace("../../ROADMAP.md", "https://github.com/yabalaban/ravel-lang/blob/main/ROADMAP.md")
page("release", markdown(release))

seed = {"entry": "main.rl", "sources": {"main.rl": (IDE / "starter.rl").read_text()}, "resources": {"input.txt": "2\n3\n5\n"}}
seed_json = json.dumps(seed).replace("<", r"\u003c")
workspace = (IDE / "workspace.html").read_text()
page("ide", workspace + f'<script id="workspace-seed" type="application/json">{seed_json}</script>')

# Check against this build's routes so stale pages cannot hide moved modules.
for page_path in published_pages:
    for target in re.findall(r'href="(library-[^"#?]+\.html)', page_path.read_text()):
        if OUT / target not in published_pages:
            raise ValueError(f"{page_path.name} links to missing module {target}")

# Incremental builds publish the same route set as a clean checkout.
for obsolete in set(OUT.glob("*.html")) - published_pages:
    obsolete.unlink()
