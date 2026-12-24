#!/usr/bin/env python3
"""Run 10 token density: the references (bench/multi/density.py's corpus) and the models' own answers.

    python3 -I bench/multi2/density2.py [--jobs 8] [--model haiku]

Method: bench/multi/density.py's. Each text is sent to `claude -p --model haiku` after the fixed line
"Source file:", with a fixed system prompt and no tools; the prompt tokens (input + cache write + cache
read) of 3 samples are read, the median is taken, and the median of 5 measurements of the fixed line
alone is subtracted.

Part 1, references: the 55 reference solutions per language, full-line comments removed (density.py's
"no_comments" variant, its main figure). Drics bench/reference/*.drc (unchanged since Run 8),
Python bench/xlang/reference, Rust and TypeScript bench/multi/reference/{rs,ts}.

Part 2, the models' answers in Run 10: for each model, the final answers (feedback/ folder) of the
tasks that the model passed in all four languages, as "code only", as bench/cost Part B did: comments,
docstrings and the model's own tests removed.
  Drics   bench/cost/segments.py's drics_no_comments + drics_no_tests (`test "..." { }` blocks)
  Python  bench/cost/segments.py's py_no_comments + py_no_tests (`if __name__ == "__main__":`, `def test_`)
  Rust    // and /* */ comments; `#[cfg(test)]` items and `#[test]` functions
  TS      // and /* */ comments; the `if (import.meta.main) { ... }` block
Each answer is measured on its own; a corpus figure is the sum over its files.
Writes target/multi2/density/density2.json and the stripped texts under target/multi2/density/code/.
The CLI's cost of every counting call is summed and recorded. The 3 raw samples of every text are cached in
target/multi2/density/cache-MODEL.json (by sha256), so an interrupted run resumes; the baseline is always remeasured.
"""
import concurrent.futures
import hashlib
import threading
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile

MULTI2 = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(MULTI2)
REPO = os.path.dirname(BENCH)
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(BENCH, "cost"))
import segments as S  # noqa: E402  (bench/cost/segments.py: the Drics and Python splitters)

PREFIX = "Source file:\n"
OUT = os.path.join(REPO, "target", "multi2", "density")
RES = os.path.join(REPO, "target", "multi2", "results")
LANGS = {  # lang: (reference dir, extension, comment marker for density.py's strip)
    "drics": (os.path.join(BENCH, "reference"), ".drc", "//"),
    "python": (os.path.join(BENCH, "xlang", "reference"), ".py", "#"),
    "rust": (os.path.join(BENCH, "multi", "reference", "rs"), ".rs", "//"),
    "ts": (os.path.join(BENCH, "multi", "reference", "ts"), ".ts", "//"),
}
COST = []


def prompt_tokens(text, model):
    """bench/guide/count_tokens.py's prompt_tokens, also keeping the call's cost."""
    cmd = ["claude", "-p", "--model", model, "--tools", "", "--strict-mcp-config",
           "--no-session-persistence", "--output-format", "json", "--system-prompt", "Reply with OK."]
    for _ in range(5):
        with tempfile.TemporaryDirectory() as empty:
            p = subprocess.run(cmd, input=text, capture_output=True, text=True, cwd=empty, timeout=300)
        try:
            d = json.loads(p.stdout)
        except json.JSONDecodeError:
            continue
        if d.get("is_error"):
            continue
        COST.append(d.get("total_cost_usd") or 0)
        u = d["usage"]
        return u.get("input_tokens", 0) + u.get("cache_creation_input_tokens", 0) + u.get("cache_read_input_tokens", 0)
    raise RuntimeError("token count failed 5 times")


def strip_c_comments(src, rust):
    """Remove // and /* */ comments, keeping string, template and char literals."""
    out, i, n = [], 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            i = n if j < 0 else j
        elif src.startswith("/*", i):
            j = src.find("*/", i + 2)
            i = n if j < 0 else j + 2
        elif c == '"' or (not rust and c in "'`") or (rust and c == "'" and (
                src[i + 1:i + 2] == "\\" or src[i + 2:i + 3] == "'")):
            j = i + 1
            while j < n and src[j] != c:
                j += 2 if src[j] == "\\" else 1
            out.append(src[i:j + 1])
            i = j + 1
        else:
            out.append(c)
            i += 1
    lines = [l.rstrip() for l in "".join(out).splitlines()]
    return re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip() + "\n"


def skip_literal(src, i, rust):
    """If a string, template or char literal starts at i, return the index just past it, else None."""
    c = src[i]
    if c == '"' or (not rust and c in "'`") or (rust and c == "'" and (
            src[i + 1:i + 2] == "\\" or src[i + 2:i + 3] == "'")):
        j = i + 1
        while j < len(src) and src[j] != c:
            j += 2 if src[j] == "\\" else 1
        return j + 1
    return None


def cut_block(src, start, rust):
    """Remove from `start` through the brace block that follows it (src has no comments)."""
    i = src.find("{", start)
    if i < 0:
        return src
    depth, j = 0, i
    while j < len(src):
        k = skip_literal(src, j, rust)
        if k is not None:
            j = k
            continue
        if src[j] == "{":
            depth += 1
        elif src[j] == "}":
            depth -= 1
            if depth == 0:
                break
        j += 1
    return src[:start] + src[j + 1:]


def rust_code(t):
    t = strip_c_comments(t, rust=True)
    for pat in (r"#\[cfg\(test\)\]", r"#\[test\]"):
        while True:
            m = re.search(pat, t)
            if not m:
                break
            t = cut_block(t, m.start(), rust=True)
    return re.sub(r"\n{3,}", "\n\n", t).strip() + "\n"


