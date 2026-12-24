from dataclasses import dataclass


@dataclass
class Employee:
    name: str
    manager: str | None


def chain(employees: dict[str, Employee], name: str) -> list[str]:
    if name not in employees:
        raise ValueError(f"unknown employee {name}")
    out = [name]
    m = employees[name].manager
    while m is not None:
        if m in out:
            raise ValueError(f"cycle at {m}")
        out.append(m)
        m = employees.get(m).manager
    return out
