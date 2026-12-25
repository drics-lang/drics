#!/usr/bin/env python3
"""Build tasks 056-200 from the specs in this folder (see lib200.py). No model calls.

    python3 -I bench/xlang/ports/b200/build200.py [FIRST-LAST] [--check]

For every spec in range:
  1. runs the Python reference (bench/xlang/reference/NNN-slug.py) on every example as the oracle,
     with the task's files in a scratch folder under target/bench200/ and its env variables;
  2. writes bench/tasks/NNN-slug.json (Drics source) and built/NNN-slug.json (the four ports);
  3. writes bench/xlang/pytasks, bench/multi/rstasks, tstasks and gotasks for those tasks through
     the builders' own functions (build_pytasks.build, build_tasks.build_one, build_gotasks.build_one),
     so `build_pytasks.py`, `build_tasks.py` and `build_gotasks.py` regenerate the same files from
     the port modules p5.py, rs3.py, ts3.py and go2.py.
--check only validates the specs and the oracle (writes nothing).
"""

import glob
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import lib200 as L  # noqa: E402

REPO = os.path.dirname(L.BENCH)
SCRATCH = os.path.join(REPO, "target", "bench200")
BUILT = os.path.join(HERE, "built")


def load_specs():
    specs = []
    for path in sorted(glob.glob(os.path.join(HERE, "s[0-9]*.py"))):
        spec = importlib.util.spec_from_file_location(os.path.basename(path)[:-3], path)
        m = importlib.util.module_from_spec(spec)
        try:
            spec.loader.exec_module(m)
        except Exception as e:  # another author's file being edited: skip it, say so
            print(f"warning: skipping {os.path.basename(path)}: {type(e).__name__}: {e}", file=sys.stderr)
            continue
        specs.extend(m.SPECS)
    ids = [s["id"] for s in specs]
    dup = {i for i in ids if ids.count(i) > 1}
    if dup:
        raise SystemExit(f"duplicate task ids: {sorted(dup)}")
    return specs


ORACLE = r'''
import dataclasses, enum, importlib.util, json, os, sys, threading
sys.setrecursionlimit(10000)
threading.stack_size(512 * 1024 * 1024)
ref, spec_path, out_path = sys.argv[1:4]
spec = json.load(open(spec_path))
s = importlib.util.spec_from_file_location("solution", ref)
m = importlib.util.module_from_spec(s)
sys.modules["solution"] = m
s.loader.exec_module(m)
ns = dict(vars(m)); ns["os"] = os

def enc(v):
    if v is None or isinstance(v, (bool, int, str)):
        return v
    if isinstance(v, float):
        return {"__f": repr(v)}
    if isinstance(v, (list, tuple)):
        return {"__l": [enc(x) for x in v]}
    if isinstance(v, dict):
        return {"__m": [[enc(k), enc(x)] for k, x in v.items()]}
    if isinstance(v, enum.Enum):
        return {"__e": v.name}
    if dataclasses.is_dataclass(v):
        return {"__r": type(v).__name__, "f": {f.name: enc(getattr(v, f.name)) for f in dataclasses.fields(v)}}
    raise TypeError("cannot encode " + repr(type(v)))

out = []
def body():
    for ex in spec:
        try:
            args = [eval(a, ns) for a in ex["args"]]
            r = {"ok": enc(ns[ex["call"]](*args))}
        except ValueError as e:
            r = {"err": str(e)}
        except AssertionError as e:
            r = {"assert": True}
        except BaseException as e:
            r = {"crash": type(e).__name__ + ": " + str(e)[:500]}
        out.append(r)
t = threading.Thread(target=body); t.start(); t.join()
json.dump(out, open(out_path, "w"))
'''


