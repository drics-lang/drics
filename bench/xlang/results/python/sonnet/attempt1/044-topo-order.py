import heapq
from dataclasses import dataclass


@dataclass
class Job:
    name: str
    deps: list[str]


def build_order(jobs: list[Job]) -> list[str]:
    """Return the lexicographically smallest dependency-respecting job order.

    Raises ValueError for duplicate names, unknown dependencies or cycles.
    """
    names: set[str] = set()
    for job in jobs:
        if job.name in names:
            raise ValueError(f"duplicate job: {job.name}")
        names.add(job.name)

    for job in jobs:
        for dep in job.deps:
            if dep not in names:
                raise ValueError(f"unknown dependency: {dep} of {job.name}")

    remaining: dict[str, int] = {}
    dependents: dict[str, list[str]] = {name: [] for name in names}
    for job in jobs:
        unique = set(job.deps)
        remaining[job.name] = len(unique)
        for dep in unique:
            dependents[dep].append(job.name)

    ready = [name for name, count in remaining.items() if count == 0]
    heapq.heapify(ready)
    order: list[str] = []
    while ready:
        name = heapq.heappop(ready)
        order.append(name)
        for other in dependents[name]:
            remaining[other] -= 1
            if remaining[other] == 0:
                heapq.heappush(ready, other)

    if len(order) < len(jobs):
        stuck = sorted(name for name, count in remaining.items() if count > 0)
        raise ValueError("cannot order: " + ", ".join(stuck))

    return order
