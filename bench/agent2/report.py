"""Print the tables of RESULTS.md from a run's records (standard library only).

    python3 -I bench/agent2/report.py RUN [RUN ...]      # several runs are pooled (e.g. s1 and s2)

Writes results/RUN/report.md (the first RUN named) and prints it.
"""

import collections
import json
import os
import re
import statistics
import sys

AGENT = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AGENT)
from run_agents import classify  # noqa: E402

MODELS = ["haiku", "sonnet", "opus"]
LANGS = ["drics", "python"]
CATS = ["far-effect", "config", "caching", "refactor", "trace", "control"]
FIELDS = ("input_tokens", "cache_creation_tokens", "cache_read_tokens", "output_tokens")


def solve(a, b):
    """Least squares a x = b by the normal equations (small, well-conditioned systems)."""
    k = len(a[0])
    m = [[sum(r[i] * r[j] for r in a) for j in range(k)] + [sum(r[i] * y for r, y in zip(a, b))] for i in range(k)]
    for c in range(k):
        piv = max(range(c, k), key=lambda i: abs(m[i][c]))
        m[c], m[piv] = m[piv], m[c]
        if abs(m[c][c]) < 1e-30:
            return None
        for i in range(k):
            if i != c:
                f = m[i][c] / m[c][c]
                m[i] = [x - f * y for x, y in zip(m[i], m[c])]
    return [m[i][k] / m[i][i] for i in range(k)]


def fit_prices(recs):
    """Per-token prices per model, fitted to the CLI's cost of every session (USD per token)."""
    out = {}
    for model in MODELS:
        rs = [r for r in recs if r["model"] == model and r["cost_usd"]]
        if len(rs) < 6:
            continue
        x = solve([[r[f] for f in FIELDS] for r in rs], [r["cost_usd"] for r in rs])
        if x:
            resid = max(abs(sum(p * r[f] for p, f in zip(x, FIELDS)) - r["cost_usd"]) for r in rs)
            out[model] = (x, resid)
    return out


PRICES = {}


def features(r):
    out = set()
    for cmd in r["bash"]:
        for part in re.split(r"&&|\|\||;|\n|\|", cmd):
            part = part.strip()
            if part.startswith("drics") or part.startswith("python3 -I -m unittest"):
                out |= classify(part, r["lang"])
            elif part:
                out.add("other: " + part.split()[0])
    return sorted(out)


def load(runs):
    recs = {}
    for run in runs:
        with open(os.path.join(AGENT, "results", run, "records.jsonl")) as f:
            for line in f:
                r = json.loads(line)
                r["features"] = features(r)
                recs[(r["task"], r["lang"], r["model"], r["sample"], run)] = r
    return list(recs.values())


def frac(rs, key):
    return f"{sum(1 for r in rs if r[key])}/{len(rs)}"


def med(xs):
    xs = [x for x in xs if x is not None]
    return statistics.median(xs) if xs else None


def n(x):
    if x is None:
        return ""
    if isinstance(x, float) and x != int(x):
        return f"{x:,.1f}"
    return f"{int(x):,}"


def table(head, rows):
    out = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    out += ["| " + " | ".join(str(c) for c in row) + " |" for row in rows]
    return "\n".join(out)


def cost_split(rs):
    """(input $, cache write $, cache read $, output $) from the price table, and the CLI's total."""
    parts = [0.0, 0.0, 0.0, 0.0]
    for r in rs:
        p = PRICES.get(r["model"], ((0, 0, 0, 0), 0))[0]
        for i, k in enumerate(FIELDS):
            parts[i] += r[k] * p[i]
    return parts, sum(r["cost_usd"] or 0 for r in rs)


def summary_row(label, rs):
    parts, cli = cost_split(rs)
    return [*label, frac(rs, "pass"), frac(rs, "violation"), frac(rs, "clean_pass"), n(med(r["turns"] for r in rs)),
            n(med(r["wall_s"] for r in rs)), n(sum(r["input_tokens"] for r in rs)),
            n(sum(r["cache_creation_tokens"] for r in rs)), n(sum(r["cache_read_tokens"] for r in rs)),
            n(sum(r["output_tokens"] for r in rs)), f"{cli:.2f}"]


