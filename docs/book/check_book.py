#!/usr/bin/env python3
"""Check every example of the Drics Book against a `drics` binary.

Usage:
    DRICS=/path/to/drics python3 -I docs/book/check_book.py [CHAPTER.md ...] [--keep DIR] [-v]

With no chapters, every `*.md` file of docs/book/ is checked. Each chapter gets a fresh scratch
directory (under DIR with --keep, else a temporary one), and its blocks are written there in order,
so a later block can import an earlier one and a console block can run it.

What is checked
---------------
- Every ```drics block is written to a file (`blockN.drc`, or the name given by `as=`) and checked
  with `drics check --json`. The diagnostics must be exactly the ones its marker comments name:
  `// error: E003` or `// warning: W006` at the end of a line expects that code on that line.
  A block with no markers must check clean, with no warning, and be formatted (`drics fmt --check`).
- A block with `test "` in it is run with `drics test`, which must pass, unless the block expects a
  run-time error (below).
- A block with `// output: TEXT` lines is run with `drics run`; its standard output must be exactly
  those lines, in order.
- `// runtime error: R005` at the end of a line expects the run (`drics run`, or `drics test` when the
  block has no `main`) to stop with that code on that line.
- A ```console block is a transcript: each `$ drics ...` line (optionally after `NAME=value` words)
  is run in the chapter's directory, and what it prints (stdout and stderr together) must be the
  lines that follow, up to the next `$` line. A line `...` matches any number of lines.
- Any other block with `as=NAME` (a ```text, ```toml or ```json block) is written to NAME, as data.

Directives
----------
An HTML comment on the line before a block's fence (blank lines between are allowed) sets options:

    <!-- book: as=shop/cart.drc run="--allow Io" test="--props" exit=1 nofmt -->

    as=NAME     the file name, relative to the chapter's directory
    run=ARGS    also run it (`drics run NAME ARGS`), even without `// output:` lines
    test=ARGS   arguments for `drics test`
    exit=N      the exit status the run must have (default 0, or 1 with a run-time error)
    nofmt       do not ask for the canonical layout (for a block that shows a bad layout)
    nocheck     write the file but do not check it alone (a module checked through its importer)
    matches=NAME  do not write the block: it must equal the file NAME that an earlier command wrote
                (the `"drics":"0.9.x"` version of a trace is ignored)

The script prints one line per check and the totals, and exits with 1 if any check failed.
"""
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
TIMEOUT = 60

FENCE = re.compile(r"^```(\w*)\s*$")
DIRECTIVE = re.compile(r"^<!--\s*book:(.*?)-->\s*$")
MARKER = re.compile(r"//\s*(error|warning|runtime error):\s*([A-Z]\d{3})\b")
OUTPUT = re.compile(r"// output: ?(.*)$")


class Stats:
    def __init__(self):
        self.blocks = 0
        self.passed = 0
        self.failed = 0
        self.expected_errors = 0
        self.expected_matched = 0
        self.consoles = 0
        self.consoles_passed = 0
        self.files = 0
        self.failures = []


def parse_directive(text):
    opts = {}
    for word in shlex.split(text):
        if "=" in word:
            k, v = word.split("=", 1)
            opts[k] = v
        else:
            opts[word] = True
    return opts


def blocks_of(path):
    """Yield (lang, code, opts, line) for every fenced block of a Markdown file."""
    lines = open(path, encoding="utf-8").read().split("\n")
    i = 0
    last_directive = None
    while i < len(lines):
        line = lines[i]
        m = DIRECTIVE.match(line.strip())
        if m:
            last_directive = parse_directive(m.group(1))
            i += 1
            continue
        f = FENCE.match(line)
        if f:
            lang = f.group(1)
            start = i + 1
            j = start
            while j < len(lines) and not lines[j].startswith("```"):
                j += 1
            code = "\n".join(lines[start:j]) + "\n"
            yield lang, code, last_directive or {}, start
            last_directive = None
            i = j + 1
            continue
        if line.strip():
            last_directive = None
        i += 1


def run(drics, args, cwd, env_extra=None, merge=False):
    env = dict(os.environ)
    env.pop("DRICS_ENGINE", None)
    if env_extra:
        env.update(env_extra)
    try:
        p = subprocess.run(
            [drics] + args,
            cwd=cwd,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT if merge else subprocess.PIPE,
            text=True,
            env=env,
            timeout=TIMEOUT,
            stdin=subprocess.DEVNULL,
        )
    except subprocess.TimeoutExpired:
        return 124, "", "timed out"
    if merge:
        return p.returncode, p.stdout, ""
    return p.returncode, p.stdout, p.stderr