def dec(x, t, cx):
    name, args = t
    if name == "Int":
        assert isinstance(x, int) and not isinstance(x, bool), f"expected an int, got {x!r}"
        return x
    if name == "Float":
        if isinstance(x, dict):
            return float(x["__f"])
        assert isinstance(x, int) and not isinstance(x, bool), f"expected a float, got {x!r}"
        return float(x)
    if name == "Str":
        assert isinstance(x, str), f"expected a str, got {x!r}"
        return x
    if name == "Bool":
        assert isinstance(x, bool), f"expected a bool, got {x!r}"
        return x
    if name == "List":
        assert isinstance(x, dict) and "__l" in x, f"expected a list, got {str(x)[:100]}"
        return [dec(e, args[0], cx) for e in x["__l"]]
    if name == "Map":
        assert isinstance(x, dict) and "__m" in x, f"expected a dict, got {str(x)[:100]}"
        return {dec(k, args[0], cx): dec(v, args[1], cx) for k, v in x["__m"]}
    if name == "Option":
        return None if x is None else dec(x, args[0], cx)
    if name == "Result":
        return dec(x, args[0], cx)
    if name in cx.T.records:
        assert isinstance(x, dict) and x.get("__r") == name, f"expected a {name}, got {str(x)[:100]}"
        return {f: dec(x["f"][f], ft, cx) for f, ft in cx.T.records[name]}
    if name in cx.T.enums:
        if cx.T.unit_only(name):
            back = {L.upper_snake(v): v for v in cx.T.enums[name]}
            assert isinstance(x, dict) and "__e" in x, f"expected a {name} member, got {str(x)[:100]}"
            return back[x["__e"]]
        vname = x["__r"]
        vtypes = cx.T.enums[name][vname]
        if not vtypes:
            return vname
        fields = cx.fields_of(vname, len(vtypes))
        return tuple([vname] + [dec(x["f"][f], at, cx) for f, at in zip(fields, vtypes)])
    raise ValueError(f"cannot decode type {L.tstr(t)}")


def run_oracle(spec, cx, calls):
    ref = os.path.join(L.XLANG, "reference", spec["id"] + ".py")
    if not os.path.isfile(ref):
        raise SystemExit(f"{spec['id']}: no Python reference at {ref}")
    os.makedirs(SCRATCH, exist_ok=True)
    wd = tempfile.mkdtemp(prefix="oracle-", dir=SCRATCH)
    try:
        for n, c in (spec["files"] or {}).items():
            with open(os.path.join(wd, n), "w", encoding="utf-8") as f:
                f.write(c)
        items = [{"call": c, "args": [a.replace("$DIR", wd) for a in args]} for c, args in calls]
        sp = os.path.join(wd, "_spec.json")
        json.dump(items, open(sp, "w"))
        with open(os.path.join(wd, "_oracle.py"), "w") as f:
            f.write(ORACLE)
        env = dict(os.environ)
        env.update(spec["env"] or {})
        op = os.path.join(wd, "_out.json")
        p = subprocess.run([sys.executable, "-I", os.path.join(wd, "_oracle.py"), ref, sp, op], cwd=wd, env=env,
                           capture_output=True, text=True, timeout=300)
        if p.returncode != 0 or not os.path.exists(op):
            raise SystemExit(f"{spec['id']}: the oracle failed:\n{p.stderr[-3000:]}")
        # A message that names a file of the scratch folder names it through $DIR, as the examples do.
        return json.loads(open(op).read().replace(json.dumps(wd)[1:-1], "$DIR"))
    finally:
        shutil.rmtree(wd, ignore_errors=True)


