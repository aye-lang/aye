#!/usr/bin/env python3
"""AI-writability eval (O1.11).

Runs fresh headless Claude agents on the fixed tasks in tests/eval/<task>/.
Each agent gets an empty short dir under /tmp/aye-eval/<stamp>/, the task's prompt.md, and a Bash tool
that may run only `aye` commands; it learns Aye from `aye spec`,
`aye check` and `aye explain`. The task's check.sh then builds and tests
the agent's main.aye. It exits 0 when the program passes and 1 when it does
not; 2 means that check.sh had no directory to judge, which is neither: such
a run gets no row in the table.

A seeded task has tests/eval/<task>/start/: the agent's dir starts as a
copy of it, the prompt asks for a change, and the agent may also Grep and
Glob. check.sh judges the changed dir; the change is saved as <task>-<run>.diff.
solution/ and the optional trap/ are overlays on start/.

A task with prompt.any.md (language-neutral) also runs in another
language: --lang go|rust|zig gives the agent that text and a Bash tool
limited to the language's toolchain command; check.sh <dir> <lang> builds
the work dir with tests/eval/build.sh. A solution.<lang>/ dir is that
language's reference (such a task needs one in every language), and a
footer.<lang>.md replaces the language's prompt footer. A task's
aye.toml.in becomes the Aye work dir's aye.toml, {kit} replaced by the
absolute path of kit/ (a dependency on the kit). The toolchain's standard library source (the dir that
`go env GOROOT`, `rustc --print sysroot` or `zig env` names) is added with
--add-dir and is readable, not writable: Read, Grep and Glob may reach it,
Edit and Write may not. The calls that did are counted per run (std reads).
A task's readable.<lang> lists more absolute paths (files or dirs, one per
line, # comments) that the agent in that language may read the same way,
for C headers a language has no other way to see (Zig 0.17 has no
@cImport); its reads count as std reads.

  python3 scripts/eval.py --self-test     every solution.aye passes its
                                          check.sh; every check.sh rejects
                                          an empty program; for a seeded
                                          task, check.sh rejects start/,
                                          passes start/ + solution/ and
                                          rejects start/ + trap/; every
                                          solution.<lang>/ passes check.sh;
                                          every check.sh exits 2 at once on a
                                          directory that does not exist and
                                          leaves nothing in the temp dir
  python3 scripts/eval.py --runs 1        run the agents, write the table to
                                          docs/aye-eval.md, transcripts to
                                          target/eval/<stamp>/

Exit status: 0 when the self-test passes, or when every agent run ended
with a result event and was judged (a task may still fail); 1 otherwise.
"""

import argparse
import concurrent.futures
import datetime
import difflib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TASKS_DIR = os.path.join(ROOT, "tests", "eval")
DOC = os.path.join(ROOT, "docs", "aye-eval.md")
WORK_ROOT = "/tmp/aye-eval"
STD_MODULE = re.compile(r"\bstd\.([a-z]+)")
ERROR_CODE = re.compile(r"error\[(E\d{4})\]")
FINDINGS = "## Findings"
LANGS = ("aye", "go", "rust", "zig")
EMPTY_PROGRAM = "pub fn main() {\n}\n"

AYE_COMMANDS = (
    "`aye spec` prints the language reference, `aye check <file>` reports "
    "compile errors, `aye explain <code>` explains an error code, and "
    "`aye doc --signatures <module>...` prints the public signatures of "
    "standard-library modules, several in one call (for example "
    "`aye doc --signatures std.http std.json`; `--full` adds the long "
    "doc comments). Do not "
    "look for Aye sources, examples or docs anywhere else."
)

SYSTEM_PROMPT = (
    "You are writing a program in Aye, a new compiled programming language "
    "that you have not seen before. Learn Aye only from the `aye` command: "
    + AYE_COMMANDS
)

SEED_SYSTEM_PROMPT = (
    "You are changing a program written in Aye, a new compiled programming "
    "language that you have not seen before. Learn Aye only from the Aye "
    "files in the current directory and the `aye` command: " + AYE_COMMANDS
)

PROMPT_FOOTER = """
Work in the current directory and write the program to `main.aye`. In Bash
you can run only `aye` commands, for example `aye spec`, `aye check
main.aye`, `aye explain E0023`, `aye run main.aye -- <args>` and
`aye run main.aye < input.txt`. Each Bash call must be one `aye` command:
`&&`, `;`, pipes and other commands are refused, so to give a program
input, Write a file and redirect it. Stop when `aye check main.aye` reports
no errors and you believe the program meets every requirement.
"""

