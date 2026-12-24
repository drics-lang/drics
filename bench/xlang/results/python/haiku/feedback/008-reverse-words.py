def reverse_words(text: str) -> str:
    words = [word for word in text.split(" ") if word]
    return " ".join(reversed(words))


if __name__ == "__main__":
    assert reverse_words("hello big world") == "world big hello"
    assert reverse_words("") == ""
    assert reverse_words("  one  ") == "one"
    assert reverse_words("   ") == ""
    assert reverse_words("a") == "a"
    assert reverse_words("  a   b  c ") == "c b a"
    print("all tests passed")
