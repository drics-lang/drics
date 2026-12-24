"""Shared parts of the Rust and TypeScript graders: tasks, prompts and the forbidden-call scan.

The prompts follow bench/xlang/pygrade.py's templates line for line, with the language's name and
its own closing instructions."""

import json
import os
import re

MULTI = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(MULTI))
TMP = os.path.join(REPO, "target", "multi", "tmp")
SHOWN_EXAMPLES = 3


def find_task(folder, task_id):
    d = os.path.join(MULTI, folder)
    matches = sorted(f for f in os.listdir(d)
                     if f.endswith(".json") and (f[:-5] == task_id or f.split("-", 1)[0] == task_id))
    if len(matches) != 1:
        raise SystemExit(f"error: task {task_id!r} matched {len(matches)} files in {d}")
    with open(os.path.join(d, matches[0]), encoding="utf-8") as f:
        return json.load(f)


def workdir(prefix):
    import tempfile
    os.makedirs(TMP, exist_ok=True)
    return tempfile.mkdtemp(prefix=prefix, dir=TMP)


def strip_code(src):
    """Blank out comments and string/char literals (C-like languages), keeping offsets."""
    out, i, n = [], 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
        elif src.startswith("/*", i):
            j = src.find("*/", i + 2)
            j = n if j < 0 else j + 2
            out.append(re.sub(r"[^\n]", " ", src[i:j]))
            i = j
        elif c in "\"`":
            out.append(c)
            i += 1
            while i < n and src[i] != c:
                if src[i] == "\\" and i + 1 < n:
                    out.append("  ")
                    i += 2
                    continue
                out.append("\n" if src[i] == "\n" else " ")
                i += 1
            if i < n:
                out.append(c)
                i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def forbidden_errors(task, src):
    rules = task.get("forbidden") or {}
    if not rules:
        return []
    code = strip_code(src)
    errs = []
    for m in rules.get("methods", []):
        if re.search(r"\.\s*" + re.escape(m) + r"\s*[(:<]", code):
            errs.append(f"static: the solution must not call the `.{m}` method")
    for name in rules.get("names", []):
        if re.search(r"\b" + re.escape(name) + r"\b", code):
            errs.append(f"static: the solution must not use `{name}`")
    return errs


TEMPLATE = """You are writing code in {lang_long}.

Task {id}: {title}

Write a {lang} function with exactly this signature:

    {sig}

{description}

Some examples (the hidden tests include these and more edge cases):
{examples}

{closing}
"""

TEMPLATE_TIER2 = """You are writing code in {lang_long}.

Task {id}: {title}

{header}

{sigs}

{description}

Some examples (the hidden tests include these and more edge cases, some with large inputs):
{examples}{files}{env}

{closing}
"""


def build_prompt(task, lang, lang_long, closing):
    """closing(which, types_note) gives the language's final paragraph."""
    shown = task["examples"][:SHOWN_EXAMPLES]
    types_note = ", the types it declares" if task.get("has_types") else ""
    if task.get("tier", 1) < 2:
        examples = "\n".join("    " + e["display"] for e in shown if "$DIR" not in "".join(e["args"]))
        if not examples:
            examples = "    (this task reads files prepared by the test harness; see the description)"
        return TEMPLATE.format(lang=lang, lang_long=lang_long, id=task["id"], title=task["title"],
                               sig=task["signatures"][0], description=task["description"],
                               examples=examples, closing=closing("function", types_note, True))
    sigs = "\n".join("    " + s for s in task["signatures"])
    one = len(task["signatures"]) == 1
    header = (f"Write a {lang} function with exactly this signature:" if one
              else f"Write {lang} functions with exactly these signatures:")
    examples = "\n".join("    " + e["display"] for e in shown)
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
    return TEMPLATE_TIER2.format(
        lang_long=lang_long, id=task["id"], title=task["title"], header=header, sigs=sigs,
        description=task["description"], examples=examples, files=files, env=env,
        closing=closing("function" if one else "functions", types_note, False))