SEED_FOOTER = """
Work in the current directory: make the change in its files. In Bash you
can run only `aye` commands, for example `aye spec`, `aye check .`,
`aye explain E0023`, `aye run . -- <args>` and `aye run . < input.txt`.
Each Bash call must be one `aye` command: `&&`, `;`, pipes and other
commands are refused, so to give a program input, Write a file and
redirect it. Stop when `aye check` reports no errors and you believe the
change meets every requirement.
"""


# Per language other than aye: its name, the one command Bash may run, the
# subcommands counted as check calls, and the prompt footer.
OTHER_LANGS = {
    "go": ("Go", "go", ("build", "vet"), """
Work in the current directory and write the program as a Go module named
`items`: `go.mod` and `main.go` (more files if you like). You may use
third-party modules. In Bash you can run only `go` commands, for example
`go mod init items`, `go build`, `go vet .` and `go mod tidy`. Each Bash
call must be one `go` command: `&&`, `;`, pipes and other commands are
refused. The program is built with `go build` in this directory. Stop
when `go build` succeeds and you believe the program meets every
requirement.
"""),
    "rust": ("Rust", "cargo", ("build", "check", "clippy"), """
Work in the current directory and write the program as a Cargo package
named `items` with one binary: `Cargo.toml` and `src/main.rs` (more files
if you like). You may use crates. In Bash you can run only `cargo`
commands, for example `cargo init --name items`, `cargo add <crate>`,
`cargo check` and `cargo build --release`. Each Bash call must be one
`cargo` command: `&&`, `;`, pipes and other commands are refused. The
program is built with `cargo build --release` in this directory. Stop
when it builds and you believe the program meets every requirement.
"""),
    "zig": ("Zig", "zig", ("build-exe", "ast-check", "build", "test"), """
Work in the current directory and write the program to `main.zig`, using
Zig's standard library only. In Bash you can run only `zig` commands, for
example `zig version`, `zig ast-check main.zig` and
`zig build-exe -O ReleaseSafe main.zig`. Each Bash call must be one `zig`
command: `&&`, `;`, pipes and other commands are refused. The program is
built with `zig build-exe -O ReleaseSafe main.zig`. Stop when it builds
and you believe the program meets every requirement.
"""),
}

def std_dir(lang):
    """The toolchain's standard library source dir for a language other
    than aye: GOROOT, the Rust sysroot (with the rust-src component), or
    zig env's std_dir. Exits when it cannot be found."""
    try:
        if lang == "go":
            d = subprocess.run(["go", "env", "GOROOT"], capture_output=True,
                               text=True, check=True).stdout.strip()
            probe = os.path.join(d, "src", "net", "http")
        elif lang == "rust":
            d = subprocess.run(["rustc", "--print", "sysroot"], capture_output=True,
                               text=True, check=True).stdout.strip()
            probe = os.path.join(d, "lib", "rustlib", "src", "rust", "library", "std")
            if not os.path.isdir(probe):
                sys.exit(f"--lang rust: no std source under {d} "
                         "(rustup component add rust-src)")
        else:
            out = subprocess.run(["zig", "env"], capture_output=True,
                                 text=True, check=True).stdout
            m = re.search(r'std_dir"?\s*[:=]\s*"([^"]+)"', out)
            if not m:
                sys.exit("--lang zig: no std_dir in `zig env`")
            d = m.group(1)
            probe = os.path.join(d, "std.zig")
    except (OSError, subprocess.CalledProcessError) as e:
        sys.exit(f"--lang {lang}: cannot find the standard library: {e}")
    if not os.path.exists(probe):
        sys.exit(f"--lang {lang}: no standard library source at {probe}")
    return os.path.realpath(d)


def std_calls(e, dirs):
    """Read, Grep and Glob calls of an assistant event whose path (or Glob
    pattern) is inside one of dirs: their tool_use ids."""
    ids = []
    for c in e.get("message", {}).get("content", []):
        if c.get("type") != "tool_use" or c.get("name") not in ("Read", "Grep", "Glob"):
            continue
        inp = c.get("input", {})
        paths = [inp.get(k) for k in ("file_path", "path", "pattern")]
        if any(isinstance(p, str) and any(p == d or p.startswith(d.rstrip("/") + "/")
                                          for d in dirs) for p in paths):
            ids.append(c.get("id"))
    return ids


