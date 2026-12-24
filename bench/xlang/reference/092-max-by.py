from typing import Callable


def max_by(words: list[str], key: Callable[[str], int]) -> str | None:
    best = None
    best_key = 0
    for w in words:
        k = key(w)
        if best is None or k > best_key:
            best, best_key = w, k
    return best
