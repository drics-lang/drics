from dataclasses import dataclass


@dataclass
class Setting:
    key: str
    value: str


def parse_setting(line: str) -> Setting:
    if "=" not in line:
        raise ValueError("missing =")
    key, value = line.split("=", 1)
    key = key.strip(" ")
    value = value.strip(" ")
    if not key:
        raise ValueError("empty key")
    return Setting(key=key, value=value)


if __name__ == "__main__":
    assert parse_setting('name=drics') == Setting(key='name', value='drics')
    assert parse_setting(' port = 8080 ') == Setting(key='port', value='8080')
    assert parse_setting('url=a=b') == Setting(key='url', value='a=b')
    assert parse_setting('empty=') == Setting(key='empty', value='')

    for bad, msg in [('novalue', 'missing ='), ('=x', 'empty key'), ('  =x', 'empty key')]:
        try:
            parse_setting(bad)
        except ValueError as e:
            assert str(e) == msg, (bad, str(e))
        else:
            raise AssertionError(f"expected ValueError for {bad!r}")
