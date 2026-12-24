#!/usr/bin/env python3
"""Writes the stdlib tier's 30 tasks: tasks/NNN-slug.json (the statement, the same for every language,
with the bench/tasks fields id, title, difficulty, description and tags) and hidden/NNN-slug.json (the
hidden cases). Run it after changing a task:

    python3 -I bench/stdlib/build_tasks.py

The task definitions are in tasks_cli.py, tasks_service.py and tasks_agent.py. Expected outputs are
written by hand, except for the large generated inputs, whose expected output comes from a short
oracle next to the case (Python's standard library: hashlib, json, datetime). The five reference
solutions are a separate check on both.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)

import tasks_agent  # noqa: E402
import tasks_cli  # noqa: E402
import tasks_service  # noqa: E402

PUBLIC = ("id", "title", "group", "difficulty", "tier", "kind", "service", "description", "example", "notes",
          "drics_allow", "tags")


def main():
    tasks = tasks_cli.TASKS + tasks_service.TASKS + tasks_agent.TASKS
    assert len(tasks) == 30, len(tasks)
    ids = [t["id"] for t in tasks]
    assert len(set(ids)) == 30 and ids == sorted(ids), ids
    for sub in ("tasks", "hidden"):
        os.makedirs(os.path.join(HERE, sub), exist_ok=True)
        for f in os.listdir(os.path.join(HERE, sub)):
            if f.endswith(".json"):
                os.remove(os.path.join(HERE, sub, f))
    for t in tasks:
        t.setdefault("tier", "stdlib")
        t.setdefault("kind", "program")
        pub = {k: t[k] for k in PUBLIC if k in t}
        names = [c["name"] for c in t["cases"]]
        assert len(set(names)) == len(names), (t["id"], names)
        hidden = {"id": t["id"], "cases": t["cases"]}
        if "timeout_s" in t:
            hidden["timeout_s"] = t["timeout_s"]
        with open(os.path.join(HERE, "tasks", t["id"] + ".json"), "w", encoding="utf-8") as f:
            json.dump(pub, f, indent=2, ensure_ascii=False)
            f.write("\n")
        with open(os.path.join(HERE, "hidden", t["id"] + ".json"), "w", encoding="utf-8") as f:
            json.dump(hidden, f, indent=1, ensure_ascii=False)
            f.write("\n")
    n = sum(len(t["cases"]) for t in tasks)
    print(f"wrote 30 tasks, {n} hidden cases")


if __name__ == "__main__":
    main()
