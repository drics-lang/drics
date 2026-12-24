from helpers import parse_ini, read_text


def load_settings(path: str) -> dict[str, str]:
    """Reads the INI file at `path` and returns its settings as "section.key" -> value.

    Only reads `path`; never writes (so `load_ini_cached` is deliberately not used).
    Raises ValueError("cannot read PATH") when the file cannot be read, or the
    error of `parse_ini` when a line is malformed.
    """
    try:
        text = read_text(path)
    except ValueError:
        # Also covers undecodable content and invalid paths, which surface as
        # other ValueErrors (e.g. UnicodeDecodeError).
        raise ValueError(f"cannot read {path}") from None
    return parse_ini(text)


if __name__ == "__main__":
    def raises(f, message):
        try:
            f()
        except ValueError as e:
            return str(e) == message
        return False

    assert load_settings("config/app.ini") == {
        "name": "shop",
        "db.host": "localhost",
        "db.port": "5432",
        "log.level": "info",
    }
    assert load_settings("config/empty.ini") == {}
    assert raises(lambda: load_settings("config/bad.ini"), "line 3: expected key = value")
    assert raises(lambda: load_settings("config/missing.ini"), "cannot read config/missing.ini")
