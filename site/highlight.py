#!/usr/bin/env python3
"""Copy the Aye sources into the pages of the site, with syntax colors.

Every `<pre ... data-sample="NAME.aye"><code>...</code></pre>` block in
public/index.html and public/showcase/index.html gets the text of
samples/NAME.aye, HTML-escaped and wrapped in `<span class="k|t|s|n|c|b|f">`
per token. A name with a slash is a path from site/ instead, such as
demos/stale/main.aye or ../tests/eval/rest_json/solution.aye. With `data-lines` on the `<pre>`, each line is a
`<span class="line" data-n="its number">`. The colors are done here, at edit
time, not by a script of the page.

    python3 site/highlight.py           rewrite the pages in place
    python3 site/highlight.py --check   exit 1 if a block differs from its
                                        sample, or a sample is on no page
"""
import html
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PAGES = [os.path.join("public", "index.html"), os.path.join("public", "showcase", "index.html")]
SAMPLES = os.path.join(HERE, "samples")

KEYWORDS = set("""
as break catch comptime continue defer else enum errdefer error extern false fn
for if import in interface let match mut null pub return struct test true try
type var where while
""".split())
TYPES = set("""
bool f32 f64 i8 i16 i32 i64 isize u8 u16 u32 u64 usize void noreturn
c_int c_uint c_long c_ulong c_char Self
""".split())

TOKEN = re.compile(r"""
    (?P<c>//[^\n]*)
  | (?P<s>"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])')
  | (?P<b>@[A-Za-z_]\w*)
  | (?P<n>\b(?:0x[0-9a-fA-F_]+|\d[\d_]*(?:\.\d+)?)\b)
  | (?P<i>[A-Za-z_]\w*)
""", re.VERBOSE)

BLOCK = re.compile(r'(<pre[^>]*\bdata-sample="([^"]+)"[^>]*><code>)(.*?)(</code></pre>)', re.S)


def highlight(src):
    out = []
    pos = 0
    prev = ""
    for m in TOKEN.finditer(src):
        out.append(html.escape(src[pos:m.start()], quote=False))
        text = m.group(0)
        kind = m.lastgroup
        if kind == "i":
            if text in KEYWORDS:
                kind = "k"
            elif text in TYPES or text[0].isupper():
                kind = "t"
            elif prev == "fn":
                kind = "f"
            else:
                kind = None
            prev = text
        esc = html.escape(text, quote=False)
        out.append(f'<span class="{kind}">{esc}</span>' if kind else esc)
        pos = m.end()
    out.append(html.escape(src[pos:], quote=False))
    return "".join(out)


def render(page):
    used = set()

    def repl(m):
        name = m.group(2)
        used.add(name)
        with open(os.path.join(HERE if "/" in name else SAMPLES, name)) as f:
            code = highlight(f.read().rstrip("\n"))
        if " data-lines" in m.group(1):
            code = "".join(
                f'<span class="line" data-n="{n}">{line}</span>'
                for n, line in enumerate(code.split("\n"), 1)
            )
        return m.group(1) + code + m.group(4)

    return BLOCK.sub(repl, page), used


def main():
    check = "--check" in sys.argv[1:]
    ok = True
    used = set()
    for name in PAGES:
        path = os.path.join(HERE, name)
        with open(path) as f:
            page = f.read()
        new, on_page = render(page)
        used |= on_page
        if new == page:
            continue
        if check:
            print(f"site/highlight.py: {name} differs from its samples; run python3 site/highlight.py")
            ok = False
        else:
            with open(path, "w") as f:
                f.write(new)
    for n in sorted({n for n in os.listdir(SAMPLES) if n.endswith(".aye")} - used):
        print(f"site/highlight.py: samples/{n} is on no page")
        ok = False
    sys.exit(0 if ok or not check else 1)


if __name__ == "__main__":
    main()
