def count_words(text: str) -> int:
    return len([part for part in text.split(" ") if part != ""])


if __name__ == "__main__":
    assert count_words("hello world") == 2
    assert count_words("") == 0
    assert count_words("   ") == 0
    assert count_words("  hello   world  ") == 2
    assert count_words("one") == 1
    assert count_words(" a b c ") == 3
    print("All tests passed.")
