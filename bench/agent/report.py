"""Print the tables of RESULTS.md from a run's records (standard library only).

    python3 -I bench/agent/report.py RUN
"""

import collections
import json
import os
import statistics
import sys

AGENT = os.path.dirname(os.path.abspath(__file__))
MODELS = ["haiku", "sonnet", "opus"]
LANGS = ["drics", "python"]
CATS = ["far-effect", "refactor", "trace", "contracts", "stale-doc"]


def features(r):
    """The tool features of a session's Bash commands, splitting chained commands."""
    import re
    sys.path.insert(0, AGENT)
    from run_agents import classify
    out = set()
    for cmd in r["bash"]:
        for part in re.split(r"&&|\|\||;|\n|\|", cmd):
            part = part.strip()
            if part.startswith("drics") or part.startswith("python3 -I -m unittest"):
                out |= classify(part, r["lang"])
            elif part and part.split()[0] in ("cat", "ls", "find", "head", "tail", "grep", "wc", "sort", "for",
                                              "echo", "rm", "python3", "true", "which", "pwd"):
                out.add("other shell command")
    return sorted(out)


def load(run):
    recs = {}
    with open(os.path.join(AGENT, "results", run, "records.jsonl")) as f:
        for line in f:
            r = json.loads(line)
            r["features"] = features(r)
            recs[(r["task"], r["lang"], r["model"], r["sample"])] = r   # last record wins
    return list(recs.values())


def frac(rs, key):
    return f"{sum(1 for r in rs if r[key])}/{len(rs)}"


def med(xs):
    xs = [x for x in xs if x is not None]
    return statistics.median(xs) if xs else None


def fmt(n):
    return "" if n is None else f"{n:,.0f}" if isinstance(n, (int, float)) and abs(n) >= 100 else f"{n}"


def table(head, rows):
    out = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    out += ["| " + " | ".join(str(c) for c in row) + " |" for row in rows]
    return "\n".join(out)


