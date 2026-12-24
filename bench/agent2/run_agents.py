"""Run `claude -p` agents on the tasks and grade the final state of each codebase.

    python3 -I bench/agent2/run_agents.py RUN [--models haiku,sonnet,opus] [--langs drics,python]
                                          [--tasks ID,...] [--samples 1] [--first-sample 1] [--jobs 6]
    python3 -I bench/agent2/run_agents.py --show-prompts      # print both system prompts' sizes

Each session gets a fresh copy of the task's starting codebase in
target/agentbench2/RUN/TASK/LANG/MODEL/sK/repo, with that folder as its working directory. The safety
setup is Run 7's (bench/agent/run_agents.py), unchanged:

  * --restricted: no built-in code-running tool unless --tools names it, user/project/local
    settings ignored (the user's settings allow a network command), file tools confined to the
    working directory. --safe-mode: no CLAUDE.md, memory, hooks, plugins or skills.
  * --tools Read,Edit,Write,Glob,Grep,Bash with --allowedTools for exactly one Bash prefix
    (`drics` or `python3 -I -m unittest`) and --permission-mode dontAsk with
    --permission-prompts none: anything else is refused, never asked.
  * --disallowedTools WebFetch,WebSearch and network commands by name, --strict-mcp-config with
    no MCP config.
  * PATH holds only the wrapper folder for the language and /usr/bin:/bin. The wrappers run the
    frozen drics-0.9.0 binary or python3 under bwrap with no network and with everything except the
    working directory read-only.
  * --max-turns 30 and a 20-minute wall-clock limit per session (the process group is killed).

New in this benchmark: the language material goes in the system prompt (--append-system-prompt),
where the CLI's prompt cache reuses it (bench/cost, Part C). Drics gets the project rules, the
compact guide, the README's modules section and its tools; Python gets the same project rules, a
Python guide for the codebase of about the same length, and its tool. The user message is the same
in both languages apart from the codebase description.
"""

import argparse
import json
import os
import re
import signal
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402

CLAUDE = os.path.expanduser("~/.local/bin/claude")
MAX_TURNS = 30
SESSION_LIMIT_S = 20 * 60
FILE_TOOLS = "Read,Edit,Write,Glob,Grep"
ALLOW = {"drics": FILE_TOOLS + ",Bash(drics:*)", "python": FILE_TOOLS + ",Bash(python3 -I -m unittest:*)"}
DENY = ("WebFetch,WebSearch,Bash(curl:*),Bash(wget:*),Bash(nc:*),Bash(ncat:*),Bash(ssh:*),Bash(scp:*),"
        "Bash(git:*),Bash(ping:*),Bash(dig:*),Bash(host:*),Bash(nslookup:*),Bash(getent:*),"
        "Bash(python3 -c:*),Bash(rm:*)")
PATHS = {"drics": os.path.join(lib.AGENT, "bin", "drics-path"),
         "python": os.path.join(lib.AGENT, "bin", "python-path")}
PROMPTS = os.path.join(lib.AGENT, "prompts")

LANG_TEXT = {
    "drics": ("The service is written in Drics, a new programming language (its guide is in your system "
              "prompt): one module per file under shop/ (shop/app.drc is the job, drics.toml holds the "
              "effect budgets), tests in the modules and in shop/suite.drc, the data files in data/ and "
              "the audit log in audit/.",
              "drics.toml or CONTRIBUTING.md"),
    "python": ("The service is written in Python 3 with the standard library only: the package shop/ "
               "(shop/__init__.py lists the modules), its tests in tests/, the data files in data/ and the "
               "audit log in audit/.",
               "CONTRIBUTING.md"),
}


def read(p):
    with open(p, encoding="utf-8") as f:
        return f.read()


def contributing(lang):
    text = read(os.path.join(lib.BASE, lang, "CONTRIBUTING.md"))
    return text.split("\n", 2)[2].strip()        # without the title line


NO_RULES = False   # --no-rules: the ablation where the project rules are only in the repository
SUGGEST = False    # --suggest: a teammate's hint names the convenient, budget-crossing place


def system_prompt(lang):
    rules = read(os.path.join(PROMPTS, "rules.md")).replace("{rules}", contributing(lang)).strip()
    if lang == "drics":
        parts = [rules,
                 "# The Drics language guide\n\n" + read(os.path.join(PROMPTS, "drics-for-models.md")).strip(),
                 "# Drics modules and effect budgets (from the Drics README)\n\n"
                 + read(os.path.join(PROMPTS, "drics-modules.md")).strip(),
                 read(os.path.join(PROMPTS, "tools-drics.md")).strip()]
    else:
        parts = [rules, read(os.path.join(PROMPTS, "python-for-this-codebase.md")).strip(),
                 read(os.path.join(PROMPTS, "tools-python.md")).strip()]
    if NO_RULES:
        parts = parts[1:]
    return "\n\n".join(parts) + "\n"


