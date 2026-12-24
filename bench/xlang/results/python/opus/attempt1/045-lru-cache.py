import re
from collections import OrderedDict

_NUMBER = re.compile(r"[+-]?[0-9]+")
_CHUNK = 4000  # below Python's default limit on int <-> str conversion


def _digits_to_int(digits: str) -> int:
    """Convert ASCII digits to an int, however many there are."""
    if len(digits) <= _CHUNK:
        return int(digits)
    low_len = len(digits) // 2
    high = _digits_to_int(digits[:-low_len])
    low = _digits_to_int(digits[-low_len:])
    return high * 10 ** low_len + low


def _parse_int(word: str, position: int) -> int:
    if _NUMBER.fullmatch(word) is None:
        raise ValueError(f"op {position}: bad number: {word}")
    value = _digits_to_int(word.lstrip("+-"))
    return -value if word[0] == "-" else value


def lru(capacity: int, ops: list[str]) -> list[int]:
    """Run ops on an empty LRU cache and return the results of the gets.

    Raises ValueError on the first malformed operation.
    """
    assert capacity > 0, "capacity must be positive"

    cache: OrderedDict[int, int] = OrderedDict()  # least recently used first
    results: list[int] = []

    for position, op in enumerate(ops, start=1):
        words = op.split()
        if not words:
            raise ValueError(f"op {position}: empty op")
        command = words[0]
        if command not in ("put", "get"):
            raise ValueError(f"op {position}: unknown command: {command}")
        if len(words) != (3 if command == "put" else 2):
            raise ValueError(f"op {position}: wrong number of arguments")

        key = _parse_int(words[1], position)
        if command == "put":
            value = _parse_int(words[2], position)
            cache[key] = value
            cache.move_to_end(key)
            if len(cache) > capacity:
                cache.popitem(last=False)
        elif key in cache:
            cache.move_to_end(key)
            results.append(cache[key])
        else:
            results.append(-1)

    return results


if __name__ == "__main__":
    assert lru(
        2,
        ["put 1 10", "put 2 20", "get 1", "put 3 30", "get 2", "get 3", "get 1"],
    ) == [10, -1, 30, 10]
    assert lru(1, ["put 5 50", "get 5", "put 5 55", "get 5", "get 6"]) == [50, 55, -1]
    assert lru(1, ["  put  +007   -3 ", "get 7"]) == [-3]
    assert lru(1, ["put 1 " + "0" * 9999 + "5", "get 1"]) == [5]

    for bad_ops, message in [
        (["put 1 1", "del 1", "get x"], "op 2: unknown command: del"),
        (["  "], "op 1: empty op"),
        (["put 1"], "op 1: wrong number of arguments"),
        (["put x y"], "op 1: bad number: x"),
        (["put 1 1_0"], "op 1: bad number: 1_0"),
    ]:
        try:
            lru(2, bad_ops)
        except ValueError as error:
            assert str(error) == message
        else:
            raise AssertionError("expected ValueError")

    try:
        lru(0, [])
    except AssertionError:
        pass
    else:
        raise RuntimeError("expected AssertionError")
    print("ok")