# The main source file of each language: saved beside the transcript and
# scanned for std modules (aye only).
MAIN_FILE = {"aye": "main.aye", "go": "main.go", "rust": "src/main.rs",
             "zig": "main.zig"}


def tasks(selected, lang="aye"):
    names = sorted(
        d for d in os.listdir(TASKS_DIR)
        if os.path.isfile(os.path.join(TASKS_DIR, d, "check.sh"))
    )
    if selected:
        unknown = set(selected) - set(names)
        if unknown:
            sys.exit(f"unknown task(s): {', '.join(sorted(unknown))}")
        names = [n for n in names if n in selected]
    if lang != "aye":
        neutral = [n for n in names if os.path.isfile(
            os.path.join(TASKS_DIR, n, "prompt.any.md"))]
        if selected and len(neutral) < len(names):
            sys.exit(f"--lang {lang}: no prompt.any.md in "
                     + ", ".join(n for n in names if n not in neutral))
        names = neutral
    return names


def env_with(aye):
    env = dict(os.environ)
    env["PATH"] = os.path.dirname(aye) + os.pathsep + env.get("PATH", "")
    return env


def run_check(task, workdir, env, lang="aye"):
    """Runs the task's check.sh on workdir; returns (passed, output). A
    language other than aye is passed as check.sh's second argument. passed
    is None when check.sh exits 2: it had no directory to judge, which says
    nothing about the program."""
    check = os.path.join(TASKS_DIR, task, "check.sh")
    try:
        p = subprocess.run(
            ["bash", check, workdir] + ([] if lang == "aye" else [lang]),
            env=env, capture_output=True,
            text=True, timeout=300,
        )
    except subprocess.TimeoutExpired:
        return False, "check.sh timed out\n"
    passed = None if p.returncode == 2 else p.returncode == 0
    return passed, p.stdout + p.stderr


def self_test_no_dir(task, env):
    """On a directory that does not exist, check.sh exits 2 within 5 seconds,
    before it writes a file, and leaves nothing in the temp dir; run_check
    takes that for no verdict. Non-zero alone would not do: a check.sh that
    goes on with an empty path mostly ends with 1, as if the program were
    wrong."""
    with tempfile.TemporaryDirectory(prefix=f"aye-eval-{task}-") as d:
        missing = os.path.join(d, "missing")
        # A check.sh that goes on may start to copy / into the temp dir. Here
        # it can write no file (ulimit), and at the time limit its children
        # are killed too, not only bash.
        p = subprocess.Popen(
            ["bash", "-c", 'ulimit -f 0 && exec bash "$@"', "bash",
             os.path.join(TASKS_DIR, task, "check.sh"), missing],
            env=dict(env, TMPDIR=d), stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True, start_new_session=True,
        )
        try:
            out, _ = p.communicate(timeout=5)
            got = f"exit {p.returncode}"
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            out, _ = p.communicate()
            got = "no exit in 5 s"
        got += "".join(f", left {f}" for f in sorted(os.listdir(d)))
        # It stops in time, so now it can run the usual way.
        if got == "exit 2" and run_check(task, missing, env)[0] is not None:
            got += ", but run_check takes it for a verdict"
    good = got == "exit 2"
    print(f"{'ok' if good else 'FAIL'} {task}: missing directory: {got}")
    if not good:
        print("want exit 2 and nothing left; under ulimit -f 0 it printed:\n"
              + out.rstrip())
    return good


def self_test_seeded(task, env):
    """check.sh rejects start/, passes start/ + solution/ and rejects
    start/ + trap/ when trap/ exists."""
    tdir = os.path.join(TASKS_DIR, task)
    cases = [("start", [], False), ("start + solution", ["solution"], True)]
    if os.path.isdir(os.path.join(tdir, "trap")):
        cases.append(("start + trap", ["trap"], False))
    ok = True
    for label, overlays, want in cases:
        with tempfile.TemporaryDirectory(prefix=f"aye-eval-{task}-") as d:
            for layer in ["start"] + overlays:
                shutil.copytree(os.path.join(tdir, layer), d, dirs_exist_ok=True)
            passed, out = run_check(task, d, env)
        verdict = {True: "passes", False: "fails", None: "not judged"}[passed]
        # A check.sh that prints its build mode ("mode: ...") has it shown.
        mode = next((l.strip() for l in out.splitlines()
                     if l.startswith("mode: ")), "")
        print(f"{'ok' if passed == want else 'FAIL'} {task}: {label} "
              f"{verdict if passed == want else verdict.upper()}"
              f"{f' ({mode})' if mode else ''}")
        if passed is None or want and not passed:
            print(out.rstrip())
        ok = ok and passed == want
    return ok


