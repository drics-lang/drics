#!/usr/bin/env python3
"""TypeScript grader for the multi-language DricsBench (bench/multi).

Usage:
    python3 -I bench/multi/grade_ts.py <task-id> <solution.ts>     score one solution, print JSON
    python3 -I bench/multi/grade_ts.py --prompt <task-id>          print the TypeScript prompt

The tasks are bench/multi/tstasks/NNN-slug.json (build_tasks.py). Pass/fail mirrors bench/run.py and
bench/xlang/pygrade.py:

  ok == every example passes and there are no check errors.

The solution runs on Node.js 26, which strips the TypeScript types and runs the JavaScript left.
**Nothing type-checks it** (tsc is not installed), so TypeScript is graded on behaviour only.

Check errors (the TypeScript counterpart of `drics check` plus run.py's static rules):
  - loading the file fails (a syntax error, TypeScript syntax that cannot be stripped such as
    `enum`, or an exception at load time): the error Node prints;
  - a required function is not exported, or declares more parameters than the signature;
  - a forbidden call is used (012: `.sort`, `.toSorted`; 053: `RegExp`);
  - the test run timed out.

Example kinds: "returns" (no exception; the result is structurally equal to the expected value:
arrays and Maps element by element, objects by their own enumerable keys, primitives by ===, so
`null` and `undefined` differ), "raises" (an Error, other than an AssertionError, whose message is
exactly the text: the TypeScript form of Drics's Err), "precondition" (an AssertionError, as thrown
by node:assert: the form of a broken `requires`, R001).

Model code runs only in a subprocess (`node`), in a fresh folder under target/multi/tmp/ holding
the task's files, with the task's environment variables and a 60 s timeout. The tests run in a
worker thread with a 512 MB stack (as pygrade.py's thread). Only the Python standard library is used.
"""

import json
import os
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import common  # noqa: E402

TIMEOUT_S = 60
NODE = "node"


def find_task(task_id):
    return common.find_task("tstasks", task_id)


def closing(which, types_note, tier1):
    needs = "it needs" if tier1 else "needed"
    return (f"Reply with one complete TypeScript module that exports the {which}{types_note} and any helper\n"
            f"functions {needs}. It is run by Node.js 26, which strips the types without type-checking, so use "
            "only erasable TypeScript syntax (no `enum`, `namespace` or parameter properties). Do not run "
            "anything at load time. You may include tests under `if (import.meta.main) { ... }`.")


def build_prompt(task):
    return common.build_prompt(task, "TypeScript", "TypeScript (Node.js 26, standard library only, no npm packages)",
                               closing)


def js_path(wd):
    return json.dumps(wd)[1:-1]


def subst(text, wd):
    return text.replace("$DIR", js_path(wd))


RUNNER = r"""
import { Worker } from "node:worker_threads";
import { writeFileSync } from "node:fs";
const [mode, outPath] = process.argv.slice(2);
const w = new Worker(new URL("./bench_worker.mjs", import.meta.url), {
  workerData: { mode }, resourceLimits: { stackSizeMb: 512 }, stdout: false, stderr: false });
w.on("message", (m) => { writeFileSync(outPath, JSON.stringify(m)); });
w.on("error", (e) => { writeFileSync(outPath, JSON.stringify({ worker_error: String(e && e.stack || e) })); });
"""