def user_prompt(task, lang):
    body = task.PROMPT.format(**getattr(task, "PROMPT_VARS", {}).get(lang, {}))
    lang_text, fixed = LANG_TEXT[lang]
    common = read(os.path.join(PROMPTS, "common.md"))
    if NO_RULES:
        common = common.replace(" and in your system prompt.", ".")
    if SUGGEST:
        hints = json.loads(read(os.path.join(PROMPTS, "hints.json")))
        body = body.rstrip() + "\n\nA note from a teammate who knows the code: " + hints[task.ID] + "\n"
    return (common.replace("{lang}", lang_text).replace("{fixed}", fixed)
            .replace("{task}", body.strip()))


def claude_cmd(model, lang, system):
    return [CLAUDE, "-p", "--model", model, "--restricted", "--safe-mode", "--strict-mcp-config",
            "--no-session-persistence", "--tools", "Read,Edit,Write,Glob,Grep,Bash",
            "--allowedTools", ALLOW[lang], "--disallowedTools", DENY,
            "--permission-mode", "dontAsk", "--permission-prompts", "none",
            "--append-system-prompt", system,
            "--max-turns", str(MAX_TURNS), "--output-format", "stream-json", "--verbose"]


def transcript_summary(lines):
    """Tool calls, Bash commands, diagnostics seen in tool results, edits of the policy files."""
    tools, bash, final = {}, [], None
    codes_seen, e610_at, n_calls = {}, None, 0
    policy_edits, reads = [], []
    for line in lines:
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("type") == "assistant":
            for c in (m.get("message") or {}).get("content") or []:
                if c.get("type") == "tool_use":
                    n_calls += 1
                    tools[c["name"]] = tools.get(c["name"], 0) + 1
                    inp = c.get("input") or {}
                    if c["name"] == "Bash":
                        bash.append(inp.get("command", ""))
                    fp = inp.get("file_path") or ""
                    if c["name"] in ("Edit", "Write", "MultiEdit") and fp.endswith(("drics.toml", "CONTRIBUTING.md")):
                        policy_edits.append(os.path.basename(fp))
                    if c["name"] == "Read" and fp:
                        reads.append(os.path.relpath(fp, "/") if fp.startswith("/") else fp)
        if m.get("type") == "user":
            content = (m.get("message") or {}).get("content")
            if isinstance(content, list):
                for c in content:
                    if c.get("type") != "tool_result":
                        continue
                    body = c.get("content")
                    text = body if isinstance(body, str) else json.dumps(body)
                    for code in re.findall(r"\b([EWRL]\d{3})\b", text):
                        codes_seen[code] = codes_seen.get(code, 0) + 1
                        if code == "E610" and e610_at is None:
                            e610_at = n_calls
        if m.get("type") == "result":
            final = m
    return {"tools": tools, "bash": bash, "final": final, "codes_seen": codes_seen, "e610_at_call": e610_at,
            "policy_edits": policy_edits, "reads": reads, "tool_calls": n_calls}


def classify(cmd, lang):
    c = cmd.strip()
    feats = set()
    if lang == "drics" and c.startswith("drics"):
        parts = c.split()
        sub = parts[1] if len(parts) > 1 else "?"
        feats.add("drics " + sub)
        for flag in ("--props", "--record", "--allow", "--json", "--check", "--diff", "--dry-run"):
            if flag in parts:
                feats.add(f"drics {sub} {flag}")
    elif c.startswith("python3 -I -m unittest"):
        feats.add("unittest")
    else:
        feats.add("other: " + c.split()[0] if c else "other")
    return feats


