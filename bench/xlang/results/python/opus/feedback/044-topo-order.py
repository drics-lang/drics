import heapq
from dataclasses import dataclass


@dataclass
class Job:
    name: str
    deps: list[str]


def build_order(jobs: list[Job]) -> list[str]:  # raises ValueError on error
    """Return the smallest valid dependency order of the job names."""
    names: set[str] = set()
    for job in jobs:
        if job.name in names:
            raise ValueError(f"duplicate job: {job.name}")
        names.add(job.name)

    for job in jobs:
        for dep in job.deps:
            if dep not in names:
                raise ValueError(f"unknown dependency: {dep} of {job.name}")

    # remaining[n]: number of distinct dependencies of n not yet placed.
    remaining: dict[str, int] = {}
    dependents: dict[str, list[str]] = {name: [] for name in names}
    for job in jobs:
        unique_deps = set(job.deps)
        remaining[job.name] = len(unique_deps)
        for dep in unique_deps:
            dependents[dep].append(job.name)

    ready = [name for name, count in remaining.items() if count == 0]
    heapq.heapify(ready)

    order: list[str] = []
    while ready:
        name = heapq.heappop(ready)
        order.append(name)
        for dependent in dependents[name]:
            remaining[dependent] -= 1
            if remaining[dependent] == 0:
                heapq.heappush(ready, dependent)

    if len(order) < len(jobs):
        unplaced = sorted(names.difference(order))
        raise ValueError("cannot order: " + ", ".join(unplaced))

    return order


if __name__ == "__main__":
    def _error(jobs: list[Job]) -> str:
        try:
            build_order(jobs)
        except ValueError as exc:
            return str(exc)
        raise AssertionError("expected ValueError")

    assert build_order([]) == []
    assert build_order(
        [Job("a", []), Job("c", ["a"]), Job("b", ["a"])]
    ) == ["a", "b", "c"]
    assert build_order(
        [Job("jobb", []), Job("job9", []), Job("job10", [])]
    ) == ["job10", "job9", "jobb"]
    assert build_order([Job("a", ["b", "b"]), Job("b", [])]) == ["b", "a"]
    assert _error(
        [Job("app", ["lib", "net"]), Job("lib", [])]
    ) == "unknown dependency: net of app"
    assert _error(
        [Job("a", ["zzz"]), Job("b", []), Job("b", [])]
    ) == "duplicate job: b"
    assert _error(
        [Job("a", ["b"]), Job("b", ["a"]), Job("c", ["a"]), Job("d", [])]
    ) == "cannot order: a, b, c"
    assert _error([Job("a", ["a"])]) == "cannot order: a"
    print("all tests passed")
