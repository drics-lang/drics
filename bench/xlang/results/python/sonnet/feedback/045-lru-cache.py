import re

_NUMBER = re.compile(r"[+-]?[0-9]+")


def _parse(word: str, n: int) -> int:
    if not _NUMBER.fullmatch(word):
        raise ValueError(f"op {n}: bad number: {word}")
    sign = -1 if word[0] == "-" else 1
    digits = word.lstrip("+-").lstrip("0") or "0"
    # Convert in chunks so that very long numbers do not hit the
    # interpreter's limit on int(str) conversion.
    value = 0
    for i in range(0, len(digits), 500):
        chunk = digits[i:i + 500]
        value = value * 10 ** len(chunk) + int(chunk)
    return sign * value


def lru(capacity: int, ops: list[str]) -> list[int]:  # raises ValueError on error
    assert capacity > 0, "capacity must be positive"
    cache: dict[int, int] = {}
    # OrderedDict gives O(1) access to the oldest entry.
    from collections import OrderedDict
    cache = OrderedDict()
    results: list[int] = []

    for n, op in enumerate(ops, 1):
        words = op.split()
        if not words:
            raise ValueError(f"op {n}: empty op")
        command = words[0]
        if command not in ("put", "get"):
            raise ValueError(f"op {n}: unknown command: {command}")
        if len(words) != (3 if command == "put" else 2):
            raise ValueError(f"op {n}: wrong number of arguments")
        numbers = [_parse(word, n) for word in words[1:]]
        key = numbers[0]

        if command == "put":
            cache[key] = numbers[1]
            cache.move_to_end(key)
            if len(cache) > capacity:
                cache.popitem(last=False)
        elif key in cache:
            cache.move_to_end(key)
            results.append(cache[key])
        else:
            results.append(-1)

    return results
