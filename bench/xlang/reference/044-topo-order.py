import heapq
from dataclasses import dataclass


@dataclass
class Job:
    name: str
    deps: list[str]


def build_order(jobs: list[Job]) -> list[str]:
    names = set()
    for j in jobs:
        if j.name in names:
            raise ValueError("duplicate job: " + j.name)
        names.add(j.name)
    for j in jobs:
        for d in j.deps:
            if d not in names:
                raise ValueError(f"unknown dependency: {d} of {j.name}")
    indeg = {j.name: len(set(j.deps)) for j in jobs}
    users = {j.name: [] for j in jobs}
    for j in jobs:
        for d in set(j.deps):
            users[d].append(j.name)
    heap = [n for n, k in indeg.items() if k == 0]
    heapq.heapify(heap)
    out = []
    while heap:
        n = heapq.heappop(heap)
        out.append(n)
        for u in users[n]:
            indeg[u] -= 1
            if indeg[u] == 0:
                heapq.heappush(heap, u)
    if len(out) < len(jobs):
        placed = set(out)
        raise ValueError("cannot order: " + ", ".join(sorted(n for n in names if n not in placed)))
    return out
