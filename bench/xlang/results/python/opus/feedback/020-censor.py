def censor(text: str, banned: list[str]) -> str:
    """Replace each banned word (ignoring case) with asterisks of equal length."""
    banned_set = {word.casefold() for word in banned}
    return " ".join(
        "*" * len(word) if word.casefold() in banned_set else word
        for word in text.split(" ")
    )


if __name__ == "__main__":
    assert censor("this is bad", ["bad"]) == "this is ***"
    assert censor("Bad BAD bad", ["bad"]) == "*** *** ***"
    assert censor("", ["x"]) == ""
    assert censor("badly bad bad,", ["BAD"]) == "badly *** bad,"
    assert censor("nothing here", []) == "nothing here"
