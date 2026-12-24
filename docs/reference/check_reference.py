#!/usr/bin/env python3
"""Check that every normative paragraph of the Drics Reference is tested, and run its examples.

Usage:
    DRICS=/path/to/drics python3 -I docs/reference/check_reference.py [FILE.md ...]
        [--keep DIR] [--list] [-v]

With no files, every chapter of docs/reference/ is checked; docs/migration/*.md can be named too
(their examples are run, and they have no paragraphs). DRICS defaults to target/release/drics.

What it does
------------
1. Lists every normative paragraph: a line that is only `[chapter.topic...]`, outside a code block,
   in docs/reference/*.md (index.md section "How paragraphs are numbered and cited"). A paragraph
   whose text starts with `*Retired` keeps its ID but is not counted.
2. Finds what tests each paragraph:
   - a citation `[label]` anywhere in tests/*.rs (a comment such as `// [mod.root]`), or a test
     function whose name contains the label with `.` and `-` written `_`;
   - a row of the coverage table of conformance.md whose "Covered by" cell names a test function
     that exists in tests/*.rs (a row that names only missing functions is reported as stale);
   - a test function named in backquotes in the paragraph's own text ("Tested by `name`."), if
     that function exists in tests/*.rs, or is a `#[test]` unit test in src/;
   - a passing ```drics example of the Reference that belongs to the paragraph: the example comes
     after the paragraph's label and before the next label or heading, or names the paragraph in a
     `// [label]` comment, or in a directive `<!-- ref: covers=label,label -->`.
3. Runs every ```drics and ```console example with the conventions and the code of
   docs/book/check_book.py: `// error: E003`, `// warning: W006`, `// runtime error: R005` and
   `// output: TEXT` markers, and the directives `as=`, `run=`, `test=`, `exit=`, `nofmt`,
   `nocheck` and `matches=` (written `<!-- ref: ... -->` or `<!-- book: ... -->`; only the last
   comment before a block counts, so `covers=` shares it with the others). Blocks of one
   file share a scratch directory, in order, as a Book chapter's do.
4. Reports the paragraphs that nothing tests, and exits with 1 if there is one, or if an example
   fails.

`--list` prints every paragraph with what covers it.
"""
import importlib.util
import os
import re
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
TESTS = os.path.join(ROOT, "tests")

spec = importlib.util.spec_from_file_location("check_book", os.path.join(ROOT, "docs", "book", "check_book.py"))
book = importlib.util.module_from_spec(spec)
spec.loader.exec_module(book)
# The Reference writes its directives `<!-- ref: ... -->`; the Book's spelling works too.
book.DIRECTIVE = re.compile(r"^<!--\s*(?:book|ref):(.*?)-->\s*$")

LABEL = re.compile(r"^\[([a-z][a-z0-9_]*(?:\.[a-z0-9_\-]+)+)\]\s*$")
CITE = re.compile(r"\[([a-z][a-z0-9_]*(?:\.[a-z0-9_\-]+)+)\]")
TEST_FN = re.compile(r"#\[test\][^\n]*\n(?:\s*#\[[^\n]*\n)*\s*(?:pub\s+)?(?:async\s+)?fn\s+([A-Za-z0-9_]+)")
BACKQUOTED = re.compile(r"`([a-z][a-z0-9_]{5,})`")


def paragraphs(path):
    """Yield (label, line, text) for the normative paragraphs of a chapter, outside code blocks."""
    lines = open(path, encoding="utf-8").read().split("\n")
    in_fence = False
    cur = None
    for n, line in enumerate(lines, 1):
        if line.startswith("```"):
            in_fence = not in_fence
            if cur:
                cur[2].append(line)
            continue
        if not in_fence:
            m = LABEL.match(line)
            if m:
                if cur:
                    yield cur[0], cur[1], "\n".join(cur[2])
                cur = [m.group(1), n, []]
                continue
            if line.startswith("#") and cur:
                yield cur[0], cur[1], "\n".join(cur[2])
                cur = None
                continue
        if cur:
            cur[2].append(line)
    if cur:
        yield cur[0], cur[1], "\n".join(cur[2])


def owner_of_lines(path):
    """For each line of a chapter, the label of the paragraph it belongs to (or None)."""
    lines = open(path, encoding="utf-8").read().split("\n")
    owner = [None] * (len(lines) + 2)
    in_fence = False
    cur = None
    for n, line in enumerate(lines, 1):
        if line.startswith("```"):
            in_fence = not in_fence
        elif not in_fence:
            m = LABEL.match(line)
            if m:
                cur = m.group(1)
            elif line.startswith("#"):
                cur = None
        owner[n] = cur
    return owner


def test_index():
    """Every test function of tests/*.rs, and every label cited there, with where."""
    fns = {}
    cites = {}
    for name in sorted(os.listdir(TESTS)):
        if not name.endswith(".rs"):
            continue
        text = open(os.path.join(TESTS, name), encoding="utf-8").read()
        for m in TEST_FN.finditer(text):
            fns.setdefault(m.group(1), name)
        for n, line in enumerate(text.split("\n"), 1):
            if "//" not in line and "fn " not in line:
                continue
            for m in CITE.finditer(line):
                cites.setdefault(m.group(1), []).append(f"{name}:{n}")
    # Unit tests inside src/ (such as src/stdserve/tests.rs) count when a paragraph names them.
    unit = {}
    for dirpath, _, names in os.walk(os.path.join(ROOT, "src")):
        for name in sorted(names):
            if name.endswith(".rs"):
                path = os.path.join(dirpath, name)
                text = open(path, encoding="utf-8").read()
                for m in TEST_FN.finditer(text):
                    unit.setdefault(m.group(1), os.path.relpath(path, ROOT))
    return fns, cites, unit