def self_test_langs(task, env):
    """Every tests/eval/<task>/solution.<lang>/ passes check.sh <dir> <lang>;
    a task with prompt.any.md runs in every language, so it must have all
    of them (a missing one is a FAIL line that names it)."""
    ok = True
    neutral = os.path.isfile(os.path.join(TASKS_DIR, task, "prompt.any.md"))
    for lang in LANGS[1:]:
        src = os.path.join(TASKS_DIR, task, f"solution.{lang}")
        if not os.path.isdir(src):
            if neutral:
                print(f"FAIL {task} in {lang}: no reference "
                      f"({os.path.relpath(src, ROOT)}/ is missing)")
                ok = False
            continue
        with tempfile.TemporaryDirectory(prefix=f"aye-eval-{task}-{lang}-") as d:
            shutil.copytree(src, d, dirs_exist_ok=True)
            good, out = run_check(task, d, env, lang)
        print(f"{'ok' if good else 'FAIL'} {task} in {lang}: solution "
              f"{'passes' if good else 'FAILS'}")
        if os.path.isfile(os.path.join(TASKS_DIR, task, f"readable.{lang}")):
            try:
                paths = task_readable(task, lang)
            except SystemExit as error:
                print(f"FAIL {task} in {lang}: {error}")
                ok = False
            else:
                print(f"ok {task} in {lang}: {len(paths)} "
                      "readable paths exist (symlink targets counted)")
        if not good:
            print(out.rstrip())
        ok = ok and good
    return ok


def write_aye_toml(task, workdir):
    """Writes the task's aye.toml.in, if any, as workdir/aye.toml with
    {kit} replaced by the absolute path of the repository's kit/."""
    tmpl = os.path.join(TASKS_DIR, task, "aye.toml.in")
    if os.path.isfile(tmpl):
        with open(tmpl) as f:
            text = f.read().replace("{kit}", os.path.join(ROOT, "kit")).replace("{root}", ROOT)
        with open(os.path.join(workdir, "aye.toml"), "w") as f:
            f.write(text)


def task_readable(task, lang):
    """The extra paths an agent in lang may read for this task: the
    absolute paths in tests/eval/<task>/readable.<lang>, each with its
    real path after it when it is a symlink. Exits when one is missing
    (the setup did not install it)."""
    path = os.path.join(TASKS_DIR, task, f"readable.{lang}")
    if not os.path.isfile(path):
        return []
    out = []
    with open(path) as f:
        for line in f:
            p = line.split("#", 1)[0].strip()
            if not p:
                continue
            if not os.path.isabs(p) or not os.path.exists(p):
                sys.exit(f"{os.path.relpath(path, ROOT)}: no such absolute path: {p}")
            for q in (p, os.path.realpath(p)):
                if q not in out:
                    out.append(q)
    return out


def task_footer(task, lang, default):
    """The prompt footer for an agent in lang (not aye): the task's
    footer.<lang>.md if it has one, else the language's default from
    OTHER_LANGS."""
    path = os.path.join(TASKS_DIR, task, f"footer.{lang}.md")
    if os.path.isfile(path):
        with open(path) as f:
            return "\n" + f.read()
    return default


def self_test(names, env):
    ok = True
    for task in names:
        ok = self_test_no_dir(task, env) and ok
        ok = self_test_langs(task, env) and ok
        if os.path.isdir(os.path.join(TASKS_DIR, task, "start")):
            ok = self_test_seeded(task, env) and ok
            continue
        with tempfile.TemporaryDirectory(prefix=f"aye-eval-{task}-") as d:
            src = os.path.join(TASKS_DIR, task, "solution.aye")
            if os.path.isdir(src):
                # A reference with dependencies: main.aye and aye.toml.
                shutil.copytree(src, d, dirs_exist_ok=True)
                write_aye_toml(task, d)
            else:
                shutil.copy(src, os.path.join(d, "main.aye"))
            good, out = run_check(task, d, env)
            with open(os.path.join(d, "main.aye"), "w") as f:
                f.write(EMPTY_PROGRAM)
            # Only a failure rejects it, not the lack of a verdict (None).
            empty = run_check(task, d, env)[0] is not False
        status = "ok" if good and not empty else "FAIL"
        # A task that runs in every language names the language here too.
        label = task + (" in aye" if os.path.isfile(
            os.path.join(TASKS_DIR, task, "prompt.any.md")) else "")
        print(f"{status} {label}: solution {'passes' if good else 'FAILS'}, "
              f"empty program {'PASSES' if empty else 'rejected'}")
        if not good:
            print(out.rstrip())
        ok = ok and good and not empty
    print("self-test:", "ok" if ok else "FAILED")
    return 0 if ok else 1


