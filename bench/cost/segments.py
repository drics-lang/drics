#!/usr/bin/env python3
"""Part B: what the extra Drics tokens are, measured with the real tokenizer.

    python3 -I bench/cost/segments.py [--jobs 8] [--model haiku]

Corpora (each the concatenation of its files, separated by a blank line):
  ref/drics, ref/python      the 55 references (bench/reference, bench/xlang/reference);
  M/drics, M/python          model M's passing final answers (feedback/ folder of Run 8), only the
                             tasks that passed in both languages for that model.
Each corpus is measured as written, without comments (and docstrings), and as "code" (also without
the model's own tests: Drics `test` blocks; Python `if __name__ == "__main__":` blocks and `def test_`
functions). Then, in the Drics code, these segments are cut out and measured on their own:
  contracts     lines starting with `requires` / `ensures`
  uses          ` uses X, Y` clauses on fn lines
  let_types     `: T` annotations on `let` bindings
  lambda_types  `: T` and `-> T` inside `fn(...)` literals
  optres_match  the header and arm lines of `match` expressions whose arms are Some/None/Ok/Err
  counters      lines `i = i + 1`, `i += 1` (manual index/counter upkeep)
Python's equivalents for contracts (`assert` lines outside tests) are measured too.
Tokens: bench/multi/density.py's method ("Source file:" prefix, median of 3; baseline median of 5).
Segments are measured as one joined text per corpus, so a figure is the segment's total over the
corpus (tokens are close to additive across lines; the joined text loses a few context merges).
Writes target/cost/segments.json and the corpus texts under target/cost/segments/.
"""
import concurrent.futures
import json
import os
import re
import statistics
import sys

COST = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(COST)
REPO = os.path.dirname(BENCH)
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(BENCH, "guide"))
import count_tokens  # noqa: E402

PREFIX = "Source file:\n"
OUT = os.path.join(REPO, "target", "cost", "segments")


def files(d, ext):
    return {f[:3]: open(os.path.join(d, f), encoding="utf-8").read()
            for f in sorted(os.listdir(d)) if f.endswith(ext)}


def strip_trailing_comment(line, marker):
    q = False
    for i, ch in enumerate(line):
        if ch == '"':
            q = not q
        elif not q and line.startswith(marker, i) and (i == 0 or line[i - 1] in " \t"):
            return line[:i].rstrip()
    return line


def drics_no_comments(t):
    out = []
    for l in t.splitlines():
        if l.strip().startswith("//"):
            continue
        out.append(strip_trailing_comment(l, "//"))
    return "\n".join(out).strip() + "\n"


def drics_no_tests(t):
    out, skip = [], False
    for l in t.splitlines():
        if not skip and re.match(r"test\s+\"", l):
            skip = not l.rstrip().endswith("}") or l.count("{") != l.count("}")
            continue
        if skip:
            if l.rstrip() == "}":
                skip = False
            continue
        out.append(l)
    return re.sub(r"\n{3,}", "\n\n", "\n".join(out)).strip() + "\n"


def py_no_comments(t):
    t = re.sub(r'(?m)^(\s*)[rubf]?("""|\'\'\')(.*?)\2[ \t]*\n', "", t, flags=re.S)  # docstrings
    out = []
    for l in t.splitlines():
        if l.strip().startswith("#"):
            continue
        out.append(strip_trailing_comment(l, "#"))
    return "\n".join(out).strip() + "\n"


def py_no_tests(t):
    out, skip = [], False
    for l in t.splitlines():
        if re.match(r"if __name__ == ['\"]__main__['\"]", l) or re.match(r"def _?test", l):
            skip = True
            continue
        if skip:
            if l and not l[0].isspace():
                skip = False
            else:
                continue
        out.append(l)
    return re.sub(r"\n{3,}", "\n\n", "\n".join(out)).strip() + "\n"


OPTRES_ARM = re.compile(r"^\s*(Some\(.*\)|None|Ok\(.*\)|Err\(.*\))\s*=>")


def drics_segments(code):
    seg = {k: [] for k in ("contracts", "uses", "let_types", "lambda_types", "optres_match", "counters")}
    lines = code.splitlines()
    for i, l in enumerate(lines):
        s = l.strip()
        if re.match(r"(requires|ensures)\b", s):
            seg["contracts"].append(s)
        m = re.search(r"\)\s*(->\s*[^{]*?)?\s(uses\s+[A-Za-z_][A-Za-z_, ]*)", l)
        if re.match(r"\s*fn\s", l) and m:
            seg["uses"].append(m.group(2).strip())
        for m in re.finditer(r"\blet\s+(?:mut\s+)?[a-z_][A-Za-z0-9_]*\s*(:\s*[^=]+?)\s*=", l):
            seg["let_types"].append(m.group(1))
        for m in re.finditer(r"\bfn\(([^)]*)\)\s*(->\s*[^{]+?)?\s*(uses\s+[^{]+)?\{", l):
            params = m.group(1)
            for pm in re.finditer(r":\s*([^,]+)", params):
                seg["lambda_types"].append(": " + pm.group(1).strip())
            if m.group(2):
                seg["lambda_types"].append(m.group(2).strip())
        if re.match(r"^\s*(\w+\s*[+]=\s*1|(\w+)\s*=\s*\2\s*\+\s*1)\s*$", l):
            seg["counters"].append(s)
        if re.search(r"\bmatch\b.*\{\s*$", l):
            j = i + 1
            while j < len(lines) and not lines[j].strip():
                j += 1
            if j < len(lines) and OPTRES_ARM.match(lines[j]):
                seg["optres_match"].append(s)
        if OPTRES_ARM.match(l):
            seg["optres_match"].append(s)
    return seg


