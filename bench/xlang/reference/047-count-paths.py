from typing import Callable


def count_paths(n: int, step: Callable[[int], list[int]]) -> int:
    M = 1000000007
    memo = {0: 1}

    def ways(k):
        if k in memo:
            return memo[k]
        total = 0
        for j in step(k):
            if not 0 <= j < k:
                raise ValueError(f"bad step from {k} to {j}")
            total = (total + ways(j)) % M
        memo[k] = total
        return total
    return ways(n)