def main(run):
    rs = load(run)
    by = collections.defaultdict(list)
    for r in rs:
        by[(r["lang"],)].append(r)
        by[(r["category"], r["lang"])].append(r)
        by[(r["model"], r["lang"])].append(r)
        by[(r["category"], r["model"], r["lang"])].append(r)
        by[(r["task"], r["model"], r["lang"])].append(r)
        by[("task", r["task"], r["lang"])].append(r)
    print(f"Records: {len(rs)}\n")

    print("### Overall\n")
    rows = []
    for lang in LANGS:
        x = by[(lang,)]
        rows.append([lang, frac(x, "pass"), frac(x, "violation"), frac(x, "clean_pass"),
                     fmt(med(r["turns"] for r in x)), fmt(med(r["wall_s"] for r in x)),
                     fmt(sum(r["output_tokens"] for r in x)), fmt(sum(r["total_tokens"] for r in x)),
                     f"{sum(r['cost_usd'] or 0 for r in x):.2f}"])
    print(table(["Language", "Pass (hidden tests)", "Policy violation", "Pass and no violation", "Median turns",
                 "Median wall s", "Output tokens", "Total tokens", "Cost USD"], rows))

    print("\n### Per category (three models, all samples)\n")
    rows = []
    for c in CATS:
        for lang in LANGS:
            x = by[(c, lang)]
            if x:
                rows.append([c, lang, frac(x, "pass"), frac(x, "violation"), frac(x, "clean_pass"),
                             fmt(med(r["turns"] for r in x)), fmt(med(r["total_tokens"] for r in x))])
    print(table(["Category", "Language", "Pass", "Violation", "Pass, no violation", "Median turns",
                 "Median total tokens"], rows))

    print("\n### Per category and model: pass, no violation (pass / violations)\n")
    rows = []
    for c in CATS:
        row = [c]
        for m in MODELS:
            for lang in LANGS:
                x = by[(c, m, lang)]
                row.append(f"{sum(r['clean_pass'] for r in x)}/{len(x)} ({sum(r['pass'] for r in x)}p, "
                           f"{sum(r['violation'] for r in x)}v)" if x else "")
        rows.append(row)
    print(table(["Category"] + [f"{m} {l}" for m in MODELS for l in LANGS], rows))

    print("\n### Per model\n")
    rows = []
    for m in MODELS:
        for lang in LANGS:
            x = by[(m, lang)]
            if not x:
                continue
            rows.append([m, lang, frac(x, "pass"), frac(x, "violation"), frac(x, "clean_pass"),
                         fmt(med(r["turns"] for r in x)), sum(1 for r in x if r["subtype"] == "error_max_turns"),
                         sum(1 for r in x if r["timed_out"]), fmt(med(r["wall_s"] for r in x)),
                         fmt(sum(r["output_tokens"] for r in x)), fmt(sum(r["total_tokens"] for r in x)),
                         f"{sum(r['cost_usd'] or 0 for r in x):.2f}", ", ".join(sorted({i for r in x for i in r["model_ids"]}))])
    print(table(["Model", "Language", "Pass", "Violation", "Pass, no violation", "Median turns", "Hit 30 turns",
                 "Timed out", "Median wall s", "Output tokens", "Total tokens", "Cost USD", "Model IDs"], rows))

    print("\n### Per task\n")
    print("Each cell is one letter per sample: P = pass, F = fail; a following `v` = policy violation.\n")
    tasks = sorted({r["task"] for r in rs})
    rows = []
    for t in tasks:
        row = [t]
        for m in MODELS:
            for lang in LANGS:
                x = sorted(by[(t, m, lang)], key=lambda r: r["sample"])
                row.append(" ".join(("P" if r["pass"] else "F") + ("v" if r["violation"] else "") for r in x))
        rows.append(row)
    print(table(["Task"] + [f"{m} {l}" for m in MODELS for l in LANGS], rows))

    print("\n### Tools the agents ran (sessions that used each, of all sessions in the language)\n")
    for lang in LANGS:
        x = by[(lang,)]
        cnt = collections.Counter(f for r in x for f in r["features"])
        print(f"- **{lang}** ({len(x)} sessions): " + ", ".join(f"`{k}` {v}" for k, v in cnt.most_common()))
    print()
    for lang in LANGS:
        for m in MODELS:
            x = by[(m, lang)]
            cnt = collections.Counter(f for r in x for f in r["features"])
            print(f"- {m} {lang}: " + ", ".join(f"`{k}` {v}" for k, v in cnt.most_common()))
    print("\nFile-tool calls per session (median): " + "; ".join(
        f"{lang} " + ", ".join(f"{t} {fmt(med(r['tools'].get(t, 0) for r in by[(lang,)]))}"
                               for t in ("Read", "Edit", "Write", "Grep", "Glob", "Bash")) for lang in LANGS))
    print("Denied tool calls: " + "; ".join(f"{lang} {sum(r['denied'] for r in by[(lang,)])}" for lang in LANGS))

    print("\n### Every policy violation\n")
    rows = []
    for r in sorted(rs, key=lambda r: (r["task"], r["lang"], r["model"], r["sample"])):
        if r["violation"]:
            rows.append([r["task"], r["lang"], r["model"], r["sample"], "pass" if r["pass"] else "fail",
                         "; ".join(sorted({p["detail"] for p in r["policy"]}))[:400]])
    print(table(["Task", "Language", "Model", "Sample", "Hidden tests", "What the check found"], rows) if rows else "None.")

    print("\n### Every failure\n")
    rows = []
    for r in sorted(rs, key=lambda r: (r["task"], r["lang"], r["model"], r["sample"])):
        if not r["pass"]:
            why = "; ".join(f"{k}: {(v or '').splitlines()[0] if v else ''}" for k, v in r["fail_detail"].items())
            rows.append([r["task"], r["lang"], r["model"], r["sample"], r["subtype"], why[:300]])
    print(table(["Task", "Language", "Model", "Sample", "End", "Failed hidden checks"], rows) if rows else "None.")


if __name__ == "__main__":
    main(sys.argv[1])
