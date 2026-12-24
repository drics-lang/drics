import re
from collections import OrderedDict

_INT_RE = re.compile(r"[+-]?[0-9]+")


def _parse_int(word: str, n: int) -> int:
    if _INT_RE.fullmatch(word) is None:
        raise ValueError(f"op {n}: bad number: {word}")
    return int(word)


def lru(capacity: int, ops: list[str]) -> list[int]:  # raises ValueError on error
    assert capacity > 0, "capacity must be positive"

    cache: "OrderedDict[int, int]" = OrderedDict()
    results: list[int] = []

    for idx, op in enumerate(ops, start=1):
        words = op.split()
        if not words:
            raise ValueError(f"op {idx}: empty op")

        cmd = words[0]
        if cmd not in ("put", "get"):
            raise ValueError(f"op {idx}: unknown command: {cmd}")

        expected = 3 if cmd == "put" else 2
        if len(words) != expected:
            raise ValueError(f"op {idx}: wrong number of arguments")

        key = _parse_int(words[1], idx)

        if cmd == "put":
            value = _parse_int(words[2], idx)
            if key in cache:
                cache[key] = value
                cache.move_to_end(key)
            else:
                cache[key] = value
                if len(cache) > capacity:
                    cache.popitem(last=False)
        else:
            if key in cache:
                cache.move_to_end(key)
                results.append(cache[key])
            else:
                results.append(-1)

    return results


if __name__ == "__main__":
    assert lru(2, ['put 1 10', 'put 2 20', 'get 1', 'put 3 30',
                   'get 2', 'get 3', 'get 1']) == [10, -1, 30, 10]
    assert lru(1, ['put 5 50', 'get 5', 'put 5 55', 'get 5', 'get 6']) == [50, 55, -1]
    try:
        lru(2, ['put 1 1', 'del 1', 'get x'])
    except ValueError as e:
        assert str(e) == "op 2: unknown command: del"
    else:
        raise AssertionError("expected ValueError")
    assert lru(2, ['put +007 -0', 'get 7']) == [0]
    print("all tests passed")
