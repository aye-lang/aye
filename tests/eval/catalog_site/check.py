import argparse
from html.parser import HTMLParser
from pathlib import Path
import posixpath
import subprocess
import tempfile
import sys
from urllib.parse import unquote, urlsplit


TASK = Path(__file__).resolve().parent
BUILD = TASK.parent / "build.sh"


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.lang = ""
        self.has_list = False
        self.stack = []
        self.texts = {"title": [], "h1": [], "p": []}
        self.links = []
        self.feed(path.read_text(encoding="utf-8"))
        self.close()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "html":
            self.lang = attrs.get("lang", "").lower()
        if tag in {"ul", "ol"}:
            self.has_list = True
        if tag == "li" and "li" in self.stack:
            self.handle_endtag("li")
        if tag in {"p", "h1", "title", "a"} and tag in self.stack:
            self.handle_endtag(tag)
        if tag in self.texts:
            self.texts[tag].append([])
        if tag == "a":
            self.links.append((attrs.get("href"), [], "li" in self.stack and
                               any(t in self.stack for t in ("ol", "ul"))))
        if tag not in {"area", "base", "br", "col", "embed", "hr", "img", "input",
                       "link", "meta", "param", "source", "track", "wbr"}:
            self.stack.append(tag)

    def handle_endtag(self, tag):
        if tag in self.stack:
            last = len(self.stack) - 1 - self.stack[::-1].index(tag)
            del self.stack[last:]

    def handle_data(self, data):
        for tag in self.texts:
            if tag in self.stack:
                self.texts[tag][-1].append(data)
        if "a" in self.stack:
            self.links[-1][1].append(data)

    def require_text(self, tag, expected):
        values = ["".join(chunks).strip() for chunks in self.texts[tag]]
        if expected not in values:
            raise ValueError(f"<{tag}> must contain {expected!r}, got {values!r}")

    def require_document(self, title):
        if self.lang.split("-")[0] != "en":
            raise ValueError("missing English html lang")
        self.require_text("title", title)
        self.require_text("h1", title)


def target(href):
    if not href:
        return None
    url = urlsplit(href)
    if url.scheme or url.netloc or url.path.startswith("/"):
        return None
    return posixpath.normpath(unquote(url.path))


def validate(output, rows):
    index = Page(output / "index.html")
    index.require_document("Field guide")
    if not index.has_list:
        raise ValueError("index.html is missing its list")
    links = [(target(url), "".join(text).strip()) for url, text, listed in index.links if listed]
    expected = [(f"{slug}.html", title) for slug, title, _ in rows]
    if links != expected:
        raise ValueError(f"index list links differ: expected {expected[:3]}, got {links[:3]}")
    for slug, title, description in rows:
        page = Page(output / f"{slug}.html")
        page.require_document(title)
        page.require_text("p", description)
        if not any(target(url) == "index.html" and "".join(text).strip() == "Field guide"
                   for url, text, _ in page.links):
            raise ValueError(f"{slug}.html is missing the link back to the index")


def input_file(path, rows, final_newline=True):
    data = "\n".join("\t".join(row) for row in rows)
    path.write_text(data + ("\n" if rows and final_newline else ""), encoding="utf-8")


def main():
    args = argparse.ArgumentParser()
    args.add_argument("source", type=Path)
    args.add_argument("lang", nargs="?", default="aye")
    options = args.parse_args()
    # Exit 2: no program to judge (scripts/eval.py), not a wrong one.
    if not options.source.is_dir():
        args.error(f"no directory '{options.source}'")
    with tempfile.TemporaryDirectory(prefix="aye-catalog-") as temp:
        root = Path(temp)
        program = root / "catalog"
        subprocess.run(["bash", BUILD, options.lang, options.source.resolve(), program],
                       check=True)
        cases = {
            "empty": [],
            "single": [("red-panda", "Red panda", "From the eastern Himalayas.")],
            "catalog": [
                ("cedar", "Cèdre & pine", 'Needles <b>stay</b> green & smell “sweet”.'),
                ("alpine-2", '"Moss" > stone', 'Literal &lt; signs and a <fern>.'),
                ("ash", "Cèdre & pine", "Same title, different tree."),
            ],
        }
        for name, rows in cases.items():
            output = root / f"out-{name}"
            output.mkdir()
            source = root / "entries.tsv"
            input_file(source, rows, final_newline=name != "catalog")
            subprocess.run([program, source], cwd=output, check=True, timeout=30)
            validate(output, rows)
            print(f"ok {name}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(f"FAIL catalog_site: {error}")
