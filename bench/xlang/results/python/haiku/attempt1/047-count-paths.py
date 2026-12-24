from typing import Callable

MOD = 1000000007


def count_paths(n: int, step: Callable[[int], list[int]]) -> int:
    if n == 0:
        return 1

    memo: dict[int, int] = {}
    # Each frame: [k, items, next_index, accumulated_sum]
    stack: list[list] = []

    def push(k: int) -> None:
        stack.append([k, step(k), 0, 0])

    push(n)
    result = None

    while stack:
        frame = stack[-1]
        k, items, idx, acc = frame

        if idx < len(items):
            j = items[idx]
            if not (0 <= j < k):
                raise ValueError(f"bad step from {k} to {j}")
            if j == 0:
                frame[3] = (acc + 1) % MOD
                frame[2] = idx + 1
            elif j in memo:
                frame[3] = (acc + memo[j]) % MOD
                frame[2] = idx + 1
            else:
                # Compute ways(j) completely before moving to the next item.
                push(j)
        else:
            memo[k] = acc % MOD
            stack.pop()
            if stack:
                parent = stack[-1]
                parent[3] = (parent[3] + memo[k]) % MOD
                parent[2] += 1
            else:
                result = memo[k]

    return result % MOD


if __name__ == "__main__":
    assert count_paths(5, lambda k: [k - 1, k - 2] if k >= 2 else [k - 1]) == 8
    try:
        count_paths(3, lambda k: [k])
        raise AssertionError("expected ValueError")
    except ValueError as e:
        assert str(e) == "bad step from 3 to 3", str(e)
    assert count_paths(0, lambda k: [5]) == 1
    assert count_paths(1500, lambda k: [k - 1, k - 2, k - 3] if k >= 3 else list(range(k - 1, -1, -1)) if k > 0 else []) >= 0
    print("all tests passed")
