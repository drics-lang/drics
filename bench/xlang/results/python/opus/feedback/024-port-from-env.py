import os
import re

_INTEGER = re.compile(r"([+-]?)([0-9]+)")


def port_from_env(name: str) -> int:  # raises ValueError on error
    value = os.environ.get(name)
    if value is None:
        return 8080

    match = _INTEGER.fullmatch(value.strip())
    if match is None:
        raise ValueError("invalid port")

    sign, digits = match.groups()
    digits = digits.lstrip("0")
    # Checking the length first avoids int()'s limit on very long digit strings.
    if sign == "-" or not digits or len(digits) > 5:
        raise ValueError("port out of range")

    port = int(digits)
    if port > 65535:
        raise ValueError("port out of range")
    return port


if __name__ == "__main__":
    key = "PORT_FROM_ENV_SELFTEST"

    def check(value, expected):
        if value is None:
            os.environ.pop(key, None)
        else:
            os.environ[key] = value
        try:
            result = port_from_env(key)
        except ValueError as exc:
            result = str(exc)
        assert result == expected, (value, result, expected)

    check(None, 8080)
    check("3000", 3000)
    check("  443 ", 443)
    check("+80", 80)
    check("00080", 80)
    check("1", 1)
    check("65535", 65535)
    check("65536", "port out of range")
    check("0", "port out of range")
    check("-1", "port out of range")
    check("9" * 5000, "port out of range")
    check("", "invalid port")
    check("   ", "invalid port")
    check("abc", "invalid port")
    check("80.0", "invalid port")
    check("8_080", "invalid port")
    check("+ 80", "invalid port")
    check("\u0663\u0660", "invalid port")
    os.environ.pop(key, None)
    print("ok")
