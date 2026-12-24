from dataclasses import dataclass


@dataclass
class Employee:
    name: str
    manager: str | None


def chain(employees: dict[str, Employee], name: str) -> list[str]:
    if name not in employees:
        raise ValueError(f"unknown employee {name}")

    result: list[str] = []
    seen: set[str] = set()
    current = name

    while True:
        if current in seen:
            raise ValueError(f"cycle at {current}")
        if current not in employees:
            raise ValueError(f"unknown employee {current}")
        seen.add(current)
        result.append(current)

        manager = employees[current].manager
        if manager is None:
            return result
        current = manager


if __name__ == "__main__":
    def raises(fn, message):
        try:
            fn()
        except ValueError as e:
            return str(e) == message
        return False

    org = {
        "ceo": Employee("ceo", None),
        "cto": Employee("cto", "ceo"),
        "dev": Employee("dev", "cto"),
        "intern": Employee("intern", "dev"),
        "temp": Employee("temp", "agency"),
        "a": Employee("a", "b"),
        "b": Employee("b", "a"),
        "self": Employee("self", "self"),
        "x": Employee("x", "y"),
        "y": Employee("y", "a"),
    }

    assert chain(org, "dev") == ["dev", "cto", "ceo"]
    assert chain(org, "ceo") == ["ceo"]
    assert chain(org, "intern") == ["intern", "dev", "cto", "ceo"]
    assert raises(lambda: chain(org, "nobody"), "unknown employee nobody")
    assert raises(lambda: chain(org, "temp"), "unknown employee agency")
    assert raises(lambda: chain(org, "a"), "cycle at a")
    assert raises(lambda: chain(org, "self"), "cycle at self")
    assert raises(lambda: chain(org, "x"), "cycle at a")

    big = {"e0": Employee("e0", None)}
    for i in range(1, 5000):
        big[f"e{i}"] = Employee(f"e{i}", f"e{i-1}")
    assert len(chain(big, "e4999")) == 5000

    print("all tests passed")
