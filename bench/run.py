#!/usr/bin/env python3
"""DricsBench runner: score one candidate solution against one task.

Usage:
    python3 -I bench/run.py <task-id> <solution.drc> [--drics PATH] [--keep]
    python3 -I bench/run.py --prompt <task-id>     print the prompt to give a model

<task-id> is "001", "001-sum-evens" or a path to a task JSON file.

Prints one JSON object:
    {"task", "ok", "passed", "failed", "total", "check_errors", "failures"}

A task is solved ("ok": true) only when every example passes and there are no
check errors (from `drics check` or from the static rules below).

Static rules checked by this script:
  - the function named in the task exists, with the task's parameter types and return type;
  - must_be_pure: the function has no `uses` clause;
  - required_uses: the function's `uses` clause names exactly these effects (a lowercase
    name is an effect variable, as in `uses e`; tests do not declare it);
  - contracts: the function has each listed clause (`requires`, `ensures`);
  - forbidden_methods: the solution never calls these built-in methods (e.g. `sort`).

Tier-2 additions (absent from tier-1 tasks, which behave exactly as before):
  - "also": more functions the solution must define, each {name, params, returns} with its own
    must_be_pure / required_uses / contracts. An example with "call": NAME tests that function;
    its test declares that function's effects.
  - an example with "fails_with": "R001" passes only if the call stops the program with a broken
    `requires` of the called function itself (the function's own precondition must reject it).
    Each such example runs in its own `drics test` process.

The Drics binary is taken from --drics (or its old name --dric), else the DRICS environment variable, else
<drics repo>/target/release/drics. Only the Python standard library is used.
"""

import json
import os
import re
import subprocess
import sys
import tempfile

BENCH = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(BENCH)
TASKS = os.path.join(BENCH, "tasks")
TIMEOUT_S = 60
TEST_PREFIX = "dricsbench example "
SHOWN_EXAMPLES = 3  # examples shown in the prompt; all are tested


def default_drics():
    return os.environ.get("DRICS") or os.path.join(REPO, "target", "release", "drics")


def find_task(task_id):
    if task_id.endswith(".json") and os.path.isfile(task_id):
        path = task_id
    else:
        matches = sorted(
            f for f in os.listdir(TASKS)
            if f.endswith(".json") and (f[:-5] == task_id or f.split("-", 1)[0] == task_id)
        )
        if len(matches) != 1:
            raise SystemExit(f"error: task {task_id!r} matched {len(matches)} files in {TASKS}")
        path = os.path.join(TASKS, matches[0])
    with open(path, encoding="utf-8") as f:
        return json.load(f)


# ---------------------------------------------------------------- source scanning

def strip_comments_and_strings(src):
    """Blank out // comments and the contents of string literals, keeping offsets."""
    out = []
    i, n = 0, len(src)
    while i < n:
        c = src[i]
        if c == "/" and src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
        elif c == '"':
            out.append('"')
            i += 1
            while i < n and src[i] != '"':
                if src[i] == "\\" and i + 1 < n:
                    out.append("  ")
                    i += 2
                    continue
                out.append("\n" if src[i] == "\n" else " ")
                i += 1
            if i < n:
                out.append('"')
                i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def skip_ws(s, i):
    while i < len(s) and s[i].isspace():
        i += 1
    return i


def read_balanced(s, i, open_c, close_c):
    """s[i] == open_c; return index just past the matching close_c."""
    depth = 0
    while i < len(s):
        if s[i] == open_c:
            depth += 1
        elif s[i] == close_c:
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return -1


def read_type(s, i):
    m = re.compile(r"[A-Za-z_][A-Za-z0-9_]*").match(s, i)
    if not m:
        return None, i
    j = m.end()
    k = skip_ws(s, j)
    if k < len(s) and s[k] == "<":
        end = read_balanced(s, k, "<", ">")
        if end < 0:
            return None, i
        j = end
    return s[i:j], j


def norm_type(t):
    # Drop whitespace, except one space between two words (`Int uses e`).
    t = re.sub(r"\s+", " ", (t or "").strip())
    return re.sub(r" (?![A-Za-z0-9_])|(?<![A-Za-z0-9_]) ", "", t)


def split_top(s):
    parts, depth, cur = [], 0, []
    for k, c in enumerate(s):
        if c in "<([":
            depth += 1
        elif c == ">" and k > 0 and s[k - 1] == "-":
            pass  # the arrow of a function type, `Fn(A) -> R`
        elif c in ">)]":
            depth -= 1
        if c == "," and depth == 0:
            parts.append("".join(cur))
            cur = []
        else:
            cur.append(c)
    if "".join(cur).strip():
        parts.append("".join(cur))
    return [p.strip() for p in parts if p.strip()]


