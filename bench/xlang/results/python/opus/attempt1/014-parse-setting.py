from dataclasses import dataclass


@dataclass
class Setting:
    key: str
    value: str


def parse_setting(line: str) -> Setting:
    """Parse a "key=value" line, splitting at the first "=" only.

    Surrounding whitespace is removed from both the key and the value.
    Raises ValueError("missing =") or ValueError("empty key") on bad input.
    """
    key, sep, value = line.partition("=")
    if not sep:
        raise ValueError("missing =")
    key = key.strip()
    if not key:
        raise ValueError("empty key")
    return Setting(key=key, value=value.strip())


if __name__ == "__main__":
    assert parse_setting("name=drics") == Setting(key="name", value="drics")
    assert parse_setting(" port = 8080 ") == Setting(key="port", value="8080")
    assert parse_setting("url=a=b") == Setting(key="url", value="a=b")
    assert parse_setting("empty=") == Setting(key="empty", value="")
    assert parse_setting("k==") == Setting(key="k", value="=")

    for bad, message in [
        ("", "missing ="),
        ("novalue", "missing ="),
        ("=x", "empty key"),
        ("  = x", "empty key"),
    ]:
        try:
            parse_setting(bad)
        except ValueError as exc:
            assert str(exc) == message
        else:
            raise AssertionError(f"expected ValueError for {bad!r}")

    print("all tests passed")
