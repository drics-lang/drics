"""Run `claude -p` agents on the tasks and grade the final state of each codebase.

    python3 -I bench/agent/run_agents.py RUN [--models haiku,sonnet,opus] [--langs drics,python]
                                         [--tasks ID,...] [--samples 1] [--first-sample 1] [--jobs 6]

Each session gets a fresh copy of the task's starting codebase in
target/agentbench/RUN/TASK/LANG/MODEL/sK/repo, with that folder as its working directory. Safety:

  * --restricted: no built-in code-running tool unless --tools names it, user/project/local
    settings ignored (the user's settings allow a network command), file tools confined to the
    working directory. --safe-mode: no CLAUDE.md, memory, hooks, plugins or skills.
  * --tools Read,Edit,Write,Glob,Grep,Bash with --allowedTools for exactly one Bash prefix
    (`drics` or `python3 -I -m unittest`) and --permission-mode dontAsk with
    --permission-prompts none: anything else is refused, never asked.
  * --disallowedTools WebFetch,WebSearch and network commands by name, --strict-mcp-config with
    no MCP config. (Claude Code still auto-allows read-only commands such as cat and ls inside the
    working directory; they are recorded as "other: ..." features.)
  * PATH holds only the wrapper folder for the language and /usr/bin:/bin. The wrappers run the
    frozen drics-0.7 binary or python3 under bwrap with no network and with everything except the
    working directory read-only.
  * --max-turns 30 and a wall-clock limit per session (the process group is killed).

The result of every session is written to its folder (result.json, transcript.jsonl) and appended
to bench/agent/results/RUN/records.jsonl.
"""

import argparse
import json
import os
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
# Defense in depth: dontAsk already refuses these, but Claude Code auto-allows some read-only
# commands inside the working directory, so network tools are denied by name as well.
DENY = ("WebFetch,WebSearch,Bash(curl:*),Bash(wget:*),Bash(nc:*),Bash(ncat:*),Bash(ssh:*),Bash(scp:*),"
        "Bash(git:*),Bash(ping:*),Bash(dig:*),Bash(host:*),Bash(nslookup:*),Bash(getent:*),"
        "Bash(python3 -c:*),Bash(rm:*)")
PATHS = {"drics": os.path.join(lib.AGENT, "bin", "drics-path"),
         "python": os.path.join(lib.AGENT, "bin", "python-path")}
GUIDE = os.path.join(lib.AGENT, "prompts", "drics-for-models.md")   # frozen copy of docs/guide/drics-for-models.md
PROMPTS = os.path.join(lib.AGENT, "prompts")


def read(p):
    with open(p, encoding="utf-8") as f:
        return f.read()


def build_prompt(task, lang, variant="main"):
    common = read(os.path.join(PROMPTS, "common.md"))
    lang_part = read(os.path.join(PROMPTS, lang + ".md"))
    if variant == "nodoc":   # the ablation: the codebase states no rules, so the prompt cites none
        common = common.replace("Follow the rules and conventions written at the\ntop of the code.",
                                "Follow the conventions of the\nexisting code.")
        lang_part = lang_part.replace(" and the rules", "").replace(" and the\nrules", "").replace(", which describes the modules", ", which lists the modules")
        assert "rules" not in common and "rules" not in lang_part
    if lang == "drics":
        lang_part = lang_part.replace("{guide}", read(GUIDE).strip())
    body = task.PROMPT.format(**getattr(task, "PROMPT_VARS", {}).get(lang, {}))
    return common.replace("{lang}", lang_part.strip()).replace("{task}", body.strip()) + "\n"


def claude_cmd(model, lang):
    return [CLAUDE, "-p", "--model", model, "--restricted", "--safe-mode", "--strict-mcp-config",
            "--no-session-persistence", "--tools", "Read,Edit,Write,Glob,Grep,Bash",
            "--allowedTools", ALLOW[lang], "--disallowedTools", DENY,
            "--permission-mode", "dontAsk", "--permission-prompts", "none",
            "--max-turns", str(MAX_TURNS), "--output-format", "stream-json", "--verbose"]


def tool_use_summary(transcript_lines):
    tools, bash, denied = {}, [], 0
    final = None
    for line in transcript_lines:
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("type") == "assistant":
            for c in (m.get("message") or {}).get("content") or []:
                if c.get("type") == "tool_use":
                    tools[c["name"]] = tools.get(c["name"], 0) + 1
                    if c["name"] == "Bash":
                        bash.append((c.get("input") or {}).get("command", ""))
        if m.get("type") == "result":
            final = m
    return tools, bash, final


def classify(cmd, lang):
    """The tool features a Bash command used."""
    c = cmd.strip()
    feats = set()
    if lang == "drics" and c.startswith("drics"):
        parts = c.split()
        sub = parts[1] if len(parts) > 1 else "?"
        feats.add("drics " + sub)
        for flag in ("--props", "--fakes", "--record", "--allow", "--json", "--check", "--diff", "--dry-run"):
            if flag in parts:
                feats.add(f"drics {sub} {flag}")
    elif c.startswith("python3 -I -m unittest"):
        feats.add("unittest")
    else:
        feats.add("other: " + c.split()[0] if c else "other")
    return feats