def ts_code(t):
    t = strip_c_comments(t, rust=False)
    while True:
        m = re.search(r"if\s*\(\s*import\.meta\.main\s*\)", t)
        if not m:
            break
        t = cut_block(t, m.start(), rust=False)
    return re.sub(r"\n{3,}", "\n\n", t).strip() + "\n"


CODE = {
    "drics": lambda t: S.drics_no_tests(S.drics_no_comments(t)),
    "python": lambda t: S.py_no_tests(S.py_no_comments(t)),
    "rust": rust_code,
    "ts": ts_code,
}


def ref_strip(text, marker):  # bench/multi/density.py's strip_comments
    return "\n".join(l for l in text.splitlines() if not l.strip().startswith(marker)) + "\n"


def main(argv):
    jobs, model = 8, "haiku"
    a = argv[1:]
    while a:
        k = a.pop(0)
        if k == "--jobs":
            jobs = int(a.pop(0))
        elif k == "--model":
            model = a.pop(0)
    items = []
    for lang, (d, ext, marker) in LANGS.items():
        files = sorted(f for f in os.listdir(d) if f.endswith(ext))
        assert len(files) == 55, (lang, len(files))
        for fn in files:
            items.append(("ref", lang, fn[:-len(ext)], ref_strip(open(os.path.join(d, fn), encoding="utf-8").read(),
                                                                marker)))
    common = {}
    for m in ("haiku", "sonnet", "opus"):
        passed = None
        for lang in LANGS:
            rd = os.path.join(RES, lang, m, "records")
            ok = {f[:-5] for f in os.listdir(rd) if json.load(open(os.path.join(rd, f)))["pass_feedback"]}
            passed = ok if passed is None else passed & ok
        common[m] = sorted(passed)
        for lang, (_, ext, _) in LANGS.items():
            for t in common[m]:
                text = open(os.path.join(RES, lang, m, "feedback", t + ext), encoding="utf-8").read()
                code = CODE[lang](text)
                p = os.path.join(OUT, "code", m, lang, t + ext)
                os.makedirs(os.path.dirname(p), exist_ok=True)
                open(p, "w", encoding="utf-8").write(code)
                items.append((m, lang, t, code))
    os.makedirs(OUT, exist_ok=True)
    base = statistics.median(prompt_tokens(PREFIX, model) for _ in range(5))

    cache_path = os.path.join(OUT, "cache-" + model + ".json")
    cache = json.load(open(cache_path)) if os.path.exists(cache_path) else {}
    lock = threading.Lock()

    def one(it):
        key = hashlib.sha256(it[3].encode()).hexdigest()
        with lock:
            raw = cache.get(key)
        if raw is None:
            raw = sorted(prompt_tokens(PREFIX + it[3], model) for _ in range(3))
            with lock:
                cache[key] = raw
                if len(cache) % 50 == 0:
                    json.dump(cache, open(cache_path, "w"))
        return it[0], it[1], it[2], len(it[3]), raw[1] - base, [r - base for r in raw]

    rows = []
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        for r in pool.map(one, items):
            rows.append(dict(zip(("corpus", "lang", "task", "chars", "tokens", "samples"), r)))
    json.dump(cache, open(cache_path, "w"))
    summary = {}
    for corpus in ("ref", "haiku", "sonnet", "opus"):
        for lang in LANGS:
            rs = [r for r in rows if r["corpus"] == corpus and r["lang"] == lang]
            summary[f"{corpus}/{lang}"] = {
                "files": len(rs), "tokens": sum(r["tokens"] for r in rs), "chars": sum(r["chars"] for r in rs),
                "median_tokens": statistics.median(r["tokens"] for r in rs),
                "tier1": sum(r["tokens"] for r in rs if int(r["task"][:3]) <= 40),
                "tier2": sum(r["tokens"] for r in rs if int(r["task"][:3]) > 40),
                "without_055": sum(r["tokens"] for r in rs if not r["task"].startswith("055"))}
        py = summary[f"{corpus}/python"]
        for lang in LANGS:
            s = summary[f"{corpus}/{lang}"]
            s["vs_python"] = s["tokens"] / py["tokens"]
            s["vs_python_without_055"] = s["without_055"] / py["without_055"]
            by_task = {r["task"]: r["tokens"] for r in rows if r["corpus"] == corpus and r["lang"] == lang}
            pyt = {r["task"]: r["tokens"] for r in rows if r["corpus"] == corpus and r["lang"] == "python"}
            s["median_task_ratio_vs_python"] = statistics.median(by_task[t] / pyt[t] for t in by_task if pyt[t] > 0)
            s["tasks_longer_than_python"] = sum(by_task[t] > pyt[t] for t in by_task)
    out = {"model": model, "prefix": PREFIX, "baseline_prefix": base, "common_tasks": common,
           "counting_cost_usd": sum(COST), "counting_calls": len(COST), "rows": rows, "summary": summary}
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "density2.json"), "w") as fh:
        json.dump(out, fh, indent=2)
    print("| Corpus | Language | Files | Tokens | / Python | Without 055, / Python | Median per-task ratio |"
          " Longer than Python | Chars | Chars/token |")
    print("|" + "---|" * 10)
    for k, s in summary.items():
        c, lang = k.split("/")
        print(f"| {c} | {lang} | {s['files']} | {s['tokens']:,} | {s['vs_python']:.2f} | "
              f"{s['vs_python_without_055']:.2f} | {s['median_task_ratio_vs_python']:.2f} | "
              f"{s['tasks_longer_than_python']} | {s['chars']:,} | {s['chars'] / s['tokens']:.2f} |")
    print(f"\ncounting calls: {len(COST)}, CLI cost ${sum(COST):.4f}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