def build(spec):
    cx = L.prepare(spec)
    fns = {s["name"]: s for s in [spec["_main"]] + spec["_also"]}
    main = spec["_main"]["name"]
    sigs = {lang: spec["sigs"].get(lang) or [L.auto_sig(lang, s, cx) for s in [spec["_main"]] + spec["_also"]]
            for lang in ("py", "rs", "ts", "go")}
    rs_sig = {}
    for sg in sigs["rs"]:
        import re
        rs_sig[re.match(r"\s*(?:pub\s+)?fn\s+(\w+)", sg).group(1)] = sg
    if spec["tier"] == 1 and spec["also"]:
        raise SystemExit(f"{spec['id']}: tier-1 tasks have one function (`also` is tier 2 only)")
    calls = []
    for k, e in enumerate(spec["examples"], 1):
        fn = fns[e["call"] or main]
        if len(e["args"]) != len(fn["params"]):
            raise SystemExit(f"{spec['id']} example {k}: {len(e['args'])} args for {len(fn['params'])} params")
        calls.append((fn["name"], [L.ser("py", v, L.ptype(p["type"]) if not L.fn_type(p["type"]) else None, cx)
                                   for v, p in zip(e["args"], fn["params"])]))
    res = run_oracle(spec, cx, calls)
    examples = {lang: [] for lang in L.LANGS}
    for k, (e, r) in enumerate(zip(spec["examples"], res), 1):
        fn = fns[e["call"] or main]
        rt = L.ptype(fn["returns"])
        where = f"{spec['id']} example {k}"
        if "crash" in r:
            raise SystemExit(f"{where}: the Python reference crashed: {r['crash']}")
        if e["fails"]:
            if "assert" not in r:
                raise SystemExit(f"{where}: expected a broken precondition, the reference gave {r}")
            val = None
        elif "assert" in r:
            raise SystemExit(f"{where}: the reference broke its precondition")
        elif "err" in r:
            if rt[0] != "Result":
                raise SystemExit(f"{where}: ValueError from a function that does not return a Result")
            val = L.Err(r["err"])
        else:
            val = dec(r["ok"], rt, cx)
        if "expected" in e and not e["fails"]:
            want = e["expected"]
            if isinstance(want, L.Ok):
                want = want.v
            if not _same(want, val):
                raise SystemExit(f"{where}: stated expected {want!r} but the Python reference gives {val!r}")
        ptypes = [None if L.fn_type(p["type"]) else L.ptype(p["type"]) for p in fn["params"]]
        for lang in L.LANGS:
            if lang == "rs":
                args = [L.ser(lang, v, t, cx, ref=(t is not None and L.rs_param_is_ref(rs_sig[fn["name"]], i)))
                        for i, (v, t) in enumerate(zip(e["args"], ptypes))]
            else:
                args = [L.ser(lang, v, t, cx) for v, t in zip(e["args"], ptypes)]
            item = {"call": fn["name"], "args": args}
            if e["fails"]:
                item["fails"] = True
            elif lang == "drics":
                item["expected"] = L.ser("drics", val, rt, cx)
            elif lang == "rs":
                item["expected"] = {"kind": "returns", "value": L.ser("rs", val, rt, cx)}
            elif isinstance(val, L.Err):
                msg = {"py": repr(val.msg), "ts": L._ts_str(val.msg), "go": L.go_str(val.msg)}[lang]
                item["expected"] = {"kind": "raises", "message": msg}
            else:
                inner = rt[1][0] if rt[0] == "Result" else rt
                item["expected"] = {"kind": "returns", "value": L.ser(lang, val, inner, cx)}
            if lang == "drics" and e["uses"] is not None:
                item["uses"] = e["uses"]
            examples[lang].append(item)
    return cx, sigs, examples


def _same(a, b):
    if isinstance(a, float) or isinstance(b, float):
        return isinstance(a, (int, float)) and isinstance(b, (int, float)) and float(a) == float(b)
    if isinstance(a, (list, tuple)) and isinstance(b, (list, tuple)):
        return len(a) == len(b) and all(_same(x, y) for x, y in zip(a, b))
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(_same(a[k], b[k]) for k in a)
    return type(a) is type(b) and a == b