def diagnostics(text):
    """The diagnostics of every `{"diagnostics": ...}` line of a JSON output."""
    out = []
    for line in text.splitlines():
        line = line.strip()
        if line.startswith('{"diagnostics"'):
            try:
                out.extend(json.loads(line)["diagnostics"])
            except ValueError:
                pass
    return out


def markers(code):
    found = {"error": set(), "warning": set(), "runtime error": set()}
    for n, line in enumerate(code.split("\n"), 1):
        for kind, c in MARKER.findall(line):
            found[kind].add((c, n))
    return found


def check_block(drics, cwd, name, code, opts, stats, where, verbose):
    ok = True
    notes = []
    mk = markers(code)
    static = mk["error"] | mk["warning"]
    expected_runtime = mk["runtime error"]
    n_expected = len(static) + len(expected_runtime)
    stats.expected_errors += n_expected
    matched = 0

    if not opts.get("nocheck"):
        rc, out, err = run(drics, ["check", name, "--json"], cwd)
        got = {(d["code"], d["line"]) for d in diagnostics(out + err) if os.path.basename(d.get("file", "")) == os.path.basename(name)}
        others = [d for d in diagnostics(out + err) if os.path.basename(d.get("file", "")) != os.path.basename(name)]
        if got != static or others:
            ok = False
            notes.append(f"check: expected {sorted(static)}, got {sorted(got)}" + (f", and in other files {[(d['file'], d['code'], d['line']) for d in others]}" if others else ""))
            notes.append((out + err).strip()[:2000])
        else:
            matched += len(static)
        has_error = any(c.startswith(("E", "P", "L")) for c, _ in static)
        if not static and not opts.get("nofmt"):
            rc, out, err = run(drics, ["fmt", "--check", name], cwd)
            if rc != 0:
                ok = False
                _, diff, _ = run(drics, ["fmt", "--diff", name], cwd)
                notes.append("fmt: not in the canonical layout\n" + diff.strip()[:2000])
    else:
        has_error = False

    outputs = [m.group(1) for m in (OUTPUT.search(l) for l in code.split("\n")) if m]
    has_main = re.search(r"^fn main\(", code, re.M) is not None
    want_run = (outputs or "run" in opts or (expected_runtime and has_main)) and not has_error
    if want_run:
        extra = shlex.split(opts["run"]) if isinstance(opts.get("run"), str) else []
        rc, out, err = run(drics, ["run", name] + extra, cwd)
        want_exit = int(opts.get("exit", 1 if expected_runtime else 0))
        if rc != want_exit:
            ok = False
            notes.append(f"run: exit {rc}, expected {want_exit}\n{(out + err).strip()[:2000]}")
        if outputs and out.rstrip("\n").split("\n") != outputs:
            ok = False
            notes.append("run: stdout differs\n--- expected\n" + "\n".join(outputs) + "\n--- got\n" + out)
        if expected_runtime:
            rc2, out2, err2 = run(drics, ["run", name, "--json"] + extra, cwd)
            got = {(d["code"], d["line"]) for d in diagnostics(out2 + err2)}
            if expected_runtime <= got:
                matched += len(expected_runtime)
            else:
                ok = False
                notes.append(f"run: expected {sorted(expected_runtime)}, got {sorted(got)}\n{(out + err).strip()[:2000]}")

    if 'test "' in code and not has_error:
        extra = shlex.split(opts["test"]) if isinstance(opts.get("test"), str) else []
        rc, out, err = run(drics, ["test", name, "--json"] + extra, cwd)
        if expected_runtime and not has_main:
            got = {(d["code"], d["line"]) for d in diagnostics(out + err)}
            if expected_runtime <= got:
                matched += len(expected_runtime)
            else:
                ok = False
                notes.append(f"test: expected {sorted(expected_runtime)}, got {sorted(got)}\n{(out + err).strip()[:2000]}")
        elif rc != int(opts.get("exit", 0)):
            ok = False
            notes.append(f"test: exit {rc}\n{(out + err).strip()[:2000]}")

    stats.expected_matched += matched
    report(stats, ok, f"{where} {name}", notes, verbose)


