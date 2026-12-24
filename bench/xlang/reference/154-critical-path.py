from dataclasses import dataclass


@dataclass
class Job:
    name: str
    days: int
    after: list[str]


@dataclass
class Plan:
    finish: int
    path: list[str]


def _finishes(jobs):
    for j in jobs:
        assert j.days >= 1
    by = {}
    for j in jobs:
        if j.name in by:
            raise ValueError(f"duplicate job {j.name}")
        by[j.name] = j
    for j in jobs:
        for a in j.after:
            if a not in by:
                raise ValueError(f"unknown job {a}")
    indeg = {j.name: len(set(j.after)) for j in jobs}
    users = {j.name: [] for j in jobs}
    for j in jobs:
        for a in set(j.after):
            users[a].append(j.name)
    ready = [j.name for j in jobs if indeg[j.name] == 0]
    start = {}
    finish = {}
    done = 0
    while ready:
        u = ready.pop()
        j = by[u]
        start[u] = max((finish[a] for a in j.after), default=0)
        finish[u] = start[u] + j.days
        done += 1
        for v in users[u]:
            indeg[v] -= 1
            if indeg[v] == 0:
                ready.append(v)
    if done != len(jobs):
        raise ValueError("cycle")
    return by, start, finish


def earliest_starts(jobs: list[Job]) -> dict[str, int]:
    _, start, _ = _finishes(jobs)
    return {j.name: start[j.name] for j in jobs}


def critical_path(jobs: list[Job]) -> Plan:
    by, start, finish = _finishes(jobs)
    if not jobs:
        return Plan(0, [])
    cur = min(by, key=lambda n: (-finish[n], n))
    path = [cur]
    while by[cur].after:
        cur = min(by[cur].after, key=lambda n: (-finish[n], n))
        path.append(cur)
    return Plan(finish[path[0]], path[::-1])
