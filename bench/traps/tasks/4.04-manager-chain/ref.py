from dataclasses import dataclass


@dataclass
class Employee:
    name: str
    manager: str | None


def chain(employees: dict[str, Employee], name: str) -> list[str]:
    out: list[str] = []
    seen: set[str] = set()
    cur: str | None = name
    while cur is not None:
        if cur not in employees:
            raise ValueError(f"unknown employee {cur}")
        if cur in seen:
            raise ValueError(f"cycle at {cur}")
        seen.add(cur)
        out.append(cur)
        cur = employees[cur].manager
    return out