def parse_header(src, name):
    """Return {params: [(name, type)], returns, uses: [..], clauses: set} or None."""
    s = strip_comments_and_strings(src)
    m = re.search(r"(?m)^\s*fn\s+" + re.escape(name) + r"\s*\(", s)
    if not m:
        return None
    open_i = m.end() - 1
    close_i = read_balanced(s, open_i, "(", ")")
    if close_i < 0:
        return None
    params = []
    for p in split_top(s[open_i + 1:close_i - 1]):
        pname, _, ptype = p.partition(":")
        params.append((pname.strip(), norm_type(ptype)))
    i = skip_ws(s, close_i)
    returns = "Unit"
    if s.startswith("->", i):
        t, i = read_type(s, skip_ws(s, i + 2))
        returns = norm_type(t)
    i = skip_ws(s, i)
    uses = []
    if re.compile(r"uses\b").match(s, i):
        i += 4
        while True:
            i = skip_ws(s, i)
            mm = re.compile(r"[A-Za-z_][A-Za-z0-9_]*").match(s, i)
            if not mm:
                break
            uses.append(mm.group(0))
            i = skip_ws(s, mm.end())
            if i < len(s) and s[i] == ",":
                i += 1
                continue
            break
    # Contract clauses: scan until the body's `{`. A `{` that belongs to a
    # `match` inside a clause is skipped by tracking pending `match` keywords.
    clauses = set()
    depth, pending_match = 0, 0
    while i < len(s):
        mm = re.compile(r"[A-Za-z_][A-Za-z0-9_]*").match(s, i)
        if mm:
            word = mm.group(0)
            if depth == 0 and word in ("requires", "ensures"):
                clauses.add(word)
            if word == "match":
                pending_match += 1
            i = mm.end()
            continue
        c = s[i]
        if c == "{":
            if depth == 0 and pending_match == 0:
                break
            if pending_match:
                pending_match -= 1
            depth += 1
        elif c == "}":
            depth -= 1
        elif c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        i += 1
    return {"params": params, "returns": returns, "uses": uses, "clauses": clauses}


def function_specs(task):
    """The task's function, with the task-level rules, then every function in "also"."""
    main = dict(task["function"])
    for key in ("must_be_pure", "required_uses", "contracts"):
        if key in task:
            main[key] = task[key]
    return [main] + list(task.get("also", []))


def spec_for(task, name):
    for spec in function_specs(task):
        if spec["name"] == name:
            return spec
    raise SystemExit(f"error: task {task['id']} has an example calling unknown function {name!r}")


def static_errors(task, src):
    errs = []
    for fn in function_specs(task):
        errs.extend(signature_errors(fn, src))
    code = strip_comments_and_strings(src)
    for method in task.get("forbidden_methods", []):
        if re.search(r"\.\s*" + re.escape(method) + r"\s*\(", code):
            errs.append(f"static: the solution must not call the built-in `{method}` method")
    return errs


def signature_errors(fn, src):
    task = fn  # the rules live on the spec itself (see function_specs)
    errs = []
    h = parse_header(src, fn["name"])
    if h is None:
        return [f"static: no function named `{fn['name']}` was found"]
    want = [norm_type(p["type"]) for p in fn["params"]]
    got = [t for _, t in h["params"]]
    if want != got:
        errs.append(f"static: `{fn['name']}` must take parameters of types ({', '.join(want)}), "
                    f"found ({', '.join(got)})")
    if norm_type(fn["returns"]) != h["returns"]:
        errs.append(f"static: `{fn['name']}` must return {fn['returns']}, found {h['returns']}")
    if task.get("must_be_pure") and h["uses"]:
        errs.append(f"static: `{fn['name']}` must be pure, but declares `uses {', '.join(h['uses'])}`")
    req = task.get("required_uses")
    if req is not None and not task.get("must_be_pure") and sorted(req) != sorted(h["uses"]):
        errs.append(f"static: `{fn['name']}` must declare exactly `uses {', '.join(req)}`, "
                    f"found `uses {', '.join(h['uses']) or '(none)'}`")
    for clause in task.get("contracts", []):
        if clause not in h["clauses"]:
            errs.append(f"static: `{fn['name']}` must have a `{clause}` clause")
    return errs