def drics_task(spec, cx, examples):
    m = spec["_main"]
    t = {"id": spec["id"], "title": spec["title"], "difficulty": spec["difficulty"]}
    if spec["tier"] != 1:
        t["tier"] = spec["tier"]
    decls = L.declarations("drics", spec, cx)
    t["description"] = L.render("drics", spec, cx, decls)
    sigspec = {"name": m["name"], "params": m["params"], "returns": m["returns"]}
    t["function"] = sigspec
    t["must_be_pure"] = not m["uses"]
    t["required_uses"] = m["uses"]
    t["contracts"] = m["contracts"]
    t["types"] = spec["types"]
    if spec["_also"]:
        t["also"] = [{"name": a["name"], "params": a["params"], "returns": a["returns"],
                      "must_be_pure": not a["uses"], "required_uses": a["uses"], "contracts": a["contracts"]}
                     for a in spec["_also"]]
    exs = []
    for e in examples:
        d = {}
        if e["call"] != m["name"]:
            d["call"] = e["call"]
        d["args"] = e["args"]
        if e.get("fails"):
            d["fails_with"] = "R001"
        else:
            d["expected"] = e["expected"]
        if "uses" in e:
            d["uses"] = e["uses"]
        exs.append(d)
    t["examples"] = exs
    t["tags"] = spec["tags"]
    if spec["files"]:
        t["files"] = spec["files"]
    if spec["shown_files"] is not None:
        t["shown_files"] = spec["shown_files"]
    if spec["env"]:
        t["env"] = spec["env"]
    fb = spec["forbidden"].get("drics")
    if fb:
        t["forbidden_methods"] = fb
    return t


def ports(spec, cx, sigs, examples):
    out = {}
    for lang in ("py", "rs", "ts", "go"):
        decls = L.declarations(lang, spec, cx)
        p = {"sigs": sigs[lang], "description": L.render(lang, spec, cx, decls),
             "args": {}, "expected": {}}
        for k, e in enumerate(examples[lang], 1):
            p["args"][k] = e["args"]
            if not e.get("fails"):
                p["expected"][k] = e["expected"]
        if lang in ("ts", "go") and cx.vf:
            p["variant_fields"] = cx.vf
        if spec["forbidden"].get(lang):
            p["forbidden"] = spec["forbidden"][lang]
        out[lang] = p
    return out


def int_keys(port):
    port = dict(port)
    for key in ("args", "expected"):
        if key in port:
            port[key] = {int(k): v for k, v in port[key].items()}
    return port


def main(argv):
    check = "--check" in argv
    argv = [a for a in argv if a != "--check"]
    lo, hi = 56, 200
    if len(argv) > 1:
        lo, hi = (int(x) for x in argv[1].split("-"))
    specs = [s for s in load_specs() if lo <= int(s["id"][:3]) <= hi]
    import build_pytasks
    import build_tasks
    import build_gotasks
    os.makedirs(BUILT, exist_ok=True)
    for spec in specs:
        cx, sigs, examples = build(spec)
        task = drics_task(spec, cx, examples["drics"])
        pp = ports(spec, cx, sigs, examples)
        # Round trip through the builders, exactly as their own scripts will do it.
        pt = build_pytasks.build(task, int_keys(pp["py"]))
        rt = build_tasks.build_one(task, int_keys(pp["rs"]), "rust")
        tt = build_tasks.build_one(task, int_keys(pp["ts"]), "ts")
        gt = build_gotasks.build_one(task, int_keys(pp["go"]))
        n = len(task["examples"])
        print(f"{spec['id']:<28} tier {spec['tier']} {spec['difficulty']:<6} {n} examples")
        if check:
            continue
        with open(os.path.join(L.BENCH, "tasks", spec["id"] + ".json"), "w", encoding="utf-8") as f:
            json.dump(task, f, indent=2, ensure_ascii=False)
            f.write("\n")
        with open(os.path.join(BUILT, spec["id"] + ".json"), "w", encoding="utf-8") as f:
            json.dump(pp, f, indent=1, ensure_ascii=False)
        for folder, obj in ((os.path.join(L.XLANG, "pytasks"), pt), (os.path.join(L.MULTI, "rstasks"), rt),
                            (os.path.join(L.MULTI, "tstasks"), tt), (os.path.join(L.MULTI, "gotasks"), gt)):
            with open(os.path.join(folder, spec["id"] + ".json"), "w", encoding="utf-8") as f:
                json.dump(obj, f, indent=2, ensure_ascii=False)
    print(f"{len(specs)} specs {'checked' if check else 'built'}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
