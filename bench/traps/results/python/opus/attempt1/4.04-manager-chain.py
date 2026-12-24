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


if __name__ == "__main__":
    def error_of(employees: dict[str, Employee], name: str) -> str | None:
        try:
            chain(employees, name)
        except ValueError as e:
            return str(e)
        return None

    org = {
        "ceo": Employee("ceo", None),
        "cto": Employee("cto", "ceo"),
        "dev": Employee("dev", "cto"),
        "temp": Employee("temp", "agency"),
        "a": Employee("a", "b"),
        "b": Employee("b", "a"),
        "self": Employee("self", "self"),
        "x": Employee("x", "y"),
        "y": Employee("y", "a"),
        "blank": Employee("blank", ""),
    }
    assert chain(org, "dev") == ["dev", "cto", "ceo"]
    assert chain(org, "ceo") == ["ceo"]
    assert error_of(org, "nobody") == "unknown employee nobody"
    assert error_of(org, "temp") == "unknown employee agency"
    assert error_of(org, "a") == "cycle at a"
    assert error_of(org, "self") == "cycle at self"
    assert error_of(org, "x") == "cycle at a"
    assert error_of(org, "blank") == "unknown employee "

    n = 5000
    big = {
        str(i): Employee(str(i), str(i + 1) if i + 1 < n else None)
        for i in range(n)
    }
    assert chain(big, "0") == [str(i) for i in range(n)]
    print("ok")