def tool_cmd(tool):
    """Matches `<tool> <subcommand>` at the start of a command or after a
    shell separator; group 1 is the subcommand."""
    return re.compile(r"(?:^|[|;&(]\s*)" + re.escape(tool) + r"\s+([a-z-]+)")


AYE_CMD = tool_cmd("aye")


def parse_stream(path, cmd_re=AYE_CMD, check_subs=("check",), std_dirs=()):
    """Summarizes a stream-json transcript. Bash calls that were refused
    (permission_denials) do not count as `aye` commands (or as the
    toolchain commands that cmd_re matches; check_subs are counted as
    check calls). Error codes come
    from the results of failed Bash calls only, so the spec's own examples
    (`aye spec` succeeds) do not count. std_reads counts the Read, Grep
    and Glob calls inside std_dirs that were not refused."""
    s = {"checks": 0, "cmds": {}, "turns": None, "in_tok": None,
         "out_tok": None, "cost": None, "end": "no result", "denied": 0, "std_reads": 0}
    bash = {}
    failed = {}
    denied = set()
    std_ids = []
    with open(path) as f:
        for line in f:
            try:
                e = json.loads(line)
            except json.JSONDecodeError:
                continue
            if e.get("type") == "assistant":
                std_ids += std_calls(e, std_dirs)
                for c in e.get("message", {}).get("content", []):
                    if c.get("type") == "tool_use" and c.get("name") == "Bash":
                        bash[c.get("id")] = c.get("input", {}).get("command", "")
            elif e.get("type") == "user":
                for c in e.get("message", {}).get("content", []):
                    if c.get("type") == "tool_result" and c.get("is_error"):
                        text = c.get("content", "")
                        if isinstance(text, list):
                            text = " ".join(x.get("text", "") for x in text)
                        failed[c.get("tool_use_id")] = text
            elif e.get("type") == "result":
                denied = {d.get("tool_use_id") for d in e.get("permission_denials") or []}
                u = e.get("usage") or {}
                s["turns"] = e.get("num_turns")
                s["in_tok"] = (u.get("input_tokens", 0)
                               + u.get("cache_creation_input_tokens", 0)
                               + u.get("cache_read_input_tokens", 0))
                s["out_tok"] = u.get("output_tokens")
                s["cost"] = e.get("total_cost_usd")
                s["end"] = e.get("subtype", "?")
                s["denied"] = len(denied)
    s["std_reads"] = sum(1 for i in std_ids if i not in denied)
    codes = {}
    for id, command in bash.items():
        if id in denied:
            continue
        for sub in cmd_re.findall(command):
            s["cmds"][sub] = s["cmds"].get(sub, 0) + 1
            if sub in check_subs:
                s["checks"] += 1
        for code in ERROR_CODE.findall(failed.get(id, "")):
            codes[code] = codes.get(code, 0) + 1
    s["errors"] = " ".join(
        c if n == 1 else f"{c}×{n}"
        for c, n in sorted(codes.items(), key=lambda cn: (-cn[1], cn[0]))
    )
    return s


def std_modules(paths):
    """Distinct `std.<name>` prefixes in the files, sorted, space-joined;
    a missing file counts as empty."""
    mods = set()
    for path in paths:
        try:
            mods |= {f"std.{m}" for m in STD_MODULE.findall(open(path).read())}
        except OSError:
            pass
    return " ".join(sorted(mods))


def tree_files(d):
    return {os.path.relpath(os.path.join(r, f), d)
            for r, _, fs in os.walk(d) for f in fs}


def seed_diff(start, workdir):
    """Unified diff of workdir against start (added and removed files
    included) and the changed paths, relative to both."""
    out, changed = [], []
    for rel in sorted(tree_files(start) | tree_files(workdir)):
        pa, pb = os.path.join(start, rel), os.path.join(workdir, rel)
        a = open(pa, "rb").read() if os.path.exists(pa) else None
        b = open(pb, "rb").read() if os.path.exists(pb) else None
        if a == b:
            continue
        changed.append(rel)
        name_a = "/dev/null" if a is None else f"a/{rel}"
        name_b = "/dev/null" if b is None else f"b/{rel}"
        a, b = a or b"", b or b""
        if b"\0" in a + b:
            out.append(f"Binary files {name_a} and {name_b} differ\n")
            continue
        lines_a, lines_b = (
            [l if l.endswith("\n") else l + "\n"
             for l in x.decode(errors="replace").splitlines(True)]
            for x in (a, b)
        )
        out += difflib.unified_diff(lines_a, lines_b, name_a, name_b)
    return "".join(out), changed


