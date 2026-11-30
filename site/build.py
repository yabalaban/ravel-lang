"""Build the project Pages site with relative links and no browser dependencies."""
from pathlib import Path
from html import escape
import subprocess

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "_site"
OUT.mkdir(exist_ok=True)
nav = {"index": "Ravel", "guide": "Getting started", "examples": "Examples", "spec": "Specification"}
examples = ["# Worked examples"]
for folder in sorted((ROOT / "examples").iterdir()):
    examples.append("## " + folder.name.title())
    for file in sorted(folder.iterdir()):
        examples.append("### " + file.name + "\n\n```" + ("rl" if file.suffix == ".rl" else "text") + "\n" + file.read_text() + "```")
intro = """# Ravel

Ravel is a programming language for puzzles. Its Rust compiler runs natively and in WebAssembly. Try the first milestone with integer expressions and numbered answers.

<label for="program">main.rl</label>
<textarea id="program" rows="4" style="display:block;width:95%;font:inherit">let limit = 9_223_372_036_854_775_807
part 1 = limit + 1</textarea>
<button id="run" type="button">Compile and run</button>
<pre id="result" aria-live="polite">Ready.</pre>

Read the [guide](guide.html), browse the [examples](examples.html), or open the [language specification](spec.html).
"""
pages = {"index": intro, "guide": "# Getting started\n\n" + (ROOT/"site/guide.md").read_text(), "examples": "\n\n".join(examples), "spec": (ROOT/"SPEC.md").read_text()}
css = """body{margin:0;background:#f7f5ee;color:#19291f;font:18px/1.62 system-ui}nav,main{max-width:54rem;margin:auto;padding:1.3rem}nav{display:flex;gap:1.4rem;flex-wrap:wrap;border-bottom:1px solid #bdc8b9}a{color:#216443}nav a[aria-current]{font-weight:bold}h1,h2{font-family:Georgia,serif;line-height:1.15}h1{font-size:clamp(2.7rem,7vw,4.2rem)}h2{margin-top:2.7rem}pre{background:#162b21;color:#e3f5d6;padding:1.1rem;overflow:auto;border-radius:.4rem}td,th{padding:.45rem;text-align:left;border-bottom:1px solid #c9d1c6}table{display:block;overflow:auto}code{font-size:.9em}"""
for slug, markdown in pages.items():
    body = subprocess.run(["pandoc","-f","gfm","-t","html5","--wrap=none"],input=markdown,text=True,capture_output=True,check=True).stdout
    links = " ".join(f'<a href="{key}.html"'+(' aria-current="page"' if key == slug else '')+f'>{label}</a>' for key,label in nav.items())
    if slug == "index":
        body += '<script type="module" src="./demo.mjs"></script>'
    (OUT / f"{slug}.html").write_text(f'<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{escape(nav[slug])} · Ravel</title><style>{css}</style><nav>{links}</nav><main>{body}</main></html>')