# ---------------------------------------------------------------- running

def drics_str_escape(text):
    return text.replace("\\", "\\\\").replace('"', '\\"').replace("$", "\\$")


def subst(text, workdir):
    # `$DIR` in an example becomes the task's scratch folder (already inside a Drics string).
    return text.replace("$DIR", drics_str_escape(workdir))


def is_effect_var(name):
    # Effect names are capitalized (Io, File); effect variables are lowercase (`uses e`).
    return name[:1].islower()


def example_test(task, k, ex, workdir):
    spec = spec_for(task, ex.get("call", task["function"]["name"]))
    fn = spec["name"]
    spec_uses = [] if spec.get("must_be_pure") else (spec.get("required_uses") or [])
    # An example may name its own effects, e.g. one that passes an effectful
    # function value to a function with an effect variable.
    uses = ex.get("uses", [u for u in spec_uses if not is_effect_var(u)])
    uses_clause = f" uses {', '.join(uses)}" if uses else ""
    args = ", ".join(subst(a, workdir) for a in ex["args"])
    if "fails_with" in ex:
        # Reaching `expect false` means the call returned: the contract did not stop it.
        return (f'test "{TEST_PREFIX}{k}"{uses_clause} {{\n'
                f"    let returned = {fn}({args})\n    expect false\n}}\n")
    expected = subst(ex["expected"], workdir)
    return (f'test "{TEST_PREFIX}{k}"{uses_clause} {{\n'
            f"    expect {fn}({args}) == {expected}\n}}\n")


GENERATED = "\n// ---- generated by DricsBench ----\n\n"


def generate_tests(task, workdir):
    blocks = [example_test(task, k, ex, workdir)
              for k, ex in enumerate(task["examples"], 1) if "fails_with" not in ex]
    return GENERATED + "\n".join(blocks)


def contract_failure_passes(task, k, ex, src, drics, env, workdir):
    """Runs one "fails_with" example alone; True if the call broke the function's own requires."""
    fn = ex.get("call", task["function"]["name"])
    path = os.path.join(workdir, f"bench-contract-{k}.drc")
    with open(path, "w", encoding="utf-8") as f:
        f.write(src.rstrip() + "\n" + GENERATED + example_test(task, k, ex, workdir))
    proc = run_drics(drics, ["test", path], env, workdir)
    code = ex["fails_with"]
    word = {"R001": "requires", "R002": "ensures"}.get(code, "")
    marker = f"error[{code}]: contract broken: `{fn}` {word}" if word else f"error[{code}]"
    failed = re.search(r"^test " + re.escape(TEST_PREFIX) + str(k) + r" \.\.\. FAILED$",
                       proc.stdout, re.M)
    return bool(failed) and marker in proc.stderr


_VERBOSE_FLAG = {}


def _wants_verbose(drics):
    """From 0.9.1 `drics test` prints only failures by default; this grader counts the
    `test ... ok` lines, so it asks for every line with --verbose. Older binaries print
    them anyway and reject the flag, so the version decides."""
    if drics not in _VERBOSE_FLAG:
        ok = False
        try:
            out = subprocess.run([drics, "--version"], capture_output=True, text=True,
                                 timeout=TIMEOUT_S).stdout
            m = re.search(r"(\d+)\.(\d+)\.(\d+)", out)
            ok = bool(m) and tuple(int(x) for x in m.groups()) >= (0, 9, 1)
        except (OSError, subprocess.SubprocessError):
            ok = False
        _VERBOSE_FLAG[drics] = ok
    return _VERBOSE_FLAG[drics]


def run_drics(drics, args, env, cwd):
    if args and args[0] == "test" and _wants_verbose(drics):
        args = args + ["--verbose"]
    return subprocess.run([drics] + args, capture_output=True, text=True,
                          timeout=TIMEOUT_S, env=env, cwd=cwd)