WORKER = r"""
import { workerData, parentPort } from "node:worker_threads";
import { inspect } from "node:util";
import assert from "node:assert";
const { mode } = workerData;
const spec = (await import("./bench_spec.mjs"));

function deepEq(a, b) {
  if (a === b) return true;
  if (typeof a === "number" && typeof b === "number") return Number.isNaN(a) && Number.isNaN(b);
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  if (Array.isArray(a)) {
    if (a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (!deepEq(a[i], b[i])) return false;
    return true;
  }
  if ((a instanceof Map) !== (b instanceof Map)) return false;
  if (a instanceof Map) {
    if (a.size !== b.size) return false;
    for (const [k, v] of a) { if (!b.has(k) || !deepEq(v, b.get(k))) return false; }
    return true;
  }
  if ((a instanceof Set) || (b instanceof Set)) return false;
  const ka = Object.keys(a), kb = Object.keys(b);
  if (ka.length !== kb.length) return false;
  for (const k of ka) { if (!Object.prototype.hasOwnProperty.call(b, k) || !deepEq(a[k], b[k])) return false; }
  return true;
}
const show = (v) => inspect(v, { depth: 6, maxArrayLength: 20, breakLength: Infinity }).slice(0, 300);
const isAssertion = (e) => e instanceof assert.AssertionError || (e && e.name === "AssertionError");

let m;
try {
  m = await import("./solution.ts");
} catch (e) {
  parentPort.postMessage({ import_error: String(e && e.stack || e).slice(-3000) });
  process.exit(0);
}
if (mode === "check") {
  const errors = [];
  for (const fn of spec.functions) {
    const f = m[fn.name];
    if (typeof f !== "function") { errors.push(`static: no exported function named \`${fn.name}\` was found`); continue; }
    if (f.length > fn.nparams) errors.push(`static: \`${fn.name}\` must take ${fn.nparams} parameters (${fn.params.join(", ")}), found ${f.length}`);
  }
  parentPort.postMessage({ errors });
} else {
  const results = [];
  for (const ex of spec.examples) {
    const r = { example: ex.k, ok: false };
    try {
      const f = m[ex.call];
      const args = ex.args();
      let got;
      try {
        got = f(...args);
      } catch (e) {
        if (isAssertion(e)) {
          r.ok = ex.kind === "precondition";
          if (!r.ok) r.got = "threw AssertionError: " + String(e.message).slice(0, 300);
        } else if (ex.kind === "raises") {
          const msg = ex.message;
          r.ok = e instanceof Error && e.message === msg;
          if (!r.ok) r.got = "threw " + show(e instanceof Error ? (e.name + "(" + JSON.stringify(e.message) + ")") : e);
        } else {
          r.got = "threw " + (e instanceof Error ? e.name + ": " + String(e.message).slice(0, 300) : show(e));
        }
        results.push(r);
        continue;
      }
      if (ex.kind === "returns") {
        r.ok = deepEq(got, ex.want());
        if (!r.ok) r.got = "returned " + show(got);
      } else {
        r.got = "returned " + show(got);
      }
    } catch (e) {
      r.got = "harness: " + String(e).slice(0, 300);
    }
    results.push(r);
  }
  parentPort.postMessage({ results });
}
"""


def spec_module(task, wd):
    lines = ["export const functions = " + json.dumps(task["functions"]) + ";", "export const examples = ["]
    for k, ex in enumerate(task["examples"], 1):
        e = ex["expect"]
        args = ", ".join(subst(a, wd) for a in ex["args"])
        item = f'  {{ k: {k}, call: {json.dumps(ex["call"])}, kind: {json.dumps(e["kind"])}, args: () => [{args}]'
        if e["kind"] == "returns":
            item += f", want: () => ({subst(e['value'], wd)})"
        if e["kind"] == "raises":
            item += f", message: {subst(e['message'], wd)}"
        lines.append(item + " },")
    lines.append("];")
    return "\n".join(lines) + "\n"


def clean_node_error(text, wd):
    out = []
    for line in text.splitlines():
        s = line.strip()
        if s.startswith("at ") and ("node:internal" in s or "bench_worker" in s or "bench_load" in s):
            continue
        if s.startswith("node:internal/modules/run_main") or s == "triggerUncaughtException(" or s == "^" \
                or s.startswith("Node.js v"):
            continue
        out.append(line)
    t = "\n".join(out).strip()
    return t.replace("file://" + wd + "/", "").replace(wd + "/", "").replace(wd, ".")