def run_agent(task, run, args, env, outdir, stamp):
    lang = args.lang
    start_dir = os.path.join(TASKS_DIR, task, "start")
    seeded = os.path.isdir(start_dir)
    if lang == "aye":
        prompt = (open(os.path.join(TASKS_DIR, task, "prompt.md")).read()
                  + (SEED_FOOTER if seeded else PROMPT_FOOTER))
        system = SEED_SYSTEM_PROMPT if seeded else SYSTEM_PROMPT
        tool, check_subs = "aye", ("check",)
        std = None
        extra = []
    else:
        name, tool, check_subs, footer = OTHER_LANGS[lang]
        prompt = (open(os.path.join(TASKS_DIR, task, "prompt.any.md")).read()
                  + task_footer(task, lang, footer))
        std = args.std_dir
        extra = task_readable(task, lang)
        system = (f"You are writing a program in {name}. Work only in the "
                  f"current directory; in Bash you can run only `{tool}` "
                  f"commands. The source of {name}'s standard library is in "
                  f"`{std}`: you can read it with Read, Grep and Glob, not "
                  "change it.")
    tag = task if lang == "aye" else f"{task}-{lang}"
    workdir = os.path.join(WORK_ROOT, stamp, f"{tag}-{run}")
    os.makedirs(workdir, mode=0o700)
    if seeded:
        shutil.copytree(start_dir, workdir, dirs_exist_ok=True)
    if lang == "aye":
        write_aye_toml(task, workdir)
    base = os.path.join(outdir, f"{tag}-{run}")
    search = seeded or std is not None
    cmd = [
        args.claude, "-p", prompt,
        "--model", args.model,
        "--output-format", "stream-json", "--verbose",
        "--max-turns", str(args.max_turns),
        "--tools", "Bash,Edit,Glob,Grep,Read,Write" if search else "Bash,Edit,Read,Write",
        "--allowedTools", "Write", "Edit", "Read", f"Bash({tool} *)",
        *(["Grep", "Glob"] if search else []),
        # The task's extra files are readable by a Read rule (which Grep
        # and Glob follow too); its extra dirs are added like the std dir.
        *[f"Read(/{p})" for p in extra if not os.path.isdir(p)],
        *[a for p in extra if os.path.isdir(p) for a in ("--add-dir", p)],
        # The std source is readable only: a deny rule wins over the allows.
        *(["--add-dir", std, "--disallowedTools",
           f"Edit(/{std}/**)", f"Write(/{std}/**)",
           *[r for p in extra for r in (
               (f"Edit(/{p}/**)", f"Write(/{p}/**)") if os.path.isdir(p)
               else (f"Edit(/{p})", f"Write(/{p})"))]] if std else []),
        "--permission-mode", "dontAsk",
        "--safe-mode", "--strict-mcp-config", "--restricted",
        "--no-session-persistence",
        "--append-system-prompt", system,
    ]
    start = time.time()
    with open(base + ".jsonl", "w") as out, open(base + ".err", "w") as err:
        try:
            subprocess.run(cmd, cwd=workdir, env=env, stdout=out, stderr=err,
                           stdin=subprocess.DEVNULL, timeout=args.timeout)
        except subprocess.TimeoutExpired:
            err.write(f"eval.py: killed after {args.timeout} s\n")
    wall = time.time() - start
    s = parse_stream(base + ".jsonl", tool_cmd(tool), check_subs,
                     [std] + extra if std else ())
    main = os.path.join(workdir, MAIN_FILE[lang])
    s["std"] = ""
    if seeded:
        diff, changed = seed_diff(start_dir, workdir)
        with open(base + ".diff", "w") as f:
            f.write(diff)
        s["std"] = std_modules(os.path.join(workdir, c) for c in changed
                               if c.endswith(".aye"))
        passed, check_out = run_check(task, workdir, env)
    elif os.path.exists(main):
        shutil.copy(main, base + os.path.splitext(main)[1])
        if lang == "aye":
            s["std"] = std_modules([main])
        passed, check_out = run_check(task, workdir, env, lang)
    else:
        passed, check_out = False, f"no {MAIN_FILE[lang]}\n"
    with open(base + ".check.txt", "w") as f:
        f.write(check_out)
    if not args.keep:
        shutil.rmtree(workdir, ignore_errors=True)
    s.update(task=task, lang=lang, run=run, passed=passed, wall=wall)
    verdict = {True: "pass", False: "FAIL", None: "NOT JUDGED"}[passed]
    print(f"{tag} run {run}: {verdict}, "
          f"{s['checks']} checks, {s['turns']} turns, {wall:.0f} s, "
          f"end {s['end']}"
          + ("" if std is None else f", {s['std_reads']} std reads"), flush=True)
    return s