def conformance_rows():
    rows = {}
    path = os.path.join(HERE, "conformance.md")
    for line in open(path, encoding="utf-8"):
        m = re.match(r"^\|\s*`\[([^\]]+)\]`\s*\|[^|]*\|(.*)\|\s*$", line)
        if m:
            rows[m.group(1)] = m.group(2)
    return rows


def main(argv):
    args = argv[1:]
    verbose = "-v" in args
    listing = "--list" in args
    args = [a for a in args if a not in ("-v", "--list")]
    keep = None
    if "--keep" in args:
        k = args.index("--keep")
        keep = os.path.abspath(args[k + 1])
        del args[k:k + 2]
    drics = os.environ.get("DRICS") or os.path.join(ROOT, "target", "release", "drics")
    if not os.path.isfile(drics):
        print("set DRICS to the drics binary")
        return 2
    drics = os.path.abspath(drics)
    files = [os.path.abspath(a) for a in args] or sorted(
        os.path.join(HERE, f) for f in os.listdir(HERE) if f.endswith(".md")
    )

    fns, cites, unit = test_index()
    rows = conformance_rows()

    # 1. The paragraphs.
    paras = {}
    order = []
    retired = []
    for f in files:
        if os.path.dirname(f) != HERE:
            continue
        for label, line, text in paragraphs(f):
            where = f"{os.path.basename(f)}:{line}"
            if label in paras:
                print(f"DUPLICATE [{label}] at {where} and {paras[label]['where']}")
            if text.lstrip().startswith("*Retired"):
                retired.append(label)
                continue
            paras[label] = {"where": where, "text": text, "by": []}
            order.append(label)

    # 2. The tests that cite them.
    stale = []
    for label in order:
        p = paras[label]
        for c in cites.get(label, []):
            p["by"].append(f"cited in {c}")
        under = label.replace(".", "_").replace("-", "_")
        for fn, file in fns.items():
            if under in fn:
                p["by"].append(f"test {file}::{fn}")
        if label in rows:
            named = [w for w in re.findall(r"[a-z][a-z0-9_]+", rows[label]) if "_" in w]
            found = [w for w in named if w in fns]
            for w in found:
                p["by"].append(f"conformance.md: {fns[w]}::{w}")
            if named and not found and "UNTESTED" not in rows[label] and "retired" not in rows[label]:
                stale.append(label)
        for w in BACKQUOTED.findall(p["text"]):
            if w in fns:
                p["by"].append(f"named in the paragraph: {fns[w]}::{w}")
            elif w in unit:
                p["by"].append(f"named in the paragraph: {unit[w]}::{w}")

    # 3. The examples.
    stats = book.Stats()

    def run_file(path, root):
        chapter = os.path.splitext(os.path.basename(path))[0]
        if os.path.dirname(path) != HERE:
            chapter = os.path.basename(os.path.dirname(path)) + "-" + chapter
        cwd = os.path.join(root, chapter)
        os.makedirs(cwd, exist_ok=True)
        owner = owner_of_lines(path) if os.path.dirname(path) == HERE else None
        n = 0
        for lang, code, opts, line in book.blocks_of(path):
            where = f"{os.path.basename(path)}:{line}"
            name = opts.get("as")
            if lang == "drics":
                n += 1
                name = name or f"block{n}.drc"
            if name and not opts.get("matches"):
                full = os.path.join(cwd, name)
                os.makedirs(os.path.dirname(full), exist_ok=True)
                with open(full, "w", encoding="utf-8") as fh:
                    fh.write(code)
            before = stats.failed
            if isinstance(opts.get("matches"), str):
                book.check_matches(cwd, opts["matches"], code, stats, where, verbose)
            elif lang == "drics":
                book.check_block(book_drics, cwd, name, code, opts, stats, where, verbose)
            elif lang == "console":
                book.check_console(book_drics, cwd, code, stats, where, verbose)
            else:
                continue
            if owner is None or stats.failed != before:
                continue
            covered = set()
            if owner[line]:
                covered.add(owner[line])
            covered |= {m.group(1) for m in CITE.finditer(code) if m.group(1) in paras}
            if isinstance(opts.get("covers"), str):
                covered |= {c.strip() for c in opts["covers"].split(",") if c.strip()}
            for c in covered:
                if c in paras:
                    paras[c]["by"].append(f"example {where}")
                else:
                    print(f"UNKNOWN label [{c}] in covers= at {where}")

    book_drics = drics
    if keep:
        os.makedirs(keep, exist_ok=True)
        for f in files:
            run_file(f, keep)
    else:
        with tempfile.TemporaryDirectory() as tmp:
            for f in files:
                run_file(f, tmp)

    # 4. The report.
    untested = [l for l in order if not paras[l]["by"]]
    if listing:
        for l in order:
            by = paras[l]["by"]
            print(f"[{l}] {paras[l]['where']}: " + ("; ".join(by[:3]) + (f" (+{len(by) - 3})" if len(by) > 3 else "") if by else "UNTESTED"))
    for l in untested:
        print(f"UNTESTED [{l}] {paras[l]['where']}")
    for l in stale:
        print(f"STALE conformance row [{l}]: names no test function of tests/*.rs")
    v = book.run(drics, ["--help"], HERE)[1].split("\n")[0]
    print(f"{v}: {len(order)} paragraphs (+{len(retired)} retired, not counted), {len(order) - len(untested)} covered, {len(untested)} untested; "
          f"{stats.blocks} examples ({stats.consoles} console), {stats.passed} passed, {stats.failed} failed; "
          f"expected diagnostics matched: {stats.expected_matched} of {stats.expected_errors}")
    return 1 if (untested or stats.failed) else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
