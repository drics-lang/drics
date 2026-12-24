#!/usr/bin/env python3
"""Cost estimate for one model pass over DricsBench 200, from Run 10's measured costs. No model calls.

    python3 -I bench/xlang/ports/b200/estimate_cost.py [--json]

The 200 tasks are: the 55 Run 10 tasks (001-055), the 115 new ones (056-170: 70 tier 1, 45 tier 2) and
the 30 stdlib tasks (bench/stdlib). The method is bench/stdlib/estimate_cost.py's, per tier:

- Run 10's cost per task (target/multi2/report.json, `run10` per model/language/tier, prices fitted
  exactly) is split into a prompt part (input, cache write, cache read) and an output part.
- The prompt part is scaled by the group's average prompt size over Run 10's for the same tier and
  language (prompts built by the graders, with Run 10's system-prompt guide for Drics; the Drics guide
  counts at today's size, docs/guide/drics-for-models.md, against the frozen 0.9.1 copy).
- The output part is scaled by the group's average reference size over Run 10's references of the
  same tier and language.
- Go was not in Run 10: it uses Python's Run 10 figures, scaled by Go's prompts and Go's references.
- 001-055 are scaled the same way (only the Drics guide and, for Go, the language differ from Run 10).
- The stdlib 30 are bench/stdlib/estimate_cost.py's numbers, recomputed here (Rust as its lo-hi range).
Retries are not modelled (Run 10: 2 retries in 660 answers).
"""
import json
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
REPO = os.path.dirname(BENCH)
for p in (os.path.join(BENCH, "multi2"), os.path.join(BENCH, "multi"), os.path.join(BENCH, "xlang"),
          os.path.join(BENCH, "stdlib")):
    sys.path.insert(0, p)
import run_multi2  # noqa: E402,F401  (patches the Drics prompt templates as Run 10 sent them)
import grade_rs  # noqa: E402
import grade_ts  # noqa: E402
import grade_go  # noqa: E402
import pygrade  # noqa: E402

rg = run_multi2.rg
MODELS = ["haiku", "sonnet", "opus"]
LANGS = ["drics", "python", "rust", "ts", "go"]
REF = {"drics": (os.path.join(BENCH, "reference"), ".drc"),
       "python": (os.path.join(BENCH, "xlang", "reference"), ".py"),
       "rust": (os.path.join(BENCH, "multi", "reference", "rs"), ".rs"),
       "ts": (os.path.join(BENCH, "multi", "reference", "ts"), ".ts"),
       "go": (os.path.join(BENCH, "multi", "reference", "go"), ".go")}


def task_ids():
    return sorted(f[:-5] for f in os.listdir(os.path.join(BENCH, "tasks")) if f.endswith(".json"))


def prompt_len(lang, tid):
    if lang == "drics":
        return len(rg.run.build_prompt(rg.run.find_task(tid)))
    g = {"python": pygrade, "rust": grade_rs, "ts": grade_ts, "go": grade_go}[lang]
    return len(g.build_prompt(g.find_task(tid)))


def ref_len(lang, tid):
    d, ext = REF[lang]
    return len(open(os.path.join(d, tid + ext), encoding="utf-8").read())


def avg(xs):
    return sum(xs) / len(xs)


def stdlib_costs(price):
    """bench/stdlib/estimate_cost.py's per-model, per-language totals for its 30 tasks: (lo, hi)."""
    import estimate_cost as sec  # bench/stdlib/estimate_cost.py
    rs = sec.rs
    rep = json.load(open(os.path.join(REPO, "target", "multi2", "report.json")))
    ids = rs.task_ids()
    p_now = {lang: avg([len(rs.build_prompt(rs.find_task(i), lang)) for i in ids]) for lang in rs.LANGS}
    p10 = avg([len(pygrade.build_prompt(pygrade.find_task(f[:-5])))
               for f in sorted(os.listdir(os.path.join(BENCH, "tasks"))) if f.endswith(".json") and f[:3] <= "055"])
    guide_now = len(open(os.path.join(REPO, "docs", "guide", "drics-for-models.md"), encoding="utf-8").read())
    guide10 = len(open(os.path.join(BENCH, "multi2", "drics-for-models-0.9.1.md"), encoding="utf-8").read())
    ref_now = {lang: sec.chars(os.path.join(sec.HERE, "reference", lang), skip=(".nocli",)) for lang in rs.LANGS}
    ref10 = {lang: avg([ref_len(lang if lang != "go" else "python", t) for t in task_ids() if t[:3] <= "055"])
             for lang in rs.LANGS}
    out = {}
    for m in MODELS:
        pr = price[m]
        for lang in rs.LANGS:
            r = rep["run10"][f"{m}/{'python' if lang == 'go' else lang}"]
            prompt = (r["input"] * pr[0] + r["cache_write"] * pr[1] + r["cache_read"] * pr[2]) / r["n"]
            o = r["output"] * pr[3] / r["n"]
            pscale = (p_now[lang] + guide_now) / (p10 + guide10) if lang == "drics" else p_now[lang] / p10
            oscale = ref_now[lang] / ref10[lang]
            hi = prompt * pscale + o * oscale
            lo = prompt * pscale + o * (ref_now["python"] / ref10["python"] if lang == "rust" else oscale)
            out[(m, lang)] = (lo * len(ids), hi * len(ids))
    return out


