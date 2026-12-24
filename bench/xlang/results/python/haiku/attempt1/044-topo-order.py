import heapq
from dataclasses import dataclass


@dataclass
class Job:
    name: str
    deps: list[str]


def build_order(jobs: list[Job]) -> list[str]:  # raises ValueError on error
    # 1. Duplicate names
    names: set[str] = set()
    for job in jobs:
        if job.name in names:
            raise ValueError(f"duplicate job: {job.name}")
        names.add(job.name)

    # 2. Unknown dependencies
    for job in jobs:
        for dep in job.deps:
            if dep not in names:
                raise ValueError(f"unknown dependency: {dep} of {job.name}")

    # 3. Cycles: Kahn's algorithm with a min-heap for the smallest-name rule
    indegree: dict[str, int] = {}
    dependents: dict[str, list[str]] = {name: [] for name in names}
    for job in jobs:
        unique_deps = set(job.deps)
        indegree[job.name] = len(unique_deps)
        for dep in unique_deps:
            dependents[dep].append(job.name)

    heap = [name for name, deg in indegree.items() if deg == 0]
    heapq.heapify(heap)

    order: list[str] = []
    placed: set[str] = set()
    while heap:
        name = heapq.heappop(heap)
        order.append(name)
        placed.add(name)
        for child in dependents[name]:
            indegree[child] -= 1
            if indegree[child] == 0:
                heapq.heappush(heap, child)

    if len(order) != len(names):
        unplaced = sorted(name for name in names if name not in placed)
        raise ValueError("cannot order: " + ", ".join(unplaced))

    return order