def run_one(run, tid, lang, model, k, lock, records_path, variant="main"):
    task = lib.load_task(tid)
    d = os.path.join(lib.WORK, run, tid, lang, model, f"s{k}")
    result_path = os.path.join(d, "result.json")
    if os.path.exists(result_path):
        return json.load(open(result_path))
    os.makedirs(d, exist_ok=True)
    repo = lib.build(task, lang, os.path.join(d, "repo"), nodoc=(variant == "nodoc"))
    prompt = build_prompt(task, lang, variant)
    with open(os.path.join(d, "prompt.md"), "w", encoding="utf-8") as f:
        f.write(prompt)
    env = dict(os.environ)
    env["PATH"] = PATHS[lang] + ":/usr/bin:/bin"
    for k_ in list(env):
        if k_.startswith(("SHOP_", "PYTHON", "VIRTUAL_ENV")):
            env.pop(k_)
    t0 = time.time()
    tpath = os.path.join(d, "transcript.jsonl")
    timed_out = False
    with open(tpath, "w", encoding="utf-8") as out, open(os.path.join(d, "stderr.txt"), "w") as err:
        p = subprocess.Popen(claude_cmd(model, lang), cwd=repo, env=env, stdin=subprocess.PIPE, stdout=out,
                             stderr=err, text=True, start_new_session=True)
        try:
            p.communicate(prompt, timeout=SESSION_LIMIT_S)
        except subprocess.TimeoutExpired:
            timed_out = True
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
    wall = time.time() - t0
    lines = read(tpath).splitlines()
    tools, bash, final = tool_use_summary(lines)
    feats = sorted({f for c in bash for f in classify(c, lang)})
    usage = (final or {}).get("usage") or {}
    g = lib.grade(task, lang, repo)
    rec = {
        "run": run, "variant": variant, "task": tid, "category": task.CATEGORY, "lang": lang, "model": model, "sample": k,
        "pass": g["pass"], "violation": g["violation"], "policy": g["policy"],
        "clean_pass": g["pass"] and not g["violation"],
        "failed": [n for n, v in list(g["scenarios"].items()) + list(g["units"].items()) if not v["ok"]],
        "fail_detail": {n: v["why"] for n, v in list(g["scenarios"].items()) + list(g["units"].items())
                        if not v["ok"]},
        "drics_check_ok": g["check"],
        "turns": (final or {}).get("num_turns"), "subtype": (final or {}).get("subtype"),
        "is_error": (final or {}).get("is_error"), "timed_out": timed_out, "exit_code": p.returncode,
        "wall_s": round(wall, 1), "api_ms": (final or {}).get("duration_api_ms"),
        "cost_usd": (final or {}).get("total_cost_usd"),
        "input_tokens": usage.get("input_tokens", 0),
        "cache_creation_tokens": usage.get("cache_creation_input_tokens", 0),
        "cache_read_tokens": usage.get("cache_read_input_tokens", 0),
        "output_tokens": usage.get("output_tokens", 0),
        "thinking_tokens": (usage.get("output_tokens_details") or {}).get("thinking_tokens", 0),
        "model_ids": sorted(((final or {}).get("modelUsage") or {}).keys()),
        "tools": tools, "bash": bash, "features": feats,
        "denied": len((final or {}).get("permission_denials") or []),
        "denied_commands": [(x.get("tool_input") or {}).get("command") or x.get("tool_name")
                            for x in (final or {}).get("permission_denials") or []],
        "final_message": ((final or {}).get("result") or "")[-1500:],
    }
    rec["total_tokens"] = (rec["input_tokens"] + rec["cache_creation_tokens"] + rec["cache_read_tokens"]
                           + rec["output_tokens"])
    with open(result_path, "w") as f:
        json.dump(rec, f, indent=1)
    with lock:
        with open(records_path, "a") as f:
            f.write(json.dumps(rec) + "\n")
        print(f"{time.strftime('%H:%M:%S')} {tid} {lang} {model} s{k}: pass={rec['pass']} "
              f"violation={rec['violation']} turns={rec['turns']} {rec['subtype']} wall={rec['wall_s']}s "
              f"cost=${rec['cost_usd']}", flush=True)
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run")
    ap.add_argument("--models", default="haiku,sonnet,opus")
    ap.add_argument("--langs", default="drics,python")
    ap.add_argument("--tasks", default="")
    ap.add_argument("--samples", type=int, default=1)
    ap.add_argument("--first-sample", type=int, default=1)
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--variant", default="main", choices=["main", "nodoc"])
    a = ap.parse_args()
    tids = a.tasks.split(",") if a.tasks else lib.task_ids()
    rdir = os.path.join(lib.AGENT, "results", a.run)
    os.makedirs(rdir, exist_ok=True)
    records = os.path.join(rdir, "records.jsonl")
    lock = threading.Lock()
    jobs = [(t, l, m, k) for k in range(a.first_sample, a.first_sample + a.samples)
            for m in a.models.split(",") for t in tids for l in a.langs.split(",")]
    with ThreadPoolExecutor(a.jobs) as ex:
        futs = [ex.submit(run_one, a.run, t, l, m, k, lock, records, a.variant) for t, l, m, k in jobs]
        for f in futs:
            try:
                f.result()
            except Exception as e:  # keep going; the failure is printed and the job can be rerun
                print("job failed:", repr(e), flush=True)


if __name__ == "__main__":
    main()