def git_rev(path):
    try:
        return subprocess.run(
            ["git", "-C", path, "rev-parse", "--short", "HEAD"],
            capture_output=True, text=True, check=True,
        ).stdout.strip()
    except (subprocess.CalledProcessError, OSError):
        return "unknown"


def fmt_int(v):
    return "–" if v is None else f"{v:,}"


def table_rows(text, width=None):
    """The result rows of the table in `text`: ((task, lang), line) in
    order. A row from before the Lang column gets `aye`; with `width` (the
    header's count of `|`), a row from before the Error codes column gets
    an empty cell."""
    rows = []
    for line in text.split("\n"):
        if line.startswith("| ") and not line.startswith("| Task |"):
            cells = line.split("|")
            if cells[2].strip().isdigit():
                cells.insert(2, " aye ")
            if width is not None and len(cells) <= width:
                cells.insert(-2, "  ")
            rows.append(((cells[1].strip(), cells[2].strip()), "|".join(cells)))
    return rows


def merge_doc(new, old):
    """`new` (a full doc of the tasks that ran), with the rows of the
    (task, language) pairs it lacks kept from `old`, in `old`'s order; rows
    of pairs that ran are replaced where they stood, new pairs go last."""
    if old is None:
        return new
    width = next(l for l in new.split("\n") if l.startswith("| Task |")).count("|")
    fresh = {}
    for key, line in table_rows(new):
        fresh.setdefault(key, []).append(line)
    merged, done = [], set()
    for key, line in table_rows(old, width):
        if key in fresh:
            if key not in done:
                merged += fresh[key]
                done.add(key)
        else:
            merged.append(line)
    for key, ls in fresh.items():
        if key not in done:
            merged += ls
    out, placed = [], False
    for line in new.split("\n"):
        if line.startswith("| ") and not line.startswith("| Task |"):
            if not placed:
                out += merged
                placed = True
        else:
            out.append(line)
    text = "\n".join(out)
    n = len(merged)
    p = sum(1 for m in merged if m.split("|")[4].strip() == "yes")
    return re.sub(r"Passed \d+ of \d+ runs\.", f"Passed {p} of {n} runs.", text)


