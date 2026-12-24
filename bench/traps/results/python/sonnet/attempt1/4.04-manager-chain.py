from dataclasses import dataclass


@dataclass
class Employee:
    name: str
    manager: str | None


def chain(employees: dict[str, Employee], name: str) -> list[str]:
    result: list[str] = []
    seen: set[str] = set()
    current: str | None = name
    while current is not None:
        if current in seen:
            raise ValueError(f"cycle at {current}")
        if current not in employees:
            raise ValueError(f"unknown employee {current}")
        seen.add(current)
        result.append(current)
        current = employees[current].manager
    return result
