#!/usr/bin/env python3
"""Cost estimate for one Run 11 pass over the stdlib tier, from Run 10's measured costs. No model calls.

Model, per model and language: Run 10's cost per task is split into prompt (input, cache write, cache
read) and output (thinking included). The prompt part is scaled by the stdlib prompt size over Run 10's
(guide included for Drics, at today's guide size); the output part by the size of this tier's reference
solutions over Run 10's references for the same language. Go was not in Run 10, so it uses Python's
Run 10 figures scaled by Go's references. Rust std-only references carry hand-written JSON, HTTP and
SHA-256 (about 700 lines a file), so Rust gets a range: `lo` scales like Python (a model that writes
only what each task needs) and `hi` scales by Rust's own references. Retries are not modelled; Run 10
had 2 retries in 660 answers.

Needs target/multi2/report.json (Run 10). Usage: python3 -I bench/stdlib/estimate_cost.py"""
import json
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(REPO, "bench", "xlang"))
import run_stdlib as rs  # noqa: E402
import pygrade  # noqa: E402

MODELS = ["haiku", "sonnet", "opus"]


def chars(folder, skip=()):
    files = [f for f in os.listdir(folder) if not any(s in f for s in skip) and not f.endswith(".json")]
    return sum(len(open(os.path.join(folder, f), encoding="utf-8").read()) for f in files) / len(files)


def main():
    rep = json.load(open(os.path.join(REPO, "target", "multi2", "report.json")))
    price = {m: [p / 1e6 for p in rep["prices"][m]["per_million"]] for m in MODELS}
    ids = rs.task_ids()
    p_now = {lang: sum(len(rs.build_prompt(rs.find_task(i), lang)) for i in ids) / len(ids) for lang in rs.LANGS}
    p10 = sum(len(pygrade.build_prompt(pygrade.find_task(f[:-5]))) for f in os.listdir(os.path.join(REPO, "bench", "tasks"))) / 55
    guide_now = len(open(os.path.join(REPO, "docs", "guide", "drics-for-models.md"), encoding="utf-8").read())
    guide10 = len(open(os.path.join(REPO, "bench", "multi2", "drics-for-models-0.9.1.md"), encoding="utf-8").read())
    ref_now = {lang: chars(os.path.join(HERE, "reference", lang), skip=(".nocli",)) for lang in rs.LANGS}
    ref10 = {"drics": chars(os.path.join(REPO, "bench", "reference")),
             "python": chars(os.path.join(REPO, "bench", "xlang", "reference")),
             "rust": chars(os.path.join(REPO, "bench", "multi", "reference", "rs")),
             "ts": chars(os.path.join(REPO, "bench", "multi", "reference", "ts"))}
    ref10["go"] = ref10["python"]
    print(f"avg prompt chars: Run 10 {p10:.0f}; stdlib " + ", ".join(f"{k} {v:.0f}" for k, v in p_now.items()))
    print(f"Drics guide chars: Run 10 {guide10}, now {guide_now}")
    print("avg reference chars, Run 10 -> stdlib: " + ", ".join(f"{k} {ref10[k]:.0f} -> {ref_now[k]:.0f}" for k in rs.LANGS))
    print()
    print("| Model | Language | Run 10 $/task | stdlib $/task | 30 tasks (USD) |")
    print("|---|---|---|---|---|")
    total = {"lo": 0.0, "hi": 0.0}
    for m in MODELS:
        pr = price[m]
        for lang in rs.LANGS:
            r = rep["run10"][f"{m}/{'python' if lang == 'go' else lang}"]
            prompt = (r["input"] * pr[0] + r["cache_write"] * pr[1] + r["cache_read"] * pr[2]) / r["n"]
            out = r["output"] * pr[3] / r["n"]
            if lang == "drics":
                pscale = (p_now[lang] + guide_now) / (p10 + guide10)
            else:
                pscale = p_now[lang] / p10
            oscale = ref_now[lang] / ref10[lang]
            hi = prompt * pscale + out * oscale
            lo = prompt * pscale + out * (ref_now["python"] / ref10["python"] if lang == "rust" else oscale)
            total["lo"] += lo * len(ids)
            total["hi"] += hi * len(ids)
            cell = f"{lo * len(ids):.3f}" if lo == hi else f"{lo * len(ids):.3f} to {hi * len(ids):.3f}"
            print(f"| {m} | {lang} | {r['cost'] / r['n']:.4f} | {lo:.4f}{'' if lo == hi else f' to {hi:.4f}'} | {cell} |")
    print(f"\nall 3 models x 5 languages x 30 tasks: ${total['lo']:.2f} to ${total['hi']:.2f}")


if __name__ == "__main__":
    main()
