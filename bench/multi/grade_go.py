#!/usr/bin/env python3
"""Go grader for the multi-language DricsBench (bench/multi), added with the 200-task extension.

Usage:
    python3 -I bench/multi/grade_go.py <task-id> <solution.go>     score one solution, print JSON
    python3 -I bench/multi/grade_go.py --prompt <task-id>          print the Go prompt

The tasks are bench/multi/gotasks/NNN-slug.json (build_gotasks.py). Pass/fail mirrors bench/run.py,
grade_rs.py and grade_ts.py:

  ok == every example passes and there are no check errors.

Check errors (the Go counterpart of `drics check` plus run.py's static rules):
  - `go build` rejects the solution on its own, compiled with an empty `func main` (Go's own rules,
    unused imports and variables included): go's errors;
  - the solution builds but the generated tests do not, because a required function is missing or
    has another signature: go's error lines (the test code itself is not shown);
  - a forbidden call is used (012: `sort.`, `slices.Sort*`, `container/heap`);
  - building or running the tests timed out.

Type mapping (build_gotasks.py): Int -> int (64-bit), Float -> float64, Str -> string, Bool -> bool,
List<T> -> []T, Map<K, V> -> map[K]V, Option<T> -> *T (nil is None), Result<T, Str> -> (T, error),
records -> structs with the Drics field names, unit-only enums -> `type E int` constants, other enums
-> an interface with one struct per variant. Example kinds: "returns" (no panic, nil error if the
function returns one, result equal to the expected value), "raises" (a non-nil error whose Error() is
exactly the message: the Go form of Drics's Err), "precondition" (the call must panic: the Go form of
a broken `requires`, R001). Equality is structural (reflect), with a nil slice or map equal to an
empty one, and pointers compared by what they point to.

Each example runs in its own deferred `recover`. The binary runs in a fresh folder under
target/multi/tmp/ holding the task's files, with the task's environment variables (timeout 60 s).
Go is `GO`, or /home/linuxbrew/.linuxbrew/bin/go, or the `go` on PATH, run with GOPROXY=off
GOTOOLCHAIN=local GOTELEMETRY=off CGO_ENABLED=0 and its caches under target/bench200-go/ (as
bench/stdlib does with target/stdlib-go/). Only the Python standard library is used.
"""

import json
import os
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
MULTI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, MULTI)
import common  # noqa: E402

BUILD_TIMEOUT_S = 120
TIMEOUT_S = 60
GO_CACHE = os.environ.get("BENCH_GO_CACHE") or os.path.join(common.REPO, "target", "bench200-go")


def go_bin():
    g = os.environ.get("GO")
    if g:
        return g
    if os.path.isfile("/home/linuxbrew/.linuxbrew/bin/go"):
        return "/home/linuxbrew/.linuxbrew/bin/go"
    return shutil.which("go") or "go"


def go_env(extra=None):
    env = {"PATH": os.path.dirname(go_bin()) + ":/usr/bin:/bin", "HOME": GO_CACHE,
           "GOPROXY": "off", "GOTOOLCHAIN": "local", "GOTELEMETRY": "off", "GOFLAGS": "",
           "GOCACHE": os.path.join(GO_CACHE, "cache"), "GOPATH": os.path.join(GO_CACHE, "gopath"),
           "GOMODCACHE": os.path.join(GO_CACHE, "gopath", "pkg", "mod"), "CGO_ENABLED": "0",
           "GO111MODULE": "auto", "LANG": "C.UTF-8"}
    if extra:
        env.update(extra)
    return env


def find_task(task_id):
    return common.find_task("gotasks", task_id)


def closing(which, types_note, tier1):
    needs = "it needs" if tier1 else "needed"
    return (f"Reply with one complete Go source file in `package main` containing the {which}{types_note} "
            f"and any helper\nfunctions {needs}. Do not include a `main` function. In the examples, "
            "`ptr(v)` stands for a pointer to the value v.")


def build_prompt(task):
    return common.build_prompt(task, "Go", "Go 1.27 (standard library only, no modules to download)", closing)


def subst(text, wd):
    return text.replace("$DIR", wd.replace("\\", "\\\\").replace('"', '\\"'))