def main(argv):
    rep = json.load(open(os.path.join(REPO, "target", "multi2", "report.json")))
    price = {m: [p / 1e6 for p in rep["prices"][m]["per_million"]] for m in MODELS}
    ids = task_ids()
    tier = {t: json.load(open(os.path.join(BENCH, "tasks", t + ".json"))).get("tier", 1) for t in ids}
    run10 = [t for t in ids if t[:3] <= "055"]
    groups = {"001-055 tier 1": [t for t in run10 if tier[t] == 1], "001-055 tier 2": [t for t in run10 if tier[t] == 2],
              "056-170 tier 1": [t for t in ids if t[:3] > "055" and tier[t] == 1],
              "056-170 tier 2": [t for t in ids if t[:3] > "055" and tier[t] == 2]}
    guide_now = len(open(os.path.join(REPO, "docs", "guide", "drics-for-models.md"), encoding="utf-8").read())
    guide10 = len(open(os.path.join(BENCH, "multi2", "drics-for-models-0.9.1.md"), encoding="utf-8").read())
    base = {}  # Run 10 averages per (lang, tier): prompt chars, reference chars
    for lang in LANGS:
        src = "python" if lang == "go" else lang
        for t in (1, 2):
            ts = groups[f"001-055 tier {t}"]
            base[(lang, t)] = (avg([prompt_len(src, x) for x in ts]), avg([ref_len(src, x) for x in ts]))
    sizes = {(lang, g): (avg([prompt_len(lang, x) for x in ts]), avg([ref_len(lang, x) for x in ts]))
             for lang in LANGS for g, ts in groups.items()}
    rows = {}
    for m in MODELS:
        pr = price[m]
        for lang in LANGS:
            src = "python" if lang == "go" else lang
            for g, ts in groups.items():
                t = 1 if "tier 1" in g else 2
                r = rep["run10"][f"{m}/{src}/tier{t}"]
                prompt = (r["input"] * pr[0] + r["cache_write"] * pr[1] + r["cache_read"] * pr[2]) / r["n"]
                out = r["output"] * pr[3] / r["n"]
                p_b, o_b = base[(lang, t)]
                p_g, o_g = sizes[(lang, g)]
                if lang == "drics":
                    pscale = (p_g + guide_now) / (p_b + guide10)
                else:
                    pscale = p_g / p_b
                rows[(m, lang, g)] = (prompt * pscale + out * (o_g / o_b)) * len(ts)
    std = stdlib_costs(price)
    if "--json" in argv:
        print(json.dumps({"groups": {g: len(ts) for g, ts in groups.items()},
                          "rows": {"/".join(k): v for k, v in rows.items()},
                          "stdlib": {"/".join(k): v for k, v in std.items()}}, indent=1))
        return 0
    print("avg prompt / reference chars per group (Run 10 basis for go: python):")
    for lang in LANGS:
        print(f"  {lang:6} " + "  ".join(f"{g}: {sizes[(lang, g)][0]:.0f}/{sizes[(lang, g)][1]:.0f}" for g in groups))
    print(f"  Drics guide: Run 10 {guide10} chars, now {guide_now}\n")
    print("| Model | Language | 001-055 | 056-170 | stdlib 30 | 200 tasks |")
    print("|---|---|---|---|---|---|")
    tot = {"lo": 0.0, "hi": 0.0}
    per_lang = {lang: [0.0, 0.0] for lang in LANGS}
    for m in MODELS:
        for lang in LANGS:
            old = sum(rows[(m, lang, g)] for g in groups if g.startswith("001"))
            new = sum(rows[(m, lang, g)] for g in groups if g.startswith("056"))
            lo, hi = std[(m, lang)]
            s = f"${lo:.2f}" if abs(lo - hi) < 0.005 else f"${lo:.2f} to ${hi:.2f}"
            a, b = old + new + lo, old + new + hi
            t = f"${a:.2f}" if abs(a - b) < 0.005 else f"${a:.2f} to ${b:.2f}"
            print(f"| {m} | {lang} | ${old:.2f} | ${new:.2f} | {s} | {t} |")
            tot["lo"] += a
            tot["hi"] += b
            per_lang[lang][0] += a
            per_lang[lang][1] += b
    print("\nall 3 models: " + ", ".join(f"{lang} ${v[0]:.2f}" + ("" if abs(v[0] - v[1]) < 0.005 else f" to ${v[1]:.2f}")
                                         for lang, v in per_lang.items()))
    print(f"all 3 models x 5 languages x 200 tasks: ${tot['lo']:.2f} to ${tot['hi']:.2f}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