def evaluate(task, solution_path, drics, keep=False):
    with open(solution_path, encoding="utf-8") as f:
        src = f.read()
    total = len(task["examples"])
    result = {"task": task["id"], "ok": False, "passed": 0, "failed": total, "total": total,
              "check_errors": [], "failures": []}
    if not os.path.isfile(drics):
        raise SystemExit(f"error: Drics binary not found at {drics}; pass --drics or set DRICS")

    result["check_errors"].extend(static_errors(task, src))

    workdir = tempfile.mkdtemp(prefix="dricsbench-")
    try:
        for name, content in task.get("files", {}).items():
            with open(os.path.join(workdir, name), "w", encoding="utf-8") as f:
                f.write(content)
        env = dict(os.environ)
        env.update(task.get("env", {}))

        sol = os.path.join(workdir, "solution.drc")
        with open(sol, "w", encoding="utf-8") as f:
            f.write(src)
        try:
            chk = run_drics(drics, ["check", sol, "--json"], env, workdir)
            diags = json.loads(chk.stdout or '{"diagnostics": []}')["diagnostics"]
            for d in diags:
                if d.get("severity") == "error":
                    result["check_errors"].append(
                        f"{d.get('code')} line {d.get('line')}: {d.get('message')}")
        except (ValueError, KeyError):
            result["check_errors"].append("drics check: unreadable output: " + chk.stdout[:200])
        except subprocess.TimeoutExpired:
            result["check_errors"].append("drics check: timed out")

        full = os.path.join(workdir, "bench.drc")
        with open(full, "w", encoding="utf-8") as f:
            f.write(src.rstrip() + "\n" + generate_tests(task, workdir))
        try:
            proc = run_drics(drics, ["test", full], env, workdir)
            out = proc.stdout
            passed = set(int(k) for k in re.findall(
                r"^test " + re.escape(TEST_PREFIX) + r"(\d+) \.\.\. ok$", out, re.M))
            for k, ex in enumerate(task["examples"], 1):
                if "fails_with" in ex and contract_failure_passes(
                        task, k, ex, src, drics, env, workdir):
                    passed.add(k)
            result["passed"] = len(passed)
            result["failed"] = total - len(passed)
            for k in range(1, total + 1):
                if k not in passed:
                    ex = task["examples"][k - 1]
                    result["failures"].append({
                        "example": k,
                        "call": f"{ex.get('call', task['function']['name'])}"
                                f"({', '.join(ex['args'])})",
                        "expected": ex.get("expected", f"stops with {ex.get('fails_with')}"),
                    })
            if result["passed"] < total and proc.stderr.strip():
                result["stderr"] = proc.stderr.strip()[-2000:]
        except subprocess.TimeoutExpired:
            result["check_errors"].append(f"drics test: timed out after {TIMEOUT_S}s")
    finally:
        if keep:
            result["workdir"] = workdir
        else:
            for root, dirs, files in os.walk(workdir, topdown=False):
                for name in files:
                    os.remove(os.path.join(root, name))
                for name in dirs:
                    os.rmdir(os.path.join(root, name))
            os.rmdir(workdir)

    result["ok"] = (result["passed"] == total and total > 0 and not result["check_errors"])
    return result


PROMPT_TEMPLATE = """You are writing code in Drics, a new programming language. Its complete reference
is the README below. Use only features it describes.

<drics-readme>
{readme}
</drics-readme>

Task {id}: {title}

Write a Drics function with exactly this signature:

    fn {name}({params}) -> {returns}{uses}

{description}

Some examples (the hidden tests include these and more edge cases):
{examples}

Reply with one complete Drics source file containing the function{types_note} and any helper
functions it needs. Do not include a `main` function. You may include `test` blocks.
"""


def signature_line(spec):
    params = ", ".join(f"{p['name']}: {p['type']}" for p in spec["params"])
    req = [] if spec.get("must_be_pure") else (spec.get("required_uses") or [])
    uses = f" uses {', '.join(req)}" if req else ""
    return f"fn {spec['name']}({params}) -> {spec['returns']}{uses}"


def example_line(task, ex):
    name = ex.get("call", task["function"]["name"])
    call = f"{name}({', '.join(ex['args'])})"
    if "fails_with" in ex:
        word = {"R001": "requires", "R002": "ensures"}.get(ex["fails_with"], "a contract")
        return f"    {call}  // stops the program: {ex['fails_with']}, `{name}` {word} broken"
    return f"    {call} == {ex['expected']}"


