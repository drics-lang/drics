def count_of(items: list[str], target: str) -> int:
    return sum(1 for x in items if x == target)