HELPERS = r'''
func bench_ptr[T any](v T) *T { return &v }

func bench_eq(a, b reflect.Value) bool {
	if !a.IsValid() || !b.IsValid() {
		return bench_nilish(a) && bench_nilish(b)
	}
	if a.Type() != b.Type() {
		return false
	}
	switch a.Kind() {
	case reflect.Slice:
		if a.Len() != b.Len() {
			return false
		}
		for i := 0; i < a.Len(); i++ {
			if !bench_eq(a.Index(i), b.Index(i)) {
				return false
			}
		}
		return true
	case reflect.Array:
		for i := 0; i < a.Len(); i++ {
			if !bench_eq(a.Index(i), b.Index(i)) {
				return false
			}
		}
		return true
	case reflect.Map:
		if a.Len() != b.Len() {
			return false
		}
		it := a.MapRange()
		for it.Next() {
			bv := b.MapIndex(it.Key())
			if !bv.IsValid() || !bench_eq(it.Value(), bv) {
				return false
			}
		}
		return true
	case reflect.Pointer, reflect.Interface:
		if a.IsNil() || b.IsNil() {
			return a.IsNil() && b.IsNil()
		}
		return bench_eq(a.Elem(), b.Elem())
	case reflect.Struct:
		for i := 0; i < a.NumField(); i++ {
			if !bench_eq(a.Field(i), b.Field(i)) {
				return false
			}
		}
		return true
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64:
		return a.Int() == b.Int()
	case reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		return a.Uint() == b.Uint()
	case reflect.Float32, reflect.Float64:
		return a.Float() == b.Float()
	case reflect.String:
		return a.String() == b.String()
	case reflect.Bool:
		return a.Bool() == b.Bool()
	}
	return false
}

func bench_nilish(v reflect.Value) bool {
	if !v.IsValid() {
		return true
	}
	switch v.Kind() {
	case reflect.Pointer, reflect.Interface, reflect.Slice, reflect.Map, reflect.Func:
		return v.IsNil()
	}
	return false
}

func bench_same(got, want any) bool { return bench_eq(reflect.ValueOf(got), reflect.ValueOf(want)) }

func bench_show(v any) string {
	s := fmt.Sprintf("%+v", bench_deref(reflect.ValueOf(v)))
	if len(s) > 300 {
		s = s[:300]
	}
	return s
}

func bench_deref(v reflect.Value) any {
	if !v.IsValid() {
		return nil
	}
	if v.Kind() == reflect.Pointer {
		if v.IsNil() {
			return "nil"
		}
		return fmt.Sprintf("ptr(%+v)", bench_deref(v.Elem()))
	}
	if v.CanInterface() {
		return v.Interface()
	}
	return fmt.Sprintf("%v", v)
}

func bench_report(k int, ok bool, msg string) {
	if ok {
		fmt.Printf("__BENCH %d ok\n", k)
	} else {
		fmt.Printf("__BENCH %d fail %q\n", k, msg)
	}
}

var _ = strings.Repeat
var _ = os.Getenv
'''


def harness(task, wd):
    fns = {f["name"]: f for f in task["functions"]}
    blocks = []
    for k, ex in enumerate(task["examples"], 1):
        call = f"{ex['call']}({', '.join(subst(a, wd) for a in ex['args'])})"
        errs = fns[ex["call"]].get("returns_error", False)
        kind = ex["expect"]["kind"]
        lhs = "_, _ = " if errs else "_ = "
        if kind == "precondition":
            blocks.append(f"""	func() {{
		defer func() {{
			if r := recover(); r != nil {{ bench_report({k}, true, "") }}
		}}()
		{lhs}{call}
		bench_report({k}, false, "returned without panicking")
	}}()""")
            continue
        head = f"""	func() {{
		defer func() {{
			if r := recover(); r != nil {{ bench_report({k}, false, fmt.Sprint("panicked: ", r)) }}
		}}()
"""
        if kind == "raises":
            msg = subst(ex["expect"]["message"], wd)
            if errs:
                body = f"""		got, err := {call}
		if err == nil {{
			bench_report({k}, false, "returned "+bench_show(got)+" with a nil error")
		}} else {{
			bench_report({k}, err.Error() == ({msg}), "error "+fmt.Sprintf("%q", err.Error()))
		}}
"""
            else:
                body = f"""		_ = {call}
		bench_report({k}, false, "the function returns no error")
"""
        else:
            want = subst(ex["expect"]["value"], wd)
            if errs:
                body = f"""		got, err := {call}
		if err != nil {{
			bench_report({k}, false, "error "+fmt.Sprintf("%q", err.Error()))
		}} else {{
			var want any = {want}
			bench_report({k}, bench_same(got, want), "returned "+bench_show(got))
		}}
"""
            else:
                body = f"""		got := {call}
		var want any = {want}
		bench_report({k}, bench_same(got, want), "returned "+bench_show(got))
"""
        blocks.append(head + body + "\t}()")
    return ("// ---- generated by the benchmark ----\npackage main\n\nimport (\n\t\"fmt\"\n\t\"os\"\n"
            "\t\"reflect\"\n\t\"strings\"\n)\n" + HELPERS + "\nfunc main() {\n" + "\n".join(blocks) + "\n}\n")