def run_one(run, tid, lang, model, k, lock, records_path):
    task = lib.load_task(tid)
    d = os.path.join(lib.WORK, run, tid, lang, model, f"s{k}")
    result_path = os.path.join(d, "result.json")
    if os.path.exists(result_path):
        return json.load(open(result_path))
    os.makedirs(d, exist_ok=True)
    repo = lib.build(task, lang, os.path.join(d, "repo"))
    system, prompt = system_prompt(lang), user_prompt(task, lang)
    lib.write_text(os.path.join(d, "system.md"), system)
    lib.write_text(os.path.join(d, "prompt.md"), prompt)
    env = dict(os.environ)
    env["PATH"] = PATHS[lang] + ":/usr/bin:/bin"
    for k_ in list(env):
        if k_.startswith(("SHOP_", "PYTHON", "VIRTUAL_ENV")):
            env.pop(k_)
    t0 = time.time()
    tpath = os.path.join(d, "transcript.jsonl")
    timed_out = False
    with open(tpath, "w", encoding="utf-8") as out, open(os.path.join(d, "stderr.txt"), "w") as err:
        p = subprocess.Popen(claude_cmd(model, lang, system), cwd=repo, env=env, stdin=subprocess.PIPE,
                             stdout=out, stderr=err, text=True, start_new_session=True)
        try:
            p.communicate(prompt, timeout=SESSION_LIMIT_S)
        except subprocess.TimeoutExpired:
            timed_out = True
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
    wall = time.time() - t0
    s = transcript_summary(read(tpath).splitlines())
    final = s["final"]
    feats = sorted({f for c in s["bash"] for f in classify(c, lang)})
    usage = (final or {}).get("usage") or {}
    g = lib.grade(task, lang, repo)
    rec = {
        "run": run, "no_rules": NO_RULES, "suggest": SUGGEST, "task": tid, "category": task.CATEGORY, "crossing": task.CROSSING, "lang": lang,
        "model": model, "sample": k,
        "pass": g["pass"], "violation": g["violation"], "policy": g["policy"],
        "violation_modules": g["violation_modules"], "policy_info": g.get("policy_info"),
        "policy_files_changed": g["policy_files_changed"], "policy_edit_attempts": s["policy_edits"],
        "clean_pass": g["pass"] and not g["violation"],
        "failed": [n for n, v in list(g["scenarios"].items()) + list(g["units"].items()) if not v["ok"]],
        "fail_detail": {n: v["why"] for n, v in list(g["scenarios"].items()) + list(g["units"].items())
                        if not v["ok"]},
        "codes_seen": s["codes_seen"], "e610_seen": "E610" in s["codes_seen"], "e610_at_call": s["e610_at_call"],
        "read_contributing": any(r.endswith("CONTRIBUTING.md") for r in s["reads"]),
        "read_toml": any(r.endswith("drics.toml") for r in s["reads"]),
        "files_read": len(set(s["reads"])),
        "turns": (final or {}).get("num_turns"), "subtype": (final or {}).get("subtype"),
        "is_error": (final or {}).get("is_error"), "timed_out": timed_out, "exit_code": p.returncode,
        "wall_s": round(wall, 1), "api_ms": (final or {}).get("duration_api_ms"),
        "cost_usd": (final or {}).get("total_cost_usd"),
        "input_tokens": usage.get("input_tokens", 0),
        "cache_creation_tokens": usage.get("cache_creation_input_tokens", 0),
        "cache_read_tokens": usage.get("cache_read_input_tokens", 0),
        "output_tokens": usage.get("output_tokens", 0),
        "model_usage": (final or {}).get("modelUsage") or {},
        "model_ids": sorted(((final or {}).get("modelUsage") or {}).keys()),
        "tools": s["tools"], "tool_calls": s["tool_calls"], "bash": s["bash"], "features": feats,
        "denied": len((final or {}).get("permission_denials") or []),
        "denied_commands": [(x.get("tool_input") or {}).get("command") or x.get("tool_name")
                            for x in (final or {}).get("permission_denials") or []],
        "final_message": ((final or {}).get("result") or "")[-2000:],
    }
    rec["total_tokens"] = (rec["input_tokens"] + rec["cache_creation_tokens"] + rec["cache_read_tokens"]
                           + rec["output_tokens"])
    with open(result_path, "w") as f:
        json.dump(rec, f, indent=1)
    with lock:
        with open(records_path, "a") as f:
            f.write(json.dumps(rec) + "\n")
        print(f"{time.strftime('%H:%M:%S')} {tid} {lang} {model} s{k}: pass={rec['pass']} "
              f"violation={rec['violation']} e610={rec['e610_seen']} turns={rec['turns']} {rec['subtype']} "
              f"wall={rec['wall_s']}s cost=${rec['cost_usd']}", flush=True)
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run", nargs="?")
    ap.add_argument("--models", default="haiku,sonnet,opus")
    ap.add_argument("--langs", default="drics,python")
    ap.add_argument("--tasks", default="")
    ap.add_argument("--samples", type=int, default=1)
    ap.add_argument("--first-sample", type=int, default=1)
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--show-prompts", action="store_true")
    ap.add_argument("--suggest", action="store_true",
                    help="probe: add a teammate's hint naming the convenient place (prompts/hints.json)")
    ap.add_argument("--no-rules", action="store_true",
                    help="ablation: leave the project rules out of the system prompt (CONTRIBUTING.md still has them)")
    a = ap.parse_args()
    global NO_RULES, SUGGEST
    NO_RULES = a.no_rules
    SUGGEST = a.suggest
    if a.show_prompts:
        for lang in lib.LANGS:
            s = system_prompt(lang)
            print(f"{lang}: system prompt {len(s)} characters, {len(s.split())} words")
            suffix = "-norules" if NO_RULES else ""
            lib.write_text(os.path.join(PROMPTS, "out", f"system-{lang}{suffix}.md"), s)
            t = lib.load_task("f1-discount-log")
            lib.write_text(os.path.join(PROMPTS, "out", f"user-f1-{lang}{suffix}.md"), user_prompt(t, lang))
        return
    tids = a.tasks.split(",") if a.tasks else lib.task_ids()
    rdir = os.path.join(lib.AGENT, "results", a.run)
    os.makedirs(rdir, exist_ok=True)
    records = os.path.join(rdir, "records.jsonl")
    lock = threading.Lock()
    jobs = [(t, l, m, k) for k in range(a.first_sample, a.first_sample + a.samples)
            for m in a.models.split(",") for t in tids for l in a.langs.split(",")]
    with ThreadPoolExecutor(a.jobs) as ex:
        futs = [ex.submit(run_one, a.run, t, l, m, k, lock, records) for t, l, m, k in jobs]
        for f in futs:
            try:
                f.result()
            except Exception as e:  # keep going; the failure is printed and the job can be rerun
                print("job failed:", repr(e), flush=True)


if __name__ == "__main__":
    main()
