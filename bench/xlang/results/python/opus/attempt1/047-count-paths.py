from typing import Callable

MOD = 1000000007


def count_paths(n: int, step: Callable[[int], list[int]]) -> int:
    """Count paths from n down to 0 modulo MOD, calling step at most once per value."""
    if n == 0:
        return 1

    memo: dict[int, int] = {0: 1}
    # Explicit depth-first stack; each frame is [k, items, next index, partial sum].
    # The items are copied so later step calls cannot alter them.
    stack = [[n, list(step(n)), 0, 0]]

    while stack:
        frame = stack[-1]
        k, items, i, total = frame
        child = None
        while i < len(items):
            j = items[i]
            if not 0 <= j < k:
                raise ValueError(f"bad step from {k} to {j}")
            ways = memo.get(j)
            if ways is None:
                child = j
                break
            total = (total + ways) % MOD
            i += 1

        if child is None:
            memo[k] = total
            stack.pop()
        else:
            # Resume at the same item once the child's value is in memo.
            frame[2] = i
            frame[3] = total
            stack.append([child, list(step(child)), 0, 0])

    return memo[n]


if __name__ == "__main__":
    assert count_paths(5, lambda k: [k - 1, k - 2] if k >= 2 else [k - 1]) == 8
    assert count_paths(0, lambda k: [5]) == 1
    assert count_paths(1, lambda k: [0, 0]) == 2
    assert count_paths(4, lambda k: []) == 0
    try:
        count_paths(3, lambda k: [k])
    except ValueError as e:
        assert str(e) == "bad step from 3 to 3"
    else:
        raise AssertionError("expected ValueError")
    assert count_paths(1500, lambda k: [k - 1, k - 1]) == pow(2, 1500, MOD)
    print("ok")