def go(args, wd, timeout=BUILD_TIMEOUT_S):
    for d in ("cache", "gopath"):
        os.makedirs(os.path.join(GO_CACHE, d), exist_ok=True)
    return subprocess.run([go_bin()] + args, capture_output=True, text=True, timeout=timeout, cwd=wd,
                          env=go_env())


def clean(text, wd):
    return text.replace(wd + os.sep, "").replace(wd, ".")


def headlines(stderr):
    keep = [ln for ln in stderr.splitlines() if "bench_main.go" not in ln or "undefined" in ln
            or "cannot use" in ln or "not enough" in ln or "too many" in ln or "assignment mismatch" in ln]
    return "\n".join(dict.fromkeys(keep))


def evaluate(task, solution_path):
    with open(solution_path, encoding="utf-8") as f:
        src = f.read()
    total = len(task["examples"])
    result = {"task": task["id"], "ok": False, "passed": 0, "failed": total, "total": total,
              "check_errors": [], "failures": []}
    result["check_errors"].extend(common.forbidden_errors(task, src))
    for imp in (task.get("forbidden") or {}).get("imports", []):
        if re.search(r'"' + re.escape(imp) + r'"', src):
            result["check_errors"].append(f"static: the solution must not import `{imp}`")
    wd = common.workdir("go-")
    try:
        for name, content in task.get("files", {}).items():
            with open(os.path.join(wd, name), "w", encoding="utf-8") as f:
                f.write(content)
        chk = os.path.join(wd, "check")
        os.makedirs(chk)
        with open(os.path.join(chk, "solution.go"), "w", encoding="utf-8") as f:
            f.write(src)
        with open(os.path.join(chk, "stub_main.go"), "w", encoding="utf-8") as f:
            f.write("package main\n\nfunc main() {}\n")
        try:
            p = go(["build", "-o", os.path.join(chk, "stub"), "solution.go", "stub_main.go"], chk)
            if p.returncode != 0:
                result["check_errors"].append("go build:\n" + clean(p.stderr.strip(), chk)[-4000:])
                return result
        except subprocess.TimeoutExpired:
            result["check_errors"].append(f"go build: timed out after {BUILD_TIMEOUT_S}s")
            return result
        bdir = os.path.join(wd, "build")
        os.makedirs(bdir)
        with open(os.path.join(bdir, "solution.go"), "w", encoding="utf-8") as f:
            f.write(src)
        with open(os.path.join(bdir, "bench_main.go"), "w", encoding="utf-8") as f:
            f.write(harness(task, wd))
        exe = os.path.join(wd, "bench")
        try:
            p = go(["build", "-o", exe, "solution.go", "bench_main.go"], bdir)
            if p.returncode != 0:
                sigs = "\n".join("    " + s for s in task["signatures"])
                result["check_errors"].append(
                    "static: the hidden tests could not call the required functions; they must have "
                    f"exactly these signatures:\n{sigs}\ngo build reports:\n" + clean(headlines(p.stderr), bdir)[-3000:])
                return result
        except subprocess.TimeoutExpired:
            result["check_errors"].append(f"go build: timed out after {BUILD_TIMEOUT_S}s")
            return result
        env = dict(os.environ)
        env.update(task.get("env", {}))
        try:
            proc = subprocess.run([exe], capture_output=True, text=True, timeout=TIMEOUT_S, env=env, cwd=wd)
            got = {}
            for m in re.finditer(r"^__BENCH (\d+) (ok|fail (.*))$", proc.stdout, re.M):
                got.setdefault(int(m.group(1)), None if m.group(2) == "ok" else m.group(3))
            passed = {k for k, v in got.items() if v is None}
            result["passed"], result["failed"] = len(passed), total - len(passed)
            for k, ex in enumerate(task["examples"], 1):
                if k not in passed:
                    result["failures"].append({"example": k, "call": ex["display"][:300],
                                               "got": got.get(k, "not run")})
            if result["passed"] < total:
                err = proc.stderr.strip()
                if proc.returncode < 0:
                    err += f"\n(the test process was killed by signal {-proc.returncode})"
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
