def count_of(items: list[str], target: str) -> int:
    """Return how many items are exactly equal to target (case-sensitive)."""
    return sum(1 for item in items if item == target)
