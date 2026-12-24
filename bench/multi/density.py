#!/usr/bin/env python3
"""Token density: the real tokens of the 55 reference solutions in each language.

    python3 -I bench/multi/density.py [--jobs 8] [--model haiku]

The count uses bench/guide/count_tokens.py's method (imported): each text is sent as the prompt to
`claude -p` with a fixed system prompt and no tools, input + cache tokens are read from the JSON
usage. One change to that method: a prompt that starts with "/" is read by the CLI as a slash
command, not sent as text, and many references start with a `//` comment (the first attempt of this
script counted Drics 051 as 56 tokens). So every text is sent after the fixed line "Source file:",
and the measurement of that line alone is subtracted instead of the prompt "x". The CLI's count of
the same text varies by a token or two between calls, so every text is measured 3 times and the
median is used, and the baseline is the median of 5.
Each file is measured twice:
as written, and with full-line comments removed (lines whose first non-space characters are `//`
in Drics, Rust and TypeScript, or `#` in Python), since the references were written by different
hands with different comment habits. Writes target/multi/density/density.json.

References: Drics bench/reference/*.drc, Python bench/xlang/reference/*.py,
Rust bench/multi/reference/rs/*.rs, TypeScript bench/multi/reference/ts/*.ts.
"""
import concurrent.futures
import json
import os
import statistics
import sys

MULTI = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(MULTI)
REPO = os.path.dirname(BENCH)
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(BENCH, "guide"))
import count_tokens  # noqa: E402  (bench/guide/count_tokens.py)

PREFIX = "Source file:\n"
LANGS = {
    "Drics": (os.path.join(BENCH, "reference"), ".drc", "//"),
    "Python": (os.path.join(BENCH, "xlang", "reference"), ".py", "#"),
    "Rust": (os.path.join(MULTI, "reference", "rs"), ".rs", "//"),
    "TypeScript": (os.path.join(MULTI, "reference", "ts"), ".ts", "//"),
}


def strip_comments(text, marker):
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
    base = statistics.median(count_tokens.prompt_tokens(PREFIX, model) for _ in range(5))
    items = []
    for lang, (d, ext, marker) in LANGS.items():
        files = sorted(f for f in os.listdir(d) if f.endswith(ext))
        if len(files) != 55:
            raise SystemExit(f"{lang}: {len(files)} references, expected 55")
        for f in files:
            text = open(os.path.join(d, f), encoding="utf-8").read()
            items.append((lang, f[:-len(ext)], "as_written", text))
            items.append((lang, f[:-len(ext)], "no_comments", strip_comments(text, marker)))

    def one(it):
        lang, task, variant, text = it
        raw = sorted(count_tokens.prompt_tokens(PREFIX + text, model) for _ in range(3))
        return lang, task, variant, len(text), raw[1] - base, [r - base for r in raw]

    rows = []
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        for r in pool.map(one, items):
            rows.append(dict(zip(("lang", "task", "variant", "chars", "tokens", "samples"), r)))
    summary = {}
    for lang in LANGS:
        for variant in ("as_written", "no_comments"):
            rs = [r for r in rows if r["lang"] == lang and r["variant"] == variant]
            for tier, sel in (("all", rs), ("tier1", [r for r in rs if int(r["task"][:3]) <= 40]),
                              ("tier2", [r for r in rs if int(r["task"][:3]) > 40])):
                summary[f"{lang}/{variant}/{tier}"] = {
                    "files": len(sel), "tokens": sum(r["tokens"] for r in sel),
                    "chars": sum(r["chars"] for r in sel),
                    "median_tokens": statistics.median(r["tokens"] for r in sel)}
    out = {"model": model, "prefix": PREFIX, "baseline_prefix": base, "rows": rows, "summary": summary}
    os.makedirs(os.path.join(REPO, "target", "multi", "density"), exist_ok=True)
    with open(os.path.join(REPO, "target", "multi", "density", "density.json"), "w") as f:
        json.dump(out, f, indent=2)
    for k, v in summary.items():
        print(k, v)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