def language_reference():
    """The language reference a Drics prompt carries: until December 25, 2026 the README held the
    whole language; now the guide does, and the README keeps the table of every diagnostic, so
    the prompt is the guide followed by that table, as the README was. A harness that points REPO at
    a frozen snapshot of one guide (bench/guide/run_guide.py's guide-prompt/README.md) gets that file
    whole, as before."""
    lang = os.path.join(REPO, "docs", "guide", "language.md")
    if not os.path.exists(lang):
        with open(os.path.join(REPO, "README.md"), encoding="utf-8") as f:
            return f.read().strip()
    with open(lang, encoding="utf-8") as f:
        guide = f.read().strip()
    with open(os.path.join(REPO, "README.md"), encoding="utf-8") as f:
        readme = f.read()
    start = readme.find("## Diagnostics")
    end = readme.find("\n## ", start + 1)
    diags = readme[start:end if end >= 0 else len(readme)]
    diags = diags.replace("<details>\n<summary>Show all diagnostic codes</summary>\n", "")
    diags = diags.replace("</details>", "")
    return (guide + "\n\n" + diags.strip()).strip()


def build_prompt_tier2(task):
    """Tier 2 prompts also show the extra functions, contract examples and test files."""
    readme = language_reference()
    specs = function_specs(task)
    sigs = "\n".join("    " + signature_line(s) for s in specs)
    which = "function" if len(specs) == 1 else "functions"
    header = ("Write a Drics function with exactly this signature:" if len(specs) == 1
              else "Write Drics functions with exactly these signatures:")
    examples = "\n".join(example_line(task, e) for e in task["examples"][:SHOWN_EXAMPLES])
    files = ""
    if task.get("files"):
        some = " (among others)" if "shown_files" in task else ""
        files = ("\n\nThe tests run with these files" + some + " in a scratch folder; `$DIR` in an "
                 "example stands for that folder's path:\n" + "\n".join(
                     f"\n$DIR/{n}:\n```\n{c}```" if c.endswith("\n") else
                     f"\n$DIR/{n}:\n```\n{c}\n```" for n, c in sorted(task["files"].items())
                     if n in task.get("shown_files", task["files"])))
    env = ""
    if task.get("env"):
        env = "\n\nThe tests run with these environment variables set: " + ", ".join(
            f"{k}={v}" for k, v in sorted(task["env"].items())) + "."
    return PROMPT_TEMPLATE_TIER2.format(
        readme=readme, id=task["id"], title=task["title"], which=which, header=header, sigs=sigs,
        description=task["description"], examples=examples, files=files, env=env,
        types_note=", the types it declares" if task.get("types") else "")


PROMPT_TEMPLATE_TIER2 = """You are writing code in Drics, a new programming language. Its complete reference
is the README below. Use only features it describes.

<drics-readme>
{readme}
</drics-readme>

Task {id}: {title}

{header}

{sigs}

{description}

Some examples (the hidden tests include these and more edge cases, some with large inputs):
{examples}{files}{env}

Reply with one complete Drics source file containing the {which}{types_note} and any helper
functions needed. Do not include a `main` function. You may include `test` blocks.
"""


def build_prompt(task):
    if task.get("tier", 1) >= 2:
        return build_prompt_tier2(task)
    fn = task["function"]
    readme = language_reference()
    params = ", ".join(f"{p['name']}: {p['type']}" for p in fn["params"])
    req = [] if task.get("must_be_pure") else (task.get("required_uses") or [])
    uses = f" uses {', '.join(req)}" if req else ""
    examples = "\n".join(
        f"    {fn['name']}({', '.join(e['args'])}) == {e['expected']}"
        for e in task["examples"][:SHOWN_EXAMPLES] if "$DIR" not in "".join(e["args"]))
    if not examples:
        examples = "    (this task reads files prepared by the test harness; see the description)"
    return PROMPT_TEMPLATE.format(
        readme=readme, id=task["id"], title=task["title"], name=fn["name"], params=params,
        returns=fn["returns"], uses=uses, description=task["description"], examples=examples,
        types_note=", the types it declares" if task.get("types") else "")


def parse_cli(argv):
    drics, keep, pos = default_drics(), False, []
    i = 0
    while i < len(argv):
        a = argv[i]
        if a in ("--drics", "--dric"):  # --dric is the old name, kept for scripts
            drics = argv[i + 1]
            i += 2
            continue
        if a.startswith(("--drics=", "--dric=")):
            drics = a.split("=", 1)[1]
        elif a in ("--keep",):
            keep = True
        else:
            pos.append(a)
        i += 1
    return drics, keep, pos


def main():
    drics, keep, pos = parse_cli(sys.argv[1:])
    if len(pos) == 2 and pos[0] == "--prompt":
        print(build_prompt(find_task(pos[1])))
        return 0
    if len(pos) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    task = find_task(pos[0])
    res = evaluate(task, pos[1], os.path.abspath(drics), keep)
    print(json.dumps(res, indent=2))
    return 0 if res["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