def py_segments(code):
    return {"contracts": [l.strip() for l in code.splitlines() if l.strip().startswith("assert ")]}


def measure(text, model, base):
    raw = sorted(count_tokens.prompt_tokens(PREFIX + text, model) for _ in range(3))
    return raw[1] - base


def main(argv):
    jobs, model = 8, "haiku"
    a = argv[1:]
    while a:
        k = a.pop(0)
        if k == "--jobs":
            jobs = int(a.pop(0))
        elif k == "--model":
            model = a.pop(0)
    os.makedirs(OUT, exist_ok=True)
    corpora = {"ref": (files(os.path.join(BENCH, "reference"), ".drc"),
                       files(os.path.join(BENCH, "xlang", "reference"), ".py"))}
    for m in ("haiku", "sonnet", "opus"):
        d = files(os.path.join(REPO, "target", "multi", "results", "drics", m, "feedback"), ".drc")
        p = files(os.path.join(BENCH, "xlang", "results", "python", m, "feedback"), ".py")
        ok = set()
        for t in d:
            rd = json.load(open([os.path.join(REPO, "target", "multi", "results", "drics", m, "records", f)
                                 for f in os.listdir(os.path.join(REPO, "target", "multi", "results", "drics", m, "records"))
                                 if f.startswith(t)][0]))
            rp = json.load(open([os.path.join(BENCH, "xlang", "results", "python", m, "records", f)
                                 for f in os.listdir(os.path.join(BENCH, "xlang", "results", "python", m, "records"))
                                 if f.startswith(t)][0]))
            if rd["pass_feedback"] and rp["pass_feedback"]:
                ok.add(t)
        corpora[m] = ({t: v for t, v in d.items() if t in ok}, {t: v for t, v in p.items() if t in ok})
    texts = {}
    info = {}
    for name, (dr, py) in corpora.items():
        info[name] = {"tasks": len(dr)}
        dw = "\n\n".join(dr[t] for t in sorted(dr))
        dn = "\n\n".join(drics_no_comments(dr[t]) for t in sorted(dr))
        dc = "\n\n".join(drics_no_tests(drics_no_comments(dr[t])) for t in sorted(dr))
        pw = "\n\n".join(py[t] for t in sorted(py))
        pn = "\n\n".join(py_no_comments(py[t]) for t in sorted(py))
        pc = "\n\n".join(py_no_tests(py_no_comments(py[t])) for t in sorted(py))
        texts.update({f"{name}/drics/as_written": dw, f"{name}/drics/no_comments": dn, f"{name}/drics/code": dc,
                      f"{name}/python/as_written": pw, f"{name}/python/no_comments": pn, f"{name}/python/code": pc})
        segs = {}
        for t in sorted(dr):
            for k, v in drics_segments(drics_no_tests(drics_no_comments(dr[t]))).items():
                segs.setdefault(k, []).extend(v)
        for k, v in segs.items():
            texts[f"{name}/drics/seg/{k}"] = "\n".join(v) + "\n"
            info[name][f"count/{k}"] = len(v)
        psegs = {}
        for t in sorted(py):
            for k, v in py_segments(py_no_tests(py_no_comments(py[t]))).items():
                psegs.setdefault(k, []).extend(v)
        for k, v in psegs.items():
            texts[f"{name}/python/seg/{k}"] = "\n".join(v) + "\n"
            info[name][f"pycount/{k}"] = len(v)
        info[name]["drics_test_blocks"] = sum(len(re.findall(r"(?m)^test\s+\"", dr[t])) for t in dr)
        info[name]["drics_files_with_tests"] = sum(bool(re.search(r"(?m)^test\s+\"", dr[t])) for t in dr)
        info[name]["python_files_with_tests"] = sum("__main__" in py[t] for t in py)
    for k, v in texts.items():
        p = os.path.join(OUT, k.replace("/", "__") + ".txt")
        open(p, "w").write(v)
    base = statistics.median(count_tokens.prompt_tokens(PREFIX, model) for _ in range(5))
    keys = sorted(texts)
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        res = dict(zip(keys, pool.map(lambda k: measure(texts[k], model, base) if texts[k].strip() else 0, keys)))
    out = {"model": model, "baseline": base, "tokens": res, "info": info,
           "chars": {k: len(v) for k, v in texts.items()}}
    json.dump(out, open(os.path.join(REPO, "target", "cost", "segments.json"), "w"), indent=2)
    for k in keys:
        print(f"{k}\t{len(texts[k])}\t{res[k]}")
    print(json.dumps(info, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