def write_doc(results, args, outdir):
    aye_real = os.path.realpath(args.aye)
    built = datetime.datetime.fromtimestamp(os.path.getmtime(aye_real))
    rel_out = os.path.relpath(outdir, ROOT)
    lines = [
        "# Aye AI-writability eval",
        "",
        f"- Date: {datetime.date.today().isoformat()}; model: `{args.model}` "
        f"(`claude -p`, at most {args.max_turns} turns); runs per task: {args.runs}.",
        f"- aye: `{aye_real}`, from commit `{git_rev(os.path.dirname(aye_real))}` "
        f"of its checkout, built {built:%Y-%m-%d %H:%M}.",
        "- Each run: a fresh agent in an empty short dir under `/tmp/aye-eval/`, tools Write, Edit, Read "
        "and `Bash(aye *)`; it learns Aye from `aye spec`, `aye check`, "
        "`aye explain`. The task's `tests/eval/<task>/check.sh` judges its "
        "`main.aye`. A task with `start/` asks for a change instead: the dir "
        "starts as a copy of `start/`, Grep and Glob are allowed too, "
        "`check.sh` judges the changed dir, the change is in `<task>-<run>.diff`.",
        "- Lang other than `aye` (`--lang go|rust|zig`, tasks with "
        "`prompt.any.md`): the agent gets the language-neutral prompt and "
        "`Bash(go *)`, `Bash(cargo *)` or `Bash(zig *)` instead of `aye`; "
        "`check.sh <dir> <lang>` builds it with `tests/eval/build.sh`; the "
        "check calls column counts `go build`/`vet`, `cargo build`/`check`/"
        "`clippy`, or `zig build-exe`/`ast-check`/`build`/`test`. Its "
        "toolchain's standard library source (`go env GOROOT`, `rustc "
        "--print sysroot` with rust-src, `zig env`'s `std_dir`) is added "
        "with `--add-dir`, readable by Read, Grep and Glob and denied to "
        "Edit and Write; `results.json` has each run's `std_reads`.",
        "- Error codes: the compiler error codes in the results of the agent's "
        "failed `aye` calls, with counts.",
        "- Rerun: `python3 scripts/eval.py --runs 1` (`--tasks a,b`, "
        "`--aye <binary>`); `--self-test` checks the tasks. Transcripts: "
        f"`{rel_out}/` (not in git).",
        "",
        "| Task | Lang | Run | Pass | Check calls | Turns | Input tokens | "
        "Output tokens | Cost (USD) | Wall (s) | Refused calls | std modules | Error codes | End |",
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|",
    ]
    for r in results:
        cost = "–" if r["cost"] is None else f"{r['cost']:.2f}"
        lines.append(
            f"| {r['task']} | {r.get('lang', 'aye')} | {r['run']} | {'yes' if r['passed'] else 'no'} | "
            f"{r['checks']} | {fmt_int(r['turns'])} | {fmt_int(r['in_tok'])} | "
            f"{fmt_int(r['out_tok'])} | {cost} | {r['wall']:.0f} | {r['denied']} | {r['std'] or '–'} | {r['errors']} | {r['end']} |"
        )
    passed = sum(1 for r in results if r["passed"])
    lines += ["", f"Passed {passed} of {len(results)} runs.", ""]
    old_doc = None
    findings = f"{FINDINGS}\n\n(Not written yet: read the transcripts.)\n"
    if os.path.exists(DOC):
        old = old_doc = open(DOC).read()
        i = old.find(FINDINGS)
        if i >= 0:
            findings = old[i:]
    with open(DOC, "w") as f:
        f.write(merge_doc("\n".join(lines) + "\n" + findings, old_doc))


def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--runs", type=int, default=1, help="runs per task")
    ap.add_argument("--tasks", default="", help="comma-separated task names")
    ap.add_argument("--aye", default=os.path.join(ROOT, "target", "release", "aye"))
    ap.add_argument("--claude", default=shutil.which("claude")
                    or os.path.expanduser("~/.local/bin/claude"))
    ap.add_argument("--model", default="sonnet")
    ap.add_argument("--max-turns", type=int, default=30)
    ap.add_argument("--timeout", type=int, default=1200, help="seconds per run")
    ap.add_argument("--keep", action="store_true",
                    help="keep the agents' working directories")
    ap.add_argument("--jobs", type=int, default=5, help="runs at once")
    ap.add_argument("--lang", default="aye", choices=LANGS,
                    help="language the agents write (not aye: only tasks "
                         "with prompt.any.md)")
    args = ap.parse_args()

    args.aye = os.path.abspath(args.aye)
    if not os.access(args.aye, os.X_OK):
        sys.exit(f"no aye binary at {args.aye} (build it, or pass --aye)")
    env = env_with(args.aye)
    if args.self_test:
        return self_test(tasks([t for t in args.tasks.split(",") if t]), env)
    names = tasks([t for t in args.tasks.split(",") if t], args.lang)
    args.std_dir = None if args.lang == "aye" else std_dir(args.lang)
    if not names:
        sys.exit(f"no task to run in {args.lang}")

    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    outdir = os.path.join(ROOT, "target", "eval", stamp)
    os.makedirs(outdir)
    jobs = [(t, r) for t in names for r in range(1, args.runs + 1)]
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs) as ex:
        futures = [ex.submit(run_agent, t, r, args, env, outdir, stamp) for t, r in jobs]
        results = [f.result() for f in futures]
    with open(os.path.join(outdir, "results.json"), "w") as f:
        json.dump(results, f, indent=1)
    judged = [r for r in results if r["passed"] is not None]
    if judged:
        write_doc(judged, args, outdir)
    if not args.keep:
        shutil.rmtree(os.path.join(WORK_ROOT, stamp), ignore_errors=True)
    print(f"wrote {os.path.relpath(DOC, ROOT) if judged else 'no table'}; "
          f"transcripts in {outdir}")
    return 0 if judged == results and all(
        r["end"] != "no result" for r in results) else 1


if __name__ == "__main__":
    sys.exit(main())