def check_console(drics, cwd, code, stats, where, verbose):
    stats.consoles += 1
    lines = code.rstrip("\n").split("\n")
    steps = []
    for line in lines:
        if line.startswith("$ "):
            steps.append((line[2:], []))
        elif steps:
            steps[-1][1].append(line)
    ok = bool(steps)
    notes = [] if steps else ["console block without a `$` line"]
    for cmd, want in steps:
        words = shlex.split(cmd)
        env = {}
        while words and re.match(r"^[A-Z_][A-Z0-9_]*=", words[0]):
            k, v = words.pop(0).split("=", 1)
            env[k] = v
        if not words or words[0] != "drics":
            ok = False
            notes.append(f"not a drics command: {cmd}")
            continue
        _, out, _ = run(drics, words[1:], cwd, env, merge=True)
        got = out.rstrip("\n").split("\n") if out.strip() else []
        while want and not want[-1].strip():
            want = want[:-1]
        if not lines_match(want, [g.rstrip() for g in got]):
            ok = False
            notes.append(f"$ {cmd}\n--- expected\n" + "\n".join(want) + "\n--- got\n" + "\n".join(got))
    if ok:
        stats.consoles_passed += 1
    report(stats, ok, f"{where} console", notes, verbose)


def check_matches(cwd, name, code, stats, where, verbose):
    """A block shown as the contents of a file that an earlier command wrote, such as a trace."""
    norm = lambda t: re.sub(r'"drics":"[^"]*"', '"drics":"VERSION"', t).strip()
    try:
        got = open(os.path.join(cwd, name), encoding="utf-8").read()
    except OSError as e:
        got = f"(cannot read: {e})"
    stats.files += 1
    ok = norm(got) == norm(code)
    report(stats, ok, f"{where} {name}", [] if ok else ["--- expected\n" + code + "--- got\n" + got], verbose)


def lines_match(want, got):
    if not want:
        return not got
    if want[0] == "...":
        return any(lines_match(want[1:], got[k:]) for k in range(len(got) + 1))
    return bool(got) and want[0].rstrip() == got[0] and lines_match(want[1:], got[1:])


def report(stats, ok, what, notes, verbose):
    stats.blocks += 1
    if ok:
        stats.passed += 1
        if verbose:
            print(f"ok   {what}")
    else:
        stats.failed += 1
        stats.failures.append(what)
        print(f"FAIL {what}")
        for n in notes:
            print("    " + n.replace("\n", "\n    "))


def check_chapter(drics, path, root, stats, verbose):
    chapter = os.path.splitext(os.path.basename(path))[0]
    cwd = os.path.join(root, chapter)
    os.makedirs(cwd, exist_ok=True)
    n = 0
    for lang, code, opts, line in blocks_of(path):
        where = f"{os.path.basename(path)}:{line}"
        name = opts.get("as")
        if lang == "drics":
            n += 1
            name = name or f"block{n}.drc"
        if name and not opts.get("matches"):
            full = os.path.join(cwd, name)
            os.makedirs(os.path.dirname(full), exist_ok=True)
            with open(full, "w", encoding="utf-8") as f:
                f.write(code)
        if isinstance(opts.get("matches"), str):
            check_matches(cwd, opts["matches"], code, stats, where, verbose)
        elif lang == "drics":
            check_block(drics, cwd, name, code, opts, stats, where, verbose)
        elif lang == "console":
            check_console(drics, cwd, code, stats, where, verbose)


def main(argv):
    drics = os.environ.get("DRICS")
    if not (drics and os.path.isfile(drics)):
        print("set DRICS to the drics binary")
        return 2
    drics = os.path.abspath(drics)
    args = argv[1:]
    verbose = "-v" in args
    args = [a for a in args if a != "-v"]
    keep = None
    if "--keep" in args:
        k = args.index("--keep")
        keep = os.path.abspath(args[k + 1])
        del args[k:k + 2]
    chapters = args or sorted(
        os.path.join(HERE, f) for f in os.listdir(HERE) if f.endswith(".md") and f != "ERRATA-FOUND.md"
    )
    stats = Stats()
    if keep:
        os.makedirs(keep, exist_ok=True)
        for c in chapters:
            check_chapter(drics, c, keep, stats, verbose)
    else:
        with tempfile.TemporaryDirectory() as tmp:
            for c in chapters:
                check_chapter(drics, c, tmp, stats, verbose)
    v = run(drics, ["--help"], HERE)[1].split("\n")[0]
    print(f"{v}: {stats.blocks} checks ({stats.blocks - stats.consoles - stats.files} drics blocks, "
          f"{stats.consoles} console transcripts, {stats.files} output files), "
          f"{stats.passed} passed, {stats.failed} failed; expected diagnostics matched: "
          f"{stats.expected_matched} of {stats.expected_errors}")
    return 1 if stats.failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