def run_node(args, wd, env, timeout=TIMEOUT_S):
    return subprocess.run([NODE] + args, capture_output=True, text=True, timeout=timeout, env=env, cwd=wd)


def evaluate(task, solution_path):
    with open(solution_path, encoding="utf-8") as f:
        src = f.read()
    total = len(task["examples"])
    result = {"task": task["id"], "ok": False, "passed": 0, "failed": total, "total": total,
              "check_errors": [], "failures": []}
    result["check_errors"].extend(common.forbidden_errors(task, src))
    wd = common.workdir("ts-")
    try:
        for name, content in task.get("files", {}).items():
            with open(os.path.join(wd, name), "w", encoding="utf-8") as f:
                f.write(content)
        files = {"solution.ts": src, "package.json": '{"type": "module"}\n', "bench_runner.mjs": RUNNER,
                 "bench_worker.mjs": WORKER, "bench_spec.mjs": spec_module(task, wd),
                 "bench_load.mjs": 'import "./solution.ts";\n'}
        for name, content in files.items():
            with open(os.path.join(wd, name), "w", encoding="utf-8") as f:
                f.write(content)
        env = dict(os.environ)
        env.update(task.get("env", {}))
        env.pop("NODE_OPTIONS", None)
        # 1. Load the module the way `node` would, to get Node's own error text.
        try:
            p = run_node(["bench_load.mjs"], wd, env)
            if p.returncode != 0:
                result["check_errors"].append("node: loading the file failed:\n" +
                                              clean_node_error(p.stderr, wd)[-3000:])
        except subprocess.TimeoutExpired:
            result["check_errors"].append(f"node: loading the file timed out after {TIMEOUT_S}s")
        # 2. The exports.
        if not result["check_errors"]:
            try:
                out_path = os.path.join(wd, "bench_check.json")
                run_node(["bench_runner.mjs", "check", out_path], wd, env)
                out = json.load(open(out_path)) if os.path.exists(out_path) else None
                if out is None:
                    result["check_errors"].append("node: the check process died")
                elif "import_error" in out or "worker_error" in out:
                    result["check_errors"].append("node: loading the file failed:\n" + clean_node_error(
                        out.get("import_error") or out.get("worker_error"), wd))
                else:
                    result["check_errors"].extend(out.get("errors", []))
            except subprocess.TimeoutExpired:
                result["check_errors"].append(f"node: timed out after {TIMEOUT_S}s")
        # 3. The tests (run even after a check error, as pygrade.py does; they then fail).
        try:
            out_path = os.path.join(wd, "bench_test.json")
            proc = run_node(["bench_runner.mjs", "test", out_path], wd, env)
            out = json.load(open(out_path)) if os.path.exists(out_path) else {}
            res = out.get("results", [])
            passed = {r["example"] for r in res if r["ok"]}
            result["passed"], result["failed"] = len(passed), total - len(passed)
            got = {r["example"]: r.get("got") for r in res}
            for k, ex in enumerate(task["examples"], 1):
                if k not in passed:
                    result["failures"].append({"example": k, "call": ex["display"][:300],
                                               "got": got.get(k, "not run")})
            if result["passed"] < total:
                err = (proc.stderr.strip() + "\n" + str(out.get("worker_error", ""))).strip()
                if err:
                    result["stderr"] = err[-2000:]
        except subprocess.TimeoutExpired:
            result["check_errors"].append(f"tests: timed out after {TIMEOUT_S}s")
    finally:
        shutil.rmtree(wd, ignore_errors=True)
    result["ok"] = result["passed"] == total and total > 0 and not result["check_errors"]
    return result


def main():
    a = sys.argv[1:]
    if len(a) == 2 and a[0] == "--prompt":
        print(build_prompt(find_task(a[1])))
        return 0
    if len(a) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    res = evaluate(find_task(a[0]), a[1])
    print(json.dumps(res, indent=2))
    return 0 if res["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
