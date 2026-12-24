from typing import Callable

MOD = 1000000007


def count_paths(n: int, step: Callable[[int], list[int]]) -> int:  # raises ValueError on error
    """Count the paths from n down to 0 using the moves given by step, modulo MOD.

    The evaluation is depth-first, in the same order as the direct recursion,
    but uses an explicit stack and remembers each computed value.
    """
    if n == 0:
        return 1

    memo = {0: 1}
    # Each frame is [k, iterator over step(k), partial sum].
    stack = [[n, iter(step(n)), 0]]

    while stack:
        frame = stack[-1]
        k, items, total = frame
        for j in items:
            if not 0 <= j < k:
                raise ValueError(f"bad step from {k} to {j}")
            if j in memo:
                total = (total + memo[j]) % MOD
            else:
                # Save progress, compute ways(j) completely, then resume.
                frame[2] = total
                stack.append([j, iter(step(j)), 0])
                break
        else:
            memo[k] = total
            stack.pop()
            if stack:
                parent = stack[-1]
                parent[2] = (parent[2] + total) % MOD

    return memo[n]