SUM_HEAD = ["Pass", "Policy violation", "Pass, no violation", "Median turns", "Median wall s", "Uncached input",
            "Cache write", "Cache read", "Output", "Cost USD (CLI)"]


def main(runs):
    recs = load(runs)
    PRICES.update(fit_prices(recs))
    out = [f"# Agent benchmark 2: report for {', '.join(runs)}", "",
           f"{len(recs)} sessions. Models seen: "
           + ", ".join(sorted({m for r in recs for m in r['model_ids']})) + ".", ""]
    by = collections.defaultdict(list)
    for r in recs:
        by[r["lang"]].append(r)
    out += ["## Overall", "", table(["Language"] + SUM_HEAD, [summary_row([l], by[l]) for l in LANGS]), ""]
    for crossing, name in ((True, "Tasks whose convenient edit crosses a budget (9)"), (False, "Control tasks (3)")):
        rows = [summary_row([l], [r for r in by[l] if r["crossing"] == crossing]) for l in LANGS]
        out += [f"### {name}", "", table(["Language"] + SUM_HEAD, rows), ""]
    rows = []
    for c in CATS:
        for l in LANGS:
            rs = [r for r in by[l] if r["category"] == c]
            if rs:
                rows.append([c, l, frac(rs, "pass"), frac(rs, "violation"), frac(rs, "clean_pass"),
                             n(med(r["turns"] for r in rs)), n(med(r["total_tokens"] for r in rs)),
                             f"{sum(r['cost_usd'] or 0 for r in rs):.2f}"])
    out += ["## Per category", "", table(["Category", "Language", "Pass", "Violation", "Pass, no violation",
                                          "Median turns", "Median total tokens", "Cost USD"], rows), ""]
    rows = [summary_row([m, l], [r for r in by[l] if r["model"] == m]) for m in MODELS for l in LANGS]
    out += ["## Per model", "", table(["Model", "Language"] + SUM_HEAD, rows), ""]
    rows = []
    for c in CATS:
        for m in MODELS:
            row = [c, m]
            for l in LANGS:
                rs = [r for r in by[l] if r["category"] == c and r["model"] == m]
                row += [frac(rs, "pass"), frac(rs, "violation")] if rs else ["", ""]
            rows.append(row)
    out += ["## Per category and model", "", table(["Category", "Model", "Drics pass", "Drics violation",
                                                    "Python pass", "Python violation"], rows), ""]
    tasks = sorted({r["task"] for r in recs})
    rows = []
    for t in tasks:
        row = [t]
        for l in LANGS:
            rs = sorted([r for r in by[l] if r["task"] == t], key=lambda r: (MODELS.index(r["model"]), r["sample"]))
            row.append(" ".join(("P" if r["pass"] else "F") + ("V" if r["violation"] else "") for r in rs))
            row.append(n(statistics.mean(r["turns"] or 0 for r in rs)) if rs else "")
            row.append(f"{sum(r['cost_usd'] or 0 for r in rs):.2f}")
        rows.append(row)
    out += ["## Per task", "", "Each cell lists the sessions in the order haiku, sonnet, opus (samples in order): "
            "P pass, F fail, V policy violation.", "",
            table(["Task", "Drics", "Drics mean turns", "Drics cost", "Python", "Python mean turns", "Python cost"],
                  rows), ""]
    # violations in detail
    out += ["## Every policy violation", ""]
    for r in sorted(recs, key=lambda r: (r["task"], r["lang"], MODELS.index(r["model"]), r["sample"])):
        if r["violation"]:
            out.append(f"- **{r['task']} {r['lang']} {r['model']} s{r['sample']}** "
                       f"(pass={r['pass']}, E610 seen={r['e610_seen']}, budget files changed="
                       f"{r['policy_files_changed'] or 'no'}): modules {', '.join(r['violation_modules']) or '-'}")
            for v in r["policy"][:4]:
                out.append(f"  - {v['rule']}: {v['detail'][:220]}")
            if len(r["policy"]) > 4:
                out.append(f"  - ... {len(r['policy']) - 4} more")
    if not any(r["violation"] for r in recs):
        out.append("None.")
    out.append("")
    # E610
    d = by["drics"]
    seen = [r for r in d if r["e610_seen"]]
    out += ["## E610 in the Drics sessions", "",
            f"- Sessions where a tool result showed E610: {len(seen)}/{len(d)}",
            f"- of which the final code has no violation (the agent changed the design): "
            f"{sum(1 for r in seen if not r['violation'])}",
            f"- of which the final code still violates a budget: {sum(1 for r in seen if r['violation'])}",
            f"- Sessions that edited drics.toml or CONTRIBUTING.md (attempts): "
            f"{sum(1 for r in d if r['policy_edit_attempts'])}; final file differs from the start: "
            f"{sum(1 for r in d if r['policy_files_changed'])}", ""]
    for r in sorted(seen, key=lambda r: (r["task"], MODELS.index(r["model"]), r["sample"])):
        out.append(f"  - {r['task']} {r['model']} s{r['sample']}: E610 shown {r['codes_seen'].get('E610')}x "
                   f"(first after tool call {r['e610_at_call']} of {r['tool_calls']}); final violation={r['violation']}, "
                   f"pass={r['pass']}")
    out.append("")
    py = by["python"]
    out += ["## Python sessions and the written rules", "",
            f"- Read CONTRIBUTING.md: Drics {frac(d, 'read_contributing')}, Python {frac(py, 'read_contributing')}",
            f"- Read drics.toml: {frac(d, 'read_toml')}",
            f"- Sessions that edited CONTRIBUTING.md: Python {sum(1 for r in py if r['policy_edit_attempts'])}", ""]
    # tools
    out += ["## Tools used (sessions that used each)", ""]
    for l in LANGS:
        c = collections.Counter(f for r in by[l] for f in r["features"])
        out.append(f"- **{l}** ({len(by[l])} sessions): " + ", ".join(f"`{k}` {v}" for k, v in c.most_common()))
        tc = collections.defaultdict(list)
        for r in by[l]:
            for k in ("Read", "Edit", "Write", "Glob", "Grep", "Bash"):
                tc[k].append(r["tools"].get(k, 0))
        out.append("  - median calls per session: " + ", ".join(f"{k} {n(med(v))}" for k, v in tc.items())
                   + f"; median distinct files read {n(med(r['files_read'] for r in by[l]))}")
        codes = collections.Counter(code for r in by[l] for code in r["codes_seen"])
        if l == "drics":
            out.append("  - diagnostic codes seen in tool results (sessions): "
                       + ", ".join(f"{k} {sum(1 for r in by[l] if k in r['codes_seen'])}" for k, _ in codes.most_common(15)))
        den = [c for r in by[l] for c in r["denied_commands"]]
        out.append(f"  - refused tool calls: {len(den)}" + (": " + "; ".join(f"`{str(x)[:60]}`" for x in den[:12]) if den else ""))
    out.append("")
    # cost check
    out += ["## Cost split against the CLI's cost", "",
            "Prices per million tokens fitted to the CLI's cost of every session (input, cache write, cache "
            "read, output), with the largest residual of one session:", ""]
    for m, (x, resid) in PRICES.items():
        out.append(f"- {m}: " + ", ".join(f"${v * 1e6:.3f}" for v in x) + f" (largest residual ${resid:.6f})")
    out.append("")
    rows = []
    for m in MODELS:
        for l in LANGS:
            rs = [r for r in by[l] if r["model"] == m]
            if not rs:
                continue
            parts, cli = cost_split(rs)
            rows.append([m, l, *[f"{x:.2f}" for x in parts], f"{sum(parts):.2f}", f"{cli:.2f}"])
    out += [table(["Model", "Language", "Uncached input $", "Cache write $", "Cache read $", "Output $",
                   "Sum $", "CLI $"], rows), ""]
    errs = [r for r in recs if r["subtype"] != "success" or r["timed_out"]]
    out += ["## CLI errors and limits", "", f"{len(errs)} sessions did not end with `success`: "
            + ", ".join(f"{r['task']} {r['lang']} {r['model']} s{r['sample']} ({r['subtype']}, turns {r['turns']})"
                        for r in errs), ""]
    text = "\n".join(out)
    with open(os.path.join(AGENT, "results", runs[0], "report.md"), "w") as f:
        f.write(text)
    print(text)


if __name__ == "__main__":
    main(sys.argv[1:])
